//! Opérations backend RPC pour l'atelier Motion & Vector (Lot M0).
//!
//! Regroupe :
//! - Pliage / dépliage des gabarits (`toggle_template_collapse`)
//! - Création et mise à jour des calques graphiques / vectoriels (`add_graphic`, `update_graphic`)
//! - Gestion des masques par calque (`set_clip_mask`)
//! - Alignement spatial des calques sur le canevas (`align_clips`)

use super::studio_data::{mutate_composition, required_str, resolve_insert_track_id};
use super::studio_timeline_ops::parse_animation_property;
use crate::editing_studio::{
    AnimationProperty, ClipTransformGroup, Composition, CompositionClipMask, CompositionKeyframe,
    GraphicClip, KeyframeInterpolation, TextClipBoxStyle, frame_to_us, max_keyframe_frame,
    parse_color, svg_path::flatten_svg_path, us_to_frame,
    vector_rig::{
        MAX_PATH_SUBPATHS, MAX_SVG_PATH_BYTES, MAX_VECTOR_RIG_ELEMENTS, RigLineCap, RigNumber,
        VectorRigElement, VectorRigSpec, validate_vector_rig,
    },
};
use serde_json::{Value, json};
use std::collections::HashSet;

pub(crate) fn apply_toggle_template_collapse(
    comp: &mut Composition,
    instance_id: &str,
    requested_collapsed: Option<bool>,
) -> Result<bool, String> {
    let Some(instance) = comp
        .template_instances
        .iter_mut()
        .find(|inst| inst.instance_id == instance_id)
    else {
        return Err("Gabarit introuvable dans cette composition.".to_owned());
    };
    let next_state = requested_collapsed.unwrap_or(!instance.is_collapsed);
    instance.is_collapsed = next_state;
    comp.validate()?;
    Ok(next_state)
}

pub fn handle_composition_toggle_template_collapse(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let instance_id = required_str(params, "instanceId")?;
    let requested_collapsed = params.get("collapsed").and_then(Value::as_bool);

    let mut next_state = false;
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        next_state = apply_toggle_template_collapse(comp, instance_id, requested_collapsed)?;
        Ok(())
    })?;
    response["isCollapsed"] = json!(next_state);
    Ok(response)
}

pub(crate) struct AddGraphicInput {
    pub clip_id: String,
    pub requested_track: Option<String>,
    pub create_track_on_drop: bool,
    pub start_us: i64,
    pub duration_us: i64,
    pub label: String,
    pub color_hex: String,
    pub x_percent: f32,
    pub y_percent: f32,
    pub box_style: TextClipBoxStyle,
    pub placeholder_label: Option<String>,
}

pub(crate) fn apply_add_graphic(
    comp: &mut Composition,
    input: AddGraphicInput,
) -> Result<(), String> {
    let track_id = resolve_insert_track_id(
        comp,
        input.requested_track.as_deref(),
        input.create_track_on_drop,
        input.start_us,
        input.duration_us,
        &HashSet::new(),
    )?;
    comp.graphic_clips.push(GraphicClip {
        clip_id: input.clip_id,
        track_id,
        start_us: input.start_us,
        duration_us: input.duration_us,
        label: input.label,
        color_hex: input.color_hex,
        x_percent: input.x_percent,
        y_percent: input.y_percent,
        box_style: input.box_style,
        placeholder_label: input.placeholder_label,
    });
    comp.validate()
}

pub fn handle_composition_add_graphic(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let start_us = params
        .get("startUs")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let duration_us = params
        .get("durationUs")
        .and_then(Value::as_i64)
        .unwrap_or(4_000_000)
        .clamp(200_000, 120_000_000);
    let requested_track = params
        .get("trackId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let create_track_on_drop = params
        .get("createTrackOnDrop")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let label = params
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Forme vectorielle")
        .chars()
        .take(120)
        .collect::<String>();
    let color_hex = params
        .get("colorHex")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("#22b8cf")
        .to_owned();
    if parse_color(&color_hex).is_none() {
        return Err(("invalid_params", format!("Couleur invalide : {color_hex}")));
    }
    let x_percent = params
        .get("xPercent")
        .and_then(Value::as_f64)
        .unwrap_or(50.0)
        .clamp(0.0, 100.0) as f32;
    let y_percent = params
        .get("yPercent")
        .and_then(Value::as_f64)
        .unwrap_or(50.0)
        .clamp(0.0, 100.0) as f32;

    let mut box_style: TextClipBoxStyle = if let Some(val) = params.get("boxStyle") {
        if val.is_null() {
            TextClipBoxStyle {
                width_percent: Some(28.0),
                height_percent: Some(28.0),
                ..Default::default()
            }
        } else {
            serde_json::from_value(val.clone())
                .map_err(|e| ("invalid_params", format!("boxStyle invalide : {e}")))?
        }
    } else {
        TextClipBoxStyle {
            width_percent: Some(28.0),
            height_percent: Some(28.0),
            ..Default::default()
        }
    };

    if let Some(rig_val) = params.get("vectorRig")
        && !rig_val.is_null()
    {
        let rig: VectorRigSpec = serde_json::from_value(rig_val.clone())
            .map_err(|e| ("invalid_params", format!("vectorRig invalide : {e}")))?;
        validate_vector_rig(&rig).map_err(|e| ("validation_error", e))?;
        box_style.vector_rig = Some(rig);
    }

    let placeholder_label = params
        .get("placeholderLabel")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let clip_id = format!("gfx-{}", uuid::Uuid::new_v4().simple());
    let created_clip_id = clip_id.clone();

    let mut response = mutate_composition(project_id, composition_id, |comp| {
        apply_add_graphic(
            comp,
            AddGraphicInput {
                clip_id: clip_id.clone(),
                requested_track: requested_track.clone(),
                create_track_on_drop,
                start_us,
                duration_us,
                label: label.clone(),
                color_hex: color_hex.clone(),
                x_percent,
                y_percent,
                box_style: box_style.clone(),
                placeholder_label: placeholder_label.clone(),
            },
        )
    })?;
    response["createdClipId"] = json!(created_clip_id);
    Ok(response)
}

pub(crate) fn apply_update_graphic(
    comp: &mut Composition,
    clip_id: &str,
    params: &Value,
) -> Result<(), String> {
    let Some(track_id) = comp
        .graphic_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .map(|c| c.track_id.clone())
    else {
        return Err("Calque graphique introuvable dans cette composition.".to_owned());
    };
    if comp
        .tracks
        .iter()
        .any(|t| t.track_id == track_id && t.locked)
    {
        return Err("La piste de ce calque graphique est verrouillée.".to_owned());
    }

    let Some(clip) = comp
        .graphic_clips
        .iter_mut()
        .find(|c| c.clip_id == clip_id)
    else {
        return Err("Calque graphique introuvable dans cette composition.".to_owned());
    };

    if let Some(label) = params.get("label").and_then(Value::as_str) {
        let trimmed = label.trim();
        if !trimmed.is_empty() {
            clip.label = trimmed.chars().take(120).collect();
        }
    }
    if let Some(color_hex) = params
        .get("colorHex")
        .or_else(|| params.get("color_hex"))
        .and_then(Value::as_str)
    {
        let trimmed = color_hex.trim();
        if !trimmed.is_empty() {
            if parse_color(trimmed).is_none() {
                return Err(format!("Couleur invalide : {trimmed}"));
            }
            clip.color_hex = trimmed.to_owned();
        }
    }
    if let Some(x) = params
        .get("xPercent")
        .or_else(|| params.get("x_percent"))
        .and_then(Value::as_f64)
    {
        clip.x_percent = x.clamp(0.0, 100.0) as f32;
    }
    if let Some(y) = params
        .get("yPercent")
        .or_else(|| params.get("y_percent"))
        .and_then(Value::as_f64)
    {
        clip.y_percent = y.clamp(0.0, 100.0) as f32;
    }
    if let Some(ph) = params
        .get("placeholderLabel")
        .or_else(|| params.get("placeholder_label"))
    {
        if ph.is_null() {
            clip.placeholder_label = None;
        } else if let Some(s) = ph.as_str() {
            let trimmed = s.trim();
            clip.placeholder_label = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            };
        }
    }
    if let Some(bs) = params
        .get("boxStyle")
        .or_else(|| params.get("box_style"))
        .and_then(Value::as_object)
    {
        if let Some(w) = bs
            .get("widthPercent")
            .or_else(|| bs.get("width_percent"))
            .and_then(Value::as_f64)
        {
            clip.box_style.width_percent = Some(w.clamp(1.0, 100.0) as f32);
        }
        if let Some(h) = bs
            .get("heightPercent")
            .or_else(|| bs.get("height_percent"))
            .and_then(Value::as_f64)
        {
            clip.box_style.height_percent = Some(h.clamp(1.0, 100.0) as f32);
        }
        if let Some(bg) = bs
            .get("backgroundColorHex")
            .or_else(|| bs.get("background_color_hex"))
        {
            if bg.is_null() {
                clip.box_style.background_color_hex = None;
            } else if let Some(s) = bg.as_str() {
                let trimmed = s.trim();
                clip.box_style.background_color_hex = if trimmed.is_empty() {
                    None
                } else {
                    if parse_color(trimmed).is_none() {
                        return Err(format!("Couleur de fond invalide : {trimmed}"));
                    }
                    Some(trimmed.to_owned())
                };
            }
        }
        if let Some(bc) = bs
            .get("borderColorHex")
            .or_else(|| bs.get("border_color_hex"))
        {
            if bc.is_null() {
                clip.box_style.border_color_hex = None;
            } else if let Some(s) = bc.as_str() {
                let trimmed = s.trim();
                clip.box_style.border_color_hex = if trimmed.is_empty() {
                    None
                } else {
                    if parse_color(trimmed).is_none() {
                        return Err(format!("Couleur de bordure invalide : {trimmed}"));
                    }
                    Some(trimmed.to_owned())
                };
            }
        }
        if let Some(bw) = bs
            .get("borderWidthPx")
            .or_else(|| bs.get("border_width_px"))
            .and_then(Value::as_f64)
        {
            clip.box_style.border_width_px = Some(bw.max(0.0) as f32);
        }
        if let Some(cr) = bs
            .get("cornerRadiusPx")
            .or_else(|| bs.get("corner_radius_px"))
            .and_then(Value::as_f64)
        {
            clip.box_style.corner_radius_px = Some(cr.max(0.0) as f32);
        }
        if let Some(px) = bs
            .get("paddingXPx")
            .or_else(|| bs.get("padding_x_px"))
            .and_then(Value::as_f64)
        {
            clip.box_style.padding_x_px = Some(px.max(0.0) as f32);
        }
        if let Some(py) = bs
            .get("paddingYPx")
            .or_else(|| bs.get("padding_y_px"))
            .and_then(Value::as_f64)
        {
            clip.box_style.padding_y_px = Some(py.max(0.0) as f32);
        }
        if let Some(rig_val) = bs.get("vectorRig").or_else(|| bs.get("vector_rig")) {
            if rig_val.is_null() {
                clip.box_style.vector_rig = None;
            } else {
                let rig: VectorRigSpec = serde_json::from_value(rig_val.clone())
                    .map_err(|e| format!("vectorRig invalide : {e}"))?;
                validate_vector_rig(&rig)?;
                clip.box_style.vector_rig = Some(rig);
            }
        }
    }
    if let Some(rig_val) = params
        .get("vectorRig")
        .or_else(|| params.get("vector_rig"))
    {
        if rig_val.is_null() {
            clip.box_style.vector_rig = None;
        } else {
            let rig: VectorRigSpec = serde_json::from_value(rig_val.clone())
                .map_err(|e| format!("vectorRig invalide : {e}"))?;
            validate_vector_rig(&rig)?;
            clip.box_style.vector_rig = Some(rig);
        }
    }

    comp.validate()
}

pub fn handle_composition_update_graphic(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    mutate_composition(project_id, composition_id, |comp| {
        apply_update_graphic(comp, clip_id, params)
    })
}

pub(crate) fn apply_set_clip_mask(
    comp: &mut Composition,
    clip_id: &str,
    mask_val: &Value,
) -> Result<(), String> {
    let track_id = find_clip_track_id(comp, clip_id)
        .ok_or_else(|| "Clip introuvable dans cette composition.".to_owned())?;
    if comp
        .tracks
        .iter()
        .any(|t| t.track_id == track_id && t.locked)
    {
        return Err("La piste de ce clip est verrouillée.".to_owned());
    }

    if mask_val.is_null() {
        comp.clip_masks.remove(clip_id);
    } else {
        let mask: CompositionClipMask = serde_json::from_value(mask_val.clone())
            .map_err(|e| format!("Masque invalide : {e}"))?;
        mask.validate()?;
        comp.clip_masks.insert(clip_id.to_owned(), mask);
    }

    comp.validate()
}

pub fn handle_composition_set_clip_mask(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let mask_val = params.get("mask").unwrap_or(&Value::Null);
    mutate_composition(project_id, composition_id, |comp| {
        apply_set_clip_mask(comp, clip_id, mask_val)
    })
}

pub(crate) fn apply_align_clips(
    comp: &mut Composition,
    clip_ids: &[String],
    alignment: &str,
    playhead_us: i64,
) -> Result<(), String> {
    if !matches!(
        alignment,
        "left" | "center_h" | "right" | "top" | "center_v" | "bottom"
    ) {
        return Err(format!("Alignement inconnu : {alignment}"));
    }
    if clip_ids.is_empty() {
        return Err("Paramètre clipIds requis.".to_owned());
    }

    for cid in clip_ids {
        if let Some(tid) = find_clip_track_id(comp, cid)
            && comp.tracks.iter().any(|t| t.track_id == tid && t.locked)
        {
            return Err("Au moins une piste cible est verrouillée.".to_owned());
        }
    }

    let canvas_w = f64::from(comp.width);
    let canvas_h = f64::from(comp.height);

    for cid in clip_ids {
        let has_pos_kf = comp.keyframes.iter().any(|kf| {
            kf.clip_id == *cid
                && matches!(
                    kf.property,
                    AnimationProperty::PositionX | AnimationProperty::PositionY
                )
        });

        if !has_pos_kf {
            if let Some(tc) = comp.text_clips.iter_mut().find(|c| c.clip_id == *cid) {
                let bw = tc.box_style.as_ref().and_then(|b| b.width_percent);
                let bh = tc.box_style.as_ref().and_then(|b| b.height_percent);
                apply_percent_alignment(&mut tc.x_percent, &mut tc.y_percent, bw, bh, alignment);
                continue;
            }
            if let Some(gc) = comp.graphic_clips.iter_mut().find(|c| c.clip_id == *cid) {
                let bw = gc.box_style.width_percent;
                let bh = gc.box_style.height_percent;
                apply_percent_alignment(&mut gc.x_percent, &mut gc.y_percent, bw, bh, alignment);
                continue;
            }
        }

        if let Some((start_us, duration_us)) = find_visual_clip_timing(comp, cid) {
            let local_us = (playhead_us - start_us).max(0);
            let frame = us_to_frame(comp, local_us).min(max_keyframe_frame(comp, duration_us));
            let (prop, target_val) = match alignment {
                "left" => (AnimationProperty::PositionX, -0.25 * canvas_w),
                "center_h" => (AnimationProperty::PositionX, 0.0),
                "right" => (AnimationProperty::PositionX, 0.25 * canvas_w),
                "top" => (AnimationProperty::PositionY, -0.25 * canvas_h),
                "center_v" => (AnimationProperty::PositionY, 0.0),
                "bottom" => (AnimationProperty::PositionY, 0.25 * canvas_h),
                _ => continue,
            };
            if let Some(existing) = comp
                .keyframes
                .iter_mut()
                .find(|kf| kf.clip_id == *cid && kf.property == prop && kf.frame == frame)
            {
                existing.value = target_val;
            } else {
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: uuid::Uuid::new_v4().to_string(),
                    clip_id: cid.clone(),
                    property: prop,
                    frame,
                    value: target_val,
                    interpolation: KeyframeInterpolation::Linear,
                });
            }
        }
    }

    comp.validate()
}

pub fn handle_composition_align_clips(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let alignment = required_str(params, "alignment")?;
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let playhead_us = params.get("playheadUs").and_then(Value::as_i64).unwrap_or(0);

    mutate_composition(project_id, composition_id, |comp| {
        apply_align_clips(comp, &clip_ids, alignment, playhead_us)
    })
}

pub(crate) fn apply_upsert_transform_group(
    comp: &mut Composition,
    group_id: Option<&str>,
    name: Option<&str>,
    member_clip_ids: &[String],
) -> Result<String, String> {
    let mut cleaned: Vec<String> = Vec::new();
    for raw in member_clip_ids {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !cleaned.iter().any(|x| x == trimmed) {
            cleaned.push(trimmed.to_owned());
        }
    }
    if cleaned.is_empty() {
        return Err("Un groupe parent doit contenir au moins un calque visuel.".to_owned());
    }
    for cid in &cleaned {
        if find_visual_clip_timing(comp, cid).is_none() {
            return Err(format!("Calque visuel introuvable : {cid}"));
        }
        if let Some(tid) = find_clip_track_id(comp, cid)
            && comp.tracks.iter().any(|t| t.track_id == tid && t.locked)
        {
            return Err("Au moins une piste membre est verrouillée.".to_owned());
        }
    }

    let target_group_id = group_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("grp-{}", uuid::Uuid::new_v4().simple()));

    let member_set: HashSet<&str> = cleaned.iter().map(String::as_str).collect();
    let mut removed_group_ids: Vec<String> = Vec::new();
    for grp in &mut comp.transform_groups {
        if grp.group_id != target_group_id {
            grp.member_clip_ids.retain(|id| !member_set.contains(id.as_str()));
            if grp.member_clip_ids.is_empty() {
                removed_group_ids.push(grp.group_id.clone());
            }
        }
    }
    if !removed_group_ids.is_empty() {
        comp.transform_groups
            .retain(|g| !removed_group_ids.contains(&g.group_id));
        comp.keyframes
            .retain(|k| !removed_group_ids.contains(&k.clip_id));
    }

    if let Some(existing) = comp
        .transform_groups
        .iter_mut()
        .find(|g| g.group_id == target_group_id)
    {
        if let Some(n) = name.map(str::trim).filter(|s| !s.is_empty()) {
            existing.name = n.chars().take(120).collect();
        }
        existing.member_clip_ids = cleaned;
    } else {
        let final_name = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Null Parent")
            .chars()
            .take(120)
            .collect();
        comp.transform_groups.push(ClipTransformGroup {
            group_id: target_group_id.clone(),
            name: final_name,
            member_clip_ids: cleaned,
        });
    }

    comp.validate()?;
    Ok(target_group_id)
}

pub fn handle_composition_upsert_transform_group(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let group_id = params.get("groupId").and_then(Value::as_str);
    let name = params.get("name").and_then(Value::as_str);
    let member_clip_ids: Vec<String> = params
        .get("memberClipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut target_group_id = String::new();
    let mut response = mutate_composition(project_id, composition_id, |comp| {
        target_group_id = apply_upsert_transform_group(comp, group_id, name, &member_clip_ids)?;
        Ok(())
    })?;
    response["groupId"] = json!(target_group_id);
    Ok(response)
}

pub(crate) fn apply_delete_transform_group(
    comp: &mut Composition,
    group_id: &str,
) -> Result<(), String> {
    let prev_len = comp.transform_groups.len();
    comp.transform_groups.retain(|g| g.group_id != group_id);
    if comp.transform_groups.len() == prev_len {
        return Err("Groupe parent introuvable.".to_owned());
    }
    comp.keyframes.retain(|k| k.clip_id != group_id);
    comp.validate()
}

pub fn handle_composition_delete_transform_group(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let group_id = required_str(params, "groupId")?;
    mutate_composition(project_id, composition_id, |comp| {
        apply_delete_transform_group(comp, group_id)
    })
}

pub(crate) fn apply_batch_update_keyframes(
    comp: &mut Composition,
    clip_id: &str,
    remove: &[Value],
    upsert: &[Value],
) -> Result<(), String> {
    let is_group = comp.transform_groups.iter().any(|g| g.group_id == clip_id);
    if !is_group {
        if find_visual_clip_timing(comp, clip_id).is_none() {
            return Err("Clip ou groupe de transformation introuvable.".to_owned());
        }
        if let Some(tid) = find_clip_track_id(comp, clip_id)
            && comp.tracks.iter().any(|t| t.track_id == tid && t.locked)
        {
            return Err("La piste de ce clip est verrouillée.".to_owned());
        }
    }

    let duration_us = if is_group {
        let grp = comp
            .transform_groups
            .iter()
            .find(|g| g.group_id == clip_id)
            .ok_or_else(|| "Groupe parent introuvable.".to_owned())?;
        for mid in &grp.member_clip_ids {
            if let Some(tid) = find_clip_track_id(comp, mid)
                && comp.tracks.iter().any(|t| t.track_id == tid && t.locked)
            {
                return Err("Au moins une piste membre du groupe est verrouillée.".to_owned());
            }
        }
        let mut min_start = i64::MAX;
        let mut max_end = 0i64;
        for mid in &grp.member_clip_ids {
            if let Some((s, d)) = find_visual_clip_timing(comp, mid) {
                min_start = min_start.min(s);
                max_end = max_end.max(s + d);
            }
        }
        if min_start == i64::MAX {
            return Err("Groupe parent sans membres valides.".to_owned());
        }
        (max_end - min_start).max(200_000)
    } else {
        find_visual_clip_timing(comp, clip_id)
            .map(|(_, d)| d)
            .unwrap_or(4_000_000)
    };
    let max_frame = max_keyframe_frame(comp, duration_us);

    for item in remove {
        let prop_str = item
            .get("property")
            .and_then(Value::as_str)
            .ok_or_else(|| "Propriété requise dans remove.".to_owned())?;
        let property = parse_animation_property(prop_str)?;
        let frame = item.get("frame").and_then(Value::as_u64).unwrap_or(0) as u32;
        comp.keyframes
            .retain(|k| !(k.clip_id == clip_id && k.property == property && k.frame == frame));
    }

    for item in upsert {
        let prop_str = item
            .get("property")
            .and_then(Value::as_str)
            .ok_or_else(|| "Propriété requise dans upsert.".to_owned())?;
        let property = parse_animation_property(prop_str)?;
        let frame = (item.get("frame").and_then(Value::as_u64).unwrap_or(0) as u32).min(max_frame);
        let value = item
            .get("value")
            .and_then(Value::as_f64)
            .ok_or_else(|| "Valeur numérique requise dans upsert.".to_owned())?;
        let interp_str = item
            .get("interpolation")
            .and_then(Value::as_str)
            .unwrap_or("Linear");
        let interpolation = match interp_str {
            "Hold" | "hold" => KeyframeInterpolation::Hold,
            "CubicBezier" | "cubic_bezier" => KeyframeInterpolation::CubicBezier {
                x1: item.get("x1").and_then(Value::as_f64).unwrap_or(0.42).clamp(0.0, 1.0),
                y1: item.get("y1").and_then(Value::as_f64).unwrap_or(0.0).clamp(-8.0, 8.0),
                x2: item.get("x2").and_then(Value::as_f64).unwrap_or(0.58).clamp(0.0, 1.0),
                y2: item.get("y2").and_then(Value::as_f64).unwrap_or(1.0).clamp(-8.0, 8.0),
            },
            _ => KeyframeInterpolation::Linear,
        };

        if let Some(existing) = comp
            .keyframes
            .iter_mut()
            .find(|k| k.clip_id == clip_id && k.property == property && k.frame == frame)
        {
            existing.value = value;
            existing.interpolation = interpolation;
        } else {
            comp.keyframes.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: clip_id.to_owned(),
                property,
                frame,
                value,
                interpolation,
            });
        }
    }

    comp.validate()
}

pub fn handle_composition_batch_update_keyframes(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let clip_id = required_str(params, "clipId")?;
    let remove = params
        .get("remove")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let upsert = params
        .get("upsert")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    mutate_composition(project_id, composition_id, |comp| {
        apply_batch_update_keyframes(comp, clip_id, &remove, &upsert)
    })
}

fn extract_svg_attr(tag: &str, attr: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let needle = format!("{attr}=");
    let mut idx = 0;
    while let Some(pos) = tag[idx..].find(&needle) {
        let abs = idx + pos;
        let prev_ok = abs == 0
            || bytes[abs - 1].is_ascii_whitespace()
            || bytes[abs - 1] == b'<';
        if prev_ok {
            let after = &tag[abs + needle.len()..];
            let trimmed = after.trim_start();
            if let Some(quote) = trimmed.chars().next()
                && (quote == '"' || quote == '\'')
            {
                let rest = &trimmed[1..];
                if let Some(end) = rest.find(quote) {
                    return Some(rest[..end].trim().to_owned());
                }
            }
        }
        idx = abs + needle.len();
    }
    None
}

fn normalize_svg_color(raw: Option<&str>, fallback: Option<&str>) -> Option<String> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback.map(str::to_owned);
    };
    let lower = s.to_ascii_lowercase();
    if lower == "none" || lower == "transparent" {
        return Some("none".to_owned());
    }
    if lower == "black" {
        return Some("#000000".to_owned());
    }
    if lower == "white" {
        return Some("#ffffff".to_owned());
    }
    if lower == "currentcolor" {
        return Some("accent".to_owned());
    }
    if lower.starts_with('#') {
        if lower.len() == 4 {
            let chars: Vec<char> = lower.chars().collect();
            return Some(format!(
                "#{}{}{}{}{}{}",
                chars[1], chars[1], chars[2], chars[2], chars[3], chars[3]
            ));
        }
        if lower.len() == 7 || lower.len() == 9 {
            return Some(lower[..7].to_owned());
        }
    }
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let nums: Vec<u8> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<u8>().ok())
            .collect();
        if nums.len() == 3 {
            return Some(format!("#{:02x}{:02x}{:02x}", nums[0], nums[1], nums[2]));
        }
    }
    fallback.map(str::to_owned)
}

fn parse_svg_viewbox(markup: &str) -> [f32; 4] {
    if let Some(svg_start) = markup.to_ascii_lowercase().find("<svg")
        && let Some(svg_end) = markup[svg_start..].find('>')
    {
        let tag = &markup[svg_start..svg_start + svg_end + 1];
        if let Some(vb) = extract_svg_attr(tag, "viewBox") {
            let nums: Vec<f32> = vb
                .split(|c: char| c.is_ascii_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .filter_map(|s| s.parse::<f32>().ok())
                .collect();
            if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                return [nums[0], nums[1], nums[2], nums[3]];
            }
        }
        let w = extract_svg_attr(tag, "width")
            .and_then(|s| s.trim_end_matches("px").parse::<f32>().ok())
            .filter(|&v| v > 0.0);
        let h = extract_svg_attr(tag, "height")
            .and_then(|s| s.trim_end_matches("px").parse::<f32>().ok())
            .filter(|&v| v > 0.0);
        if let (Some(w), Some(h)) = (w, h) {
            return [0.0, 0.0, w, h];
        }
    }
    [0.0, 0.0, 100.0, 100.0]
}

pub(crate) fn parse_svg_markup_to_vector_rig(markup: &str) -> Result<(VectorRigSpec, [f32; 4]), String> {
    let vb = parse_svg_viewbox(markup);
    let [vb_x, vb_y, vb_w, vb_h] = vb;
    let mut elements: Vec<VectorRigElement> = Vec::new();
    let mut cursor = 0usize;

    while cursor < markup.len() && elements.len() < MAX_VECTOR_RIG_ELEMENTS {
        let Some(rel_lt) = markup[cursor..].find('<') else {
            break;
        };
        let lt = cursor + rel_lt;
        let Some(rel_gt) = markup[lt..].find('>') else {
            break;
        };
        let gt = lt + rel_gt;
        let tag = &markup[lt..=gt];
        cursor = gt + 1;

        let lower = tag.to_ascii_lowercase();
        if lower.starts_with("<defs")
            || lower.starts_with("<metadata")
            || lower.starts_with("<script")
            || lower.starts_with("<style")
        {
            let end_name = lower
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_start_matches('<');
            let close_tag = format!("</{end_name}>");
            if let Some(close_pos) = markup[cursor..].to_ascii_lowercase().find(&close_tag) {
                cursor += close_pos + close_tag.len();
            }
            continue;
        }

        if lower.starts_with("<path") {
            let Some(d) = extract_svg_attr(tag, "d") else {
                continue;
            };
            if d.is_empty() || d.len() > MAX_SVG_PATH_BYTES {
                continue;
            }
            let Ok(subpaths) = flatten_svg_path(&d) else {
                continue;
            };
            if subpaths.is_empty() || subpaths.len() > MAX_PATH_SUBPATHS {
                continue;
            }
            let stroke = normalize_svg_color(extract_svg_attr(tag, "stroke").as_deref(), None);
            let fill = normalize_svg_color(
                extract_svg_attr(tag, "fill").as_deref(),
                if stroke.is_none() { Some("#ffffff") } else { Some("none") },
            );
            let stroke_width = extract_svg_attr(tag, "stroke-width")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(2.0)
                .clamp(0.0, 32.0);
            let line_cap = match extract_svg_attr(tag, "stroke-linecap").as_deref() {
                Some("butt") => RigLineCap::Butt,
                Some("square") => RigLineCap::Square,
                _ => RigLineCap::Round,
            };
            elements.push(VectorRigElement::Path {
                d,
                view_box: Some(vb),
                fill,
                stroke,
                stroke_width,
                line_cap,
                trim_start: RigNumber::Constant(0.0),
                trim_end: RigNumber::Constant(1.0),
                alpha: RigNumber::Constant(1.0),
            });
        } else if lower.starts_with("<rect") {
            let x = extract_svg_attr(tag, "x").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let y = extract_svg_attr(tag, "y").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let w = extract_svg_attr(tag, "width").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_w);
            let h = extract_svg_attr(tag, "height").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_h);
            let rx = extract_svg_attr(tag, "rx").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let stroke = normalize_svg_color(extract_svg_attr(tag, "stroke").as_deref(), None);
            let fill = normalize_svg_color(extract_svg_attr(tag, "fill").as_deref(), Some("#ffffff"));
            let stroke_width = extract_svg_attr(tag, "stroke-width")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(0.0)
                .clamp(0.0, 32.0);
            elements.push(VectorRigElement::Rect {
                x: RigNumber::Constant(((x - vb_x) / vb_w) * 100.0),
                y: RigNumber::Constant(((y - vb_y) / vb_h) * 100.0),
                w: RigNumber::Constant((w / vb_w) * 100.0),
                h: RigNumber::Constant((h / vb_h) * 100.0),
                rx: (rx / vb_w.max(vb_h)) * 100.0,
                fill,
                stroke,
                stroke_width,
                alpha: RigNumber::Constant(1.0),
            });
        } else if lower.starts_with("<circle") {
            let cx = extract_svg_attr(tag, "cx").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_w * 0.5);
            let cy = extract_svg_attr(tag, "cy").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_h * 0.5);
            let r = extract_svg_attr(tag, "r").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_w.min(vb_h) * 0.4);
            let stroke = normalize_svg_color(extract_svg_attr(tag, "stroke").as_deref(), None);
            let fill = normalize_svg_color(extract_svg_attr(tag, "fill").as_deref(), Some("#ffffff"));
            let stroke_width = extract_svg_attr(tag, "stroke-width")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(0.0)
                .clamp(0.0, 32.0);
            elements.push(VectorRigElement::Circle {
                cx: RigNumber::Constant(((cx - vb_x) / vb_w) * 100.0),
                cy: RigNumber::Constant(((cy - vb_y) / vb_h) * 100.0),
                r: RigNumber::Constant((r / vb_w.min(vb_h)) * 100.0),
                fill,
                stroke,
                stroke_width,
                alpha: RigNumber::Constant(1.0),
            });
        } else if lower.starts_with("<line") {
            let x1 = extract_svg_attr(tag, "x1").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let y1 = extract_svg_attr(tag, "y1").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let x2 = extract_svg_attr(tag, "x2").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_w);
            let y2 = extract_svg_attr(tag, "y2").and_then(|s| s.parse::<f32>().ok()).unwrap_or(vb_h);
            let stroke = normalize_svg_color(extract_svg_attr(tag, "stroke").as_deref(), Some("#ffffff"));
            let stroke_width = extract_svg_attr(tag, "stroke-width")
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(2.0)
                .clamp(0.5, 32.0);
            elements.push(VectorRigElement::Line {
                x1: RigNumber::Constant(((x1 - vb_x) / vb_w) * 100.0),
                y1: RigNumber::Constant(((y1 - vb_y) / vb_h) * 100.0),
                x2: RigNumber::Constant(((x2 - vb_x) / vb_w) * 100.0),
                y2: RigNumber::Constant(((y2 - vb_y) / vb_h) * 100.0),
                stroke,
                stroke_width,
                alpha: RigNumber::Constant(1.0),
            });
        }
    }

    if elements.is_empty() {
        return Err("Aucune primitive vectorielle exploitable trouvée dans ce SVG.".to_owned());
    }
    let rig = VectorRigSpec {
        version: 1,
        elements,
    };
    validate_vector_rig(&rig)?;
    Ok((rig, vb))
}

pub(crate) fn apply_import_svg_graphic(
    comp: &mut Composition,
    clip_id: String,
    markup: &str,
    label: String,
    start_us: i64,
    duration_us: i64,
    x_percent: f32,
    y_percent: f32,
    width_percent: Option<f32>,
    height_percent: Option<f32>,
    requested_track: Option<String>,
) -> Result<usize, String> {
    let (rig, vb) = parse_svg_markup_to_vector_rig(markup)?;
    let count = rig.elements.len();
    let w_pct = width_percent.unwrap_or(44.0).clamp(6.0, 90.0);
    let ratio = if vb[2] > 0.0 { vb[3] / vb[2] } else { 1.0 };
    let h_pct = height_percent
        .unwrap_or_else(|| (w_pct * ratio * (comp.width as f32 / comp.height.max(1) as f32)).clamp(12.0, 85.0))
        .clamp(6.0, 90.0);

    apply_add_graphic(
        comp,
        AddGraphicInput {
            clip_id,
            requested_track,
            create_track_on_drop: false,
            start_us,
            duration_us,
            label,
            color_hex: "#22b8cf".to_owned(),
            x_percent,
            y_percent,
            box_style: TextClipBoxStyle {
                width_percent: Some(w_pct),
                height_percent: Some(h_pct),
                vector_rig: Some(rig),
                ..Default::default()
            },
            placeholder_label: None,
        },
    )?;
    Ok(count)
}

pub fn handle_composition_import_svg_graphic(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let markup = if let Some(m) = params.get("svgMarkup").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        m.to_owned()
    } else if let Some(svg_path) = params.get("svgPath").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
        let resolved = crate::project_media_paths::resolve_existing_media_path(svg_path);
        if !crate::project_media_paths::is_allowed_media_path(&resolved) {
            return Err((
                "forbidden_media_path",
                "Le fichier SVG doit résider dans le hub projet autorisé.".to_owned(),
            ));
        }
        if !resolved
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        {
            return Err(("invalid_params", "Le fichier source doit avoir l’extension .svg.".to_owned()));
        }
        let meta = std::fs::metadata(&resolved)
            .map_err(|e| ("not_found", format!("Fichier SVG introuvable : {e}")))?;
        if meta.len() > 512 * 1024 {
            return Err(("invalid_params", "Fichier SVG trop volumineux (max 512 Ko).".to_owned()));
        }
        std::fs::read_to_string(&resolved)
            .map_err(|e| ("io_error", format!("Lecture SVG impossible : {e}")))?
    } else {
        return Err(("invalid_params", "Paramètre svgMarkup ou svgPath requis.".to_owned()));
    };

    let label = params
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Vecteur SVG")
        .chars()
        .take(120)
        .collect::<String>();
    let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0).max(0);
    let duration_us = params.get("durationUs").and_then(Value::as_i64).unwrap_or(4_000_000).clamp(200_000, 120_000_000);
    let x_percent = params.get("xPercent").and_then(Value::as_f64).unwrap_or(50.0).clamp(0.0, 100.0) as f32;
    let y_percent = params.get("yPercent").and_then(Value::as_f64).unwrap_or(50.0).clamp(0.0, 100.0) as f32;
    let width_percent = params.get("widthPercent").and_then(Value::as_f64).map(|v| v as f32);
    let height_percent = params.get("heightPercent").and_then(Value::as_f64).map(|v| v as f32);
    let requested_track = params.get("trackId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);

    let clip_id = format!("gfx-{}", uuid::Uuid::new_v4().simple());
    let created_clip_id = clip_id.clone();
    let mut element_count = 0usize;

    let mut response = mutate_composition(project_id, composition_id, |comp| {
        element_count = apply_import_svg_graphic(
            comp,
            clip_id.clone(),
            &markup,
            label.clone(),
            start_us,
            duration_us,
            x_percent,
            y_percent,
            width_percent,
            height_percent,
            requested_track.clone(),
        )?;
        Ok(())
    })?;
    response["createdClipId"] = json!(created_clip_id);
    response["elementCount"] = json!(element_count);
    Ok(response)
}

fn rig_number_const(n: &RigNumber, fallback: f32) -> f32 {
    match n {
        RigNumber::Constant(v) => *v,
        _ => fallback,
    }
}

fn project_path_d_to_100(
    d: &str,
    view_box: Option<[f32; 4]>,
    ox: f32,
    oy: f32,
    sx: f32,
    sy: f32,
) -> Option<String> {
    let [vx, vy, vw, vh] = view_box.unwrap_or([0.0, 0.0, 100.0, 100.0]);
    if vw <= 0.0 || vh <= 0.0 {
        return None;
    }
    let subpaths = flatten_svg_path(d).ok()?;
    let mut parts: Vec<String> = Vec::new();
    for sp in subpaths {
        if sp.points.is_empty() {
            continue;
        }
        let mut segs: Vec<String> = Vec::with_capacity(sp.points.len() + 1);
        for (i, [px, py]) in sp.points.iter().enumerate() {
            let nx = ox + ((*px - vx) / vw) * 100.0 * sx;
            let ny = oy + ((*py - vy) / vh) * 100.0 * sy;
            segs.push(format!("{} {nx:.2} {ny:.2}", if i == 0 { "M" } else { "L" }));
        }
        if sp.closed {
            segs.push("Z".to_owned());
        }
        parts.push(segs.join(" "));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn element_to_projected_path_d(el: &VectorRigElement, ox: f32, oy: f32, sx: f32, sy: f32) -> Option<String> {
    match el {
        VectorRigElement::Rect { x, y, w, h, .. } => {
            let rx = ox + rig_number_const(x, 0.0) * sx;
            let ry = oy + rig_number_const(y, 0.0) * sy;
            let rw = rig_number_const(w, 100.0) * sx;
            let rh = rig_number_const(h, 100.0) * sy;
            Some(format!("M {rx:.2} {ry:.2} L {:.2} {ry:.2} L {:.2} {:.2} L {rx:.2} {:.2} Z", rx + rw, rx + rw, ry + rh, ry + rh))
        }
        VectorRigElement::Circle { cx, cy, r, .. } => {
            let x = ox + rig_number_const(cx, 50.0) * sx;
            let y = oy + rig_number_const(cy, 50.0) * sy;
            let rx = rig_number_const(r, 40.0) * sx;
            let ry = rig_number_const(r, 40.0) * sy;
            let kx = rx * 0.552_284_8;
            let ky = ry * 0.552_284_8;
            Some(format!(
                "M {x:.2} {:.2} C {:.2} {:.2} {:.2} {:.2} {:.2} {y:.2} C {:.2} {:.2} {:.2} {:.2} {x:.2} {:.2} C {:.2} {:.2} {:.2} {:.2} {:.2} {y:.2} C {:.2} {:.2} {:.2} {:.2} {x:.2} {:.2} Z",
                y - ry, x + kx, y - ry, x + rx, y - ky, x + rx,
                x + rx, y + ky, x + kx, y + ry, y + ry,
                x - kx, y + ry, x - rx, y + ky, x - rx,
                x - rx, y - ky, x - kx, y - ry, y - ry
            ))
        }
        VectorRigElement::Path { d, view_box, .. } => project_path_d_to_100(d, *view_box, ox, oy, sx, sy),
        _ => None,
    }
}

pub(crate) fn apply_combine_graphics(
    comp: &mut Composition,
    clip_ids: &[String],
    operation: &str,
    new_clip_id: String,
) -> Result<(), String> {
    if !matches!(operation, "merge" | "subtract") {
        return Err(format!("Opération vectorielle inconnue : {operation}"));
    }
    let mut unique_ids: Vec<String> = Vec::new();
    for id in clip_ids {
        let t = id.trim();
        if !t.is_empty() && !unique_ids.iter().any(|x| x == t) {
            unique_ids.push(t.to_owned());
        }
    }
    if unique_ids.len() < 2 {
        return Err("Sélectionnez au moins 2 calques graphiques à combiner.".to_owned());
    }

    let mut sources: Vec<GraphicClip> = Vec::new();
    for cid in &unique_ids {
        let Some(g) = comp.graphic_clips.iter().find(|c| c.clip_id == *cid) else {
            return Err(format!("Calque graphique introuvable : {cid}"));
        };
        if comp.tracks.iter().any(|t| t.track_id == g.track_id && t.locked) {
            return Err("Au moins une piste source est verrouillée.".to_owned());
        }
        sources.push(g.clone());
    }

    let mut min_l = f32::MAX;
    let mut min_t = f32::MAX;
    let mut max_r = f32::MIN;
    let mut max_b = f32::MIN;
    let mut min_start = i64::MAX;
    let mut max_end = 0i64;

    for g in &sources {
        let w = g.box_style.width_percent.unwrap_or(28.0);
        let h = g.box_style.height_percent.unwrap_or(28.0);
        min_l = min_l.min(g.x_percent - w * 0.5);
        min_t = min_t.min(g.y_percent - h * 0.5);
        max_r = max_r.max(g.x_percent + w * 0.5);
        max_b = max_b.max(g.y_percent + h * 0.5);
        min_start = min_start.min(g.start_us);
        max_end = max_end.max(g.start_us + g.duration_us);
    }

    let total_w = (max_r - min_l).max(6.0);
    let total_h = (max_b - min_t).max(6.0);
    let cx = (min_l + total_w * 0.5).clamp(0.0, 100.0);
    let cy = (min_t + total_h * 0.5).clamp(0.0, 100.0);

    let mut combined_elements: Vec<VectorRigElement> = Vec::new();
    if operation == "merge" {
        for g in &sources {
            let gw = g.box_style.width_percent.unwrap_or(28.0);
            let gh = g.box_style.height_percent.unwrap_or(28.0);
            let ox = ((g.x_percent - gw * 0.5 - min_l) / total_w) * 100.0;
            let oy = ((g.y_percent - gh * 0.5 - min_t) / total_h) * 100.0;
            let sx = gw / total_w;
            let sy = gh / total_h;
            if let Some(rig) = &g.box_style.vector_rig {
                for el in &rig.elements {
                    if combined_elements.len() >= MAX_VECTOR_RIG_ELEMENTS {
                        break;
                    }
                    match el {
                        VectorRigElement::Rect { x, y, w, h, rx, fill, stroke, stroke_width, alpha } => {
                            combined_elements.push(VectorRigElement::Rect {
                                x: RigNumber::Constant(ox + rig_number_const(x, 0.0) * sx),
                                y: RigNumber::Constant(oy + rig_number_const(y, 0.0) * sy),
                                w: RigNumber::Constant(rig_number_const(w, 100.0) * sx),
                                h: RigNumber::Constant(rig_number_const(h, 100.0) * sy),
                                rx: *rx,
                                fill: fill.clone(),
                                stroke: stroke.clone(),
                                stroke_width: *stroke_width,
                                alpha: alpha.clone(),
                    });
                        }
                        VectorRigElement::Circle { cx: ecx, cy: ecy, r, fill, stroke, stroke_width, alpha } => {
                            combined_elements.push(VectorRigElement::Circle {
                                cx: RigNumber::Constant(ox + rig_number_const(ecx, 50.0) * sx),
                                cy: RigNumber::Constant(oy + rig_number_const(ecy, 50.0) * sy),
                                r: RigNumber::Constant(rig_number_const(r, 40.0) * sx.min(sy)),
                                fill: fill.clone(),
                                stroke: stroke.clone(),
                                stroke_width: *stroke_width,
                                alpha: alpha.clone(),
                    });
                        }
                        VectorRigElement::Line { x1, y1, x2, y2, stroke, stroke_width, alpha } => {
                            combined_elements.push(VectorRigElement::Line {
                                x1: RigNumber::Constant(ox + rig_number_const(x1, 0.0) * sx),
                                y1: RigNumber::Constant(oy + rig_number_const(y1, 0.0) * sy),
                                x2: RigNumber::Constant(ox + rig_number_const(x2, 100.0) * sx),
                                y2: RigNumber::Constant(oy + rig_number_const(y2, 100.0) * sy),
                                stroke: stroke.clone(),
                                stroke_width: *stroke_width,
                                alpha: alpha.clone(),
                    });
                        }
                        VectorRigElement::Path { d, view_box, fill, stroke, stroke_width, line_cap, trim_start, trim_end, alpha } => {
                            let projected_d = project_path_d_to_100(d, *view_box, ox, oy, sx, sy)
                                .unwrap_or_else(|| d.clone());
                            combined_elements.push(VectorRigElement::Path {
                                d: projected_d,
                                view_box: Some([0.0, 0.0, 100.0, 100.0]),
                                fill: fill.clone(),
                                stroke: stroke.clone(),
                                stroke_width: *stroke_width,
                                line_cap: *line_cap,
                                trim_start: trim_start.clone(),
                                trim_end: trim_end.clone(),
                                alpha: alpha.clone(),
                    });
                        }
                        other => combined_elements.push(other.clone()),
                    }
                }
            } else if combined_elements.len() < MAX_VECTOR_RIG_ELEMENTS {
                combined_elements.push(VectorRigElement::Rect {
                    x: RigNumber::Constant(ox),
                    y: RigNumber::Constant(oy),
                    w: RigNumber::Constant(100.0 * sx),
                    h: RigNumber::Constant(100.0 * sy),
                    rx: 0.0,
                    fill: Some(g.color_hex.clone()),
                    stroke: None,
                    stroke_width: 0.0,
                    alpha: RigNumber::Constant(1.0),
                });
            }
        }
    } else {
        let mut compound_parts: Vec<String> = Vec::new();
        for g in &sources {
            let gw = g.box_style.width_percent.unwrap_or(28.0);
            let gh = g.box_style.height_percent.unwrap_or(28.0);
            let ox = ((g.x_percent - gw * 0.5 - min_l) / total_w) * 100.0;
            let oy = ((g.y_percent - gh * 0.5 - min_t) / total_h) * 100.0;
            let sx = gw / total_w;
            let sy = gh / total_h;
            if let Some(rig) = &g.box_style.vector_rig {
                for el in &rig.elements {
                    if let Some(part) = element_to_projected_path_d(el, ox, oy, sx, sy) {
                        compound_parts.push(part);
                    }
                }
            }
        }
        if compound_parts.is_empty() {
            return Err("Aucune forme convertible pour la soustraction.".to_owned());
        }
        combined_elements.push(VectorRigElement::Path {
            d: compound_parts.join(" "),
            view_box: Some([0.0, 0.0, 100.0, 100.0]),
            fill: Some(sources[0].color_hex.clone()),
            stroke: None,
            stroke_width: 0.0,
            line_cap: RigLineCap::Round,
            trim_start: RigNumber::Constant(0.0),
            trim_end: RigNumber::Constant(1.0),
            alpha: RigNumber::Constant(1.0),
        });
    }

    let rig = VectorRigSpec {
        version: 1,
        elements: combined_elements,
    };
    validate_vector_rig(&rig)?;

    let first = &sources[0];
    let remove_set: HashSet<&str> = unique_ids.iter().map(String::as_str).collect();
    comp.graphic_clips.retain(|g| !remove_set.contains(g.clip_id.as_str()));
    for cid in &unique_ids {
        comp.clip_masks.remove(cid);
        comp.clip_effects.remove(cid);
        comp.clip_blend_modes.remove(cid);
    }
    comp.keyframes.retain(|k| !remove_set.contains(k.clip_id.as_str()));
    for grp in &mut comp.transform_groups {
        grp.member_clip_ids.retain(|id| !remove_set.contains(id.as_str()));
    }
    comp.transform_groups.retain(|g| !g.member_clip_ids.is_empty());

    comp.graphic_clips.push(GraphicClip {
        clip_id: new_clip_id,
        track_id: first.track_id.clone(),
        start_us: min_start,
        duration_us: (max_end - min_start).max(200_000),
        label: if operation == "merge" { "Groupe fusionné".to_owned() } else { "Forme soustraite".to_owned() },
        color_hex: first.color_hex.clone(),
        x_percent: cx,
        y_percent: cy,
        box_style: TextClipBoxStyle {
            width_percent: Some(total_w.clamp(6.0, 100.0)),
            height_percent: Some(total_h.clamp(6.0, 100.0)),
            vector_rig: Some(rig),
            ..Default::default()
        },
        placeholder_label: None,
    });

    comp.validate()
}

pub fn handle_composition_combine_graphics(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let composition_id = required_str(params, "compositionId")?;
    let operation = required_str(params, "operation")?;
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let new_clip_id = format!("gfx-{}", uuid::Uuid::new_v4().simple());
    let created_clip_id = new_clip_id.clone();

    let mut response = mutate_composition(project_id, composition_id, |comp| {
        apply_combine_graphics(comp, &clip_ids, operation, new_clip_id.clone())
    })?;
    response["createdClipId"] = json!(created_clip_id);
    Ok(response)
}

fn apply_percent_alignment(
    x_percent: &mut f32,
    y_percent: &mut f32,
    width_percent: Option<f32>,
    height_percent: Option<f32>,
    alignment: &str,
) {
    match alignment {
        "left" => {
            *x_percent = width_percent
                .map(|w| (w * 0.5).clamp(5.0, 50.0))
                .unwrap_or(12.0);
        }
        "center_h" => *x_percent = 50.0,
        "right" => {
            *x_percent = width_percent
                .map(|w| (100.0 - w * 0.5).clamp(50.0, 95.0))
                .unwrap_or(88.0);
        }
        "top" => {
            *y_percent = height_percent
                .map(|h| (h * 0.5).clamp(5.0, 50.0))
                .unwrap_or(12.0);
        }
        "center_v" => *y_percent = 50.0,
        "bottom" => {
            *y_percent = height_percent
                .map(|h| (100.0 - h * 0.5).clamp(50.0, 95.0))
                .unwrap_or(88.0);
        }
        _ => {}
    }
}

fn find_clip_track_id(comp: &Composition, clip_id: &str) -> Option<String> {
    comp.video_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .map(|c| c.track_id.clone())
        .or_else(|| {
            comp.image_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.clone())
        })
        .or_else(|| {
            comp.text_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.clone())
        })
        .or_else(|| {
            comp.graphic_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.clone())
        })
        .or_else(|| {
            comp.quiz_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.clone())
        })
        .or_else(|| {
            comp.audio_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| c.track_id.clone())
        })
}

fn find_visual_clip_timing(comp: &Composition, clip_id: &str) -> Option<(i64, i64)> {
    comp.video_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .map(|c| (c.start_us, c.duration_us))
        .or_else(|| {
            comp.image_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| (c.start_us, c.duration_us))
        })
        .or_else(|| {
            comp.text_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| (c.start_us, c.duration_us))
        })
        .or_else(|| {
            comp.graphic_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| (c.start_us, c.duration_us))
        })
        .or_else(|| {
            comp.quiz_clips
                .iter()
                .find(|c| c.clip_id == clip_id)
                .map(|c| (c.start_us, c.duration_us))
        })
}

pub(crate) struct AudioReactiveBakeOptions {
    pub property: String,
    pub base_value: Option<f64>,
    pub amplitude: f64,
    pub threshold: f64,
    pub smoothing: f64,
    pub step_frames: u32,
    pub replace_existing: bool,
}

fn clamp_property_value(comp: &Composition, prop: AnimationProperty, val: f64) -> f64 {
    let w = f64::from(comp.width.max(1));
    let h = f64::from(comp.height.max(1));
    let clamped = match prop {
        AnimationProperty::Opacity => val.clamp(0.0, 1.0),
        AnimationProperty::ScaleX | AnimationProperty::ScaleY => val.clamp(0.05, 20.0),
        AnimationProperty::PositionX => val.clamp(-w * 4.0, w * 4.0),
        AnimationProperty::PositionY => val.clamp(-h * 4.0, h * 4.0),
        AnimationProperty::RotationDegrees => val.clamp(-3600.0, 3600.0),
    };
    (clamped * 1000.0).round() / 1000.0
}

fn read_composition_readonly(
    project_id: &str,
    composition_id: &str,
) -> Result<Composition, (&'static str, String)> {
    let store = crate::editing_studio::StudioStore::open().map_err(|e| ("storage_error", e))?;
    let list = store
        .list_compositions(project_id)
        .map_err(|e| ("storage_error", e))?;
    list.into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| ("not_found", format!("Composition introuvable : {composition_id}")))
}

fn ensure_track_unlocked(comp: &Composition, track_id: &str) -> Result<(), String> {
    if comp.tracks.iter().any(|t| t.track_id == track_id && t.locked) {
        return Err("Piste verrouillée.".to_string());
    }
    Ok(())
}

fn resolve_target_timing_and_lock(
    comp: &Composition,
    target_clip_id: &str,
) -> Result<(i64, i64), String> {
    if let Some(grp) = comp
        .transform_groups
        .iter()
        .find(|g| g.group_id == target_clip_id)
    {
        let mut min_start = i64::MAX;
        let mut max_end = 0_i64;
        for mid in &grp.member_clip_ids {
            if let Some(tid) = find_clip_track_id(comp, mid) {
                ensure_track_unlocked(comp, &tid)?;
            }
            if let Some((s, d)) = find_visual_clip_timing(comp, mid) {
                min_start = min_start.min(s);
                max_end = max_end.max(s + d);
            }
        }
        if min_start == i64::MAX {
            return Err("Groupe de transformation sans membre visuel actif.".to_string());
        }
        return Ok((min_start, (max_end - min_start).max(1)));
    }
    if let Some(tid) = find_clip_track_id(comp, target_clip_id) {
        ensure_track_unlocked(comp, &tid)?;
    } else {
        return Err("Calque cible introuvable dans cette composition.".to_string());
    }
    find_visual_clip_timing(comp, target_clip_id)
        .ok_or_else(|| "Le calque cible doit être un calque visuel.".to_string())
}

pub(crate) fn apply_bake_audio_reactive(
    comp: &mut Composition,
    target_clip_id: &str,
    audio_clip_id: &str,
    profile: &crate::editing_studio::peak_profile::PeakProfile,
    opts: &AudioReactiveBakeOptions,
) -> Result<usize, String> {
    if !opts.amplitude.is_finite() || opts.base_value.is_some_and(|v| !v.is_finite()) {
        return Err("Paramètre numérique audio-réactif invalide.".to_owned());
    }
    let (target_start_us, target_duration_us) =
        resolve_target_timing_and_lock(comp, target_clip_id)?;
    let audio_clip = comp
        .audio_clips
        .iter()
        .find(|c| c.clip_id == audio_clip_id)
        .cloned()
        .ok_or_else(|| "Clip audio introuvable dans cette composition.".to_string())?;

    let props = if opts.property.eq_ignore_ascii_case("scalexy")
        || opts.property.eq_ignore_ascii_case("scale_xy")
    {
        vec![AnimationProperty::ScaleX, AnimationProperty::ScaleY]
    } else {
        vec![parse_animation_property(&opts.property)?]
    };

    let threshold = opts.threshold.clamp(0.0, 0.95);
    let smoothing = opts.smoothing.clamp(0.0, 0.95);
    let step_frames = opts.step_frames.clamp(1, 30);

    if opts.replace_existing {
        comp.keyframes
            .retain(|k| !(k.clip_id == target_clip_id && props.contains(&k.property)));
    }

    let max_frame = max_keyframe_frame(comp, target_duration_us);
    let eff_step = step_frames.max((max_frame / 600) + 1);

    let mut frames: Vec<u32> = (0..=max_frame).step_by(eff_step as usize).collect();
    if frames.last().copied() != Some(max_frame) {
        frames.push(max_frame);
    }

    let mut smoothed = 0.0_f64;
    let mut generated_count = 0_usize;

    for frame in frames {
        let comp_t_us = target_start_us + frame_to_us(comp, frame);
        let window_us = frame_to_us(comp, eff_step).max(10_000);
        let raw_peak = if comp_t_us >= audio_clip.start_us
            && comp_t_us < audio_clip.start_us + audio_clip.duration_us
        {
            let media_start_us = audio_clip.source_in_us + (comp_t_us - audio_clip.start_us);
            f64::from(
                profile
                    .max_in_range(media_start_us, media_start_us + window_us)
                    .unwrap_or(0.0),
            ) * f64::from(audio_clip.gain.max(0.0))
        } else {
            0.0
        };

        let gated = if raw_peak <= threshold {
            0.0
        } else {
            ((raw_peak - threshold) / (1.0 - threshold).max(0.05)).clamp(0.0, 1.5)
        };
        smoothed = smoothed * smoothing + gated * (1.0 - smoothing);

        for &prop in &props {
            let base = opts.base_value.unwrap_or_else(|| prop.default_value());
            let raw_val = base + smoothed * opts.amplitude;
            let value = clamp_property_value(comp, prop, raw_val);
            if let Some(existing) = comp
                .keyframes
                .iter_mut()
                .find(|k| k.clip_id == target_clip_id && k.property == prop && k.frame == frame)
            {
                existing.value = value;
                existing.interpolation = KeyframeInterpolation::Linear;
            } else {
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: uuid::Uuid::new_v4().to_string(),
                    clip_id: target_clip_id.to_string(),
                    property: prop,
                    frame,
                    value,
                    interpolation: KeyframeInterpolation::Linear,
                });
            }
            generated_count += 1;
        }
    }

    comp.validate()?;
    Ok(generated_count)
}

pub fn handle_composition_bake_audio_reactive(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let cid = required_str(params, "compositionId")?;
    let target_clip_id = required_str(params, "targetClipId")?.to_string();
    let audio_clip_id = required_str(params, "audioClipId")?.to_string();

    let opts = AudioReactiveBakeOptions {
        property: params
            .get("property")
            .and_then(Value::as_str)
            .unwrap_or("ScaleXY")
            .to_string(),
        base_value: params.get("baseValue").and_then(Value::as_f64),
        amplitude: params
            .get("amplitude")
            .and_then(Value::as_f64)
            .unwrap_or(0.25),
        threshold: params
            .get("threshold")
            .and_then(Value::as_f64)
            .unwrap_or(0.15),
        smoothing: params
            .get("smoothing")
            .and_then(Value::as_f64)
            .unwrap_or(0.65),
        step_frames: params
            .get("stepFrames")
            .and_then(Value::as_u64)
            .unwrap_or(2) as u32,
        replace_existing: params
            .get("replaceExisting")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    };

    let comp_ro = read_composition_readonly(project_id, cid)?;
    let audio_clip = comp_ro
        .audio_clips
        .iter()
        .find(|c| c.clip_id == audio_clip_id)
        .ok_or_else(|| ("not_found", "Clip audio introuvable dans cette composition.".to_string()))?;
    let asset = comp_ro
        .assets
        .iter()
        .find(|a| a.asset_id == audio_clip.asset_id)
        .ok_or_else(|| ("not_found", "Asset audio introuvable dans cette composition.".to_string()))?;

    let profile = crate::editing_studio::peak_profile::load_or_build(
        std::path::Path::new(&asset.path),
        asset.duration_us,
    )
    .map_err(|e| ("peak_profile_error", e))?;

    let mut generated_count = 0_usize;
    let mut response = mutate_composition(project_id, cid, |comp| {
        generated_count =
            apply_bake_audio_reactive(comp, &target_clip_id, &audio_clip_id, &profile, &opts)?;
        Ok(())
    })?;
    response["generatedKeyframesCount"] = json!(generated_count);
    Ok(response)
}

pub(crate) struct Camera25dOptions {
    pub start_us: i64,
    pub duration_us: i64,
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub tilt_deg: f64,
    pub easing: String,
    pub track_depths: std::collections::HashMap<String, f64>,
    pub clip_ids: Option<Vec<String>>,
}

pub(crate) fn apply_camera_25d(
    comp: &mut Composition,
    opts: &Camera25dOptions,
) -> Result<usize, String> {
    let start_us = opts.start_us.max(0);
    let duration_us = opts.duration_us.clamp(100_000, 120_000_000);
    let end_us = start_us + duration_us;
    let zoom = opts.zoom.clamp(0.5, 2.5);
    let pan_x = opts.pan_x.clamp(-1200.0, 1200.0);
    let pan_y = opts.pan_y.clamp(-1200.0, 1200.0);
    let tilt_deg = opts.tilt_deg.clamp(-35.0, 35.0);

    let locked_tracks: std::collections::HashSet<String> = comp
        .tracks
        .iter()
        .filter(|t| t.locked)
        .map(|t| t.track_id.clone())
        .collect();

    let mut targets: Vec<(String, String, i64, i64)> = Vec::new();
    let mut push_if_active = |clip_id: &str, track_id: &str, cs: i64, cd: i64| {
        if locked_tracks.contains(track_id) {
            return;
        }
        if let Some(ref filter) = opts.clip_ids
            && !filter.iter().any(|id| id == clip_id)
        {
            return;
        }
        if cs < end_us && (cs + cd) > start_us {
            targets.push((clip_id.to_string(), track_id.to_string(), cs, cd));
        }
    };

    for c in &comp.video_clips {
        push_if_active(&c.clip_id, &c.track_id, c.start_us, c.duration_us);
    }
    for c in &comp.image_clips {
        push_if_active(&c.clip_id, &c.track_id, c.start_us, c.duration_us);
    }
    for c in &comp.text_clips {
        push_if_active(&c.clip_id, &c.track_id, c.start_us, c.duration_us);
    }
    for c in &comp.graphic_clips {
        push_if_active(&c.clip_id, &c.track_id, c.start_us, c.duration_us);
    }
    for c in &comp.quiz_clips {
        push_if_active(&c.clip_id, &c.track_id, c.start_us, c.duration_us);
    }

    if targets.is_empty() {
        return Err(
            "Aucun calque visuel déverrouillé actif sur cette plage pour la caméra 2.5D."
                .to_string(),
        );
    }

    let interp = match opts.easing.as_str() {
        "linear" => KeyframeInterpolation::Linear,
        "ease_out_expo" => KeyframeInterpolation::CubicBezier {
            x1: 0.16,
            y1: 1.0,
            x2: 0.3,
            y2: 1.0,
        },
        _ => KeyframeInterpolation::CubicBezier {
            x1: 0.42,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        },
    };

    let mut affected_clips = 0_usize;
    for (clip_id, track_id, clip_start_us, clip_duration_us) in targets {
        let depth = opts
            .track_depths
            .get(&track_id)
            .copied()
            .unwrap_or(0.0)
            .clamp(-1.0, 1.0);
        let parallax_factor = 1.0 + depth * 0.65;
        let zoom_factor = zoom.powf(1.0 + depth * 0.35).clamp(0.25, 4.0);
        let max_f = max_keyframe_frame(comp, clip_duration_us);
        let f_start = us_to_frame(comp, (start_us - clip_start_us).max(0)).min(max_f);
        let f_end = us_to_frame(comp, (end_us - clip_start_us).max(0)).min(max_f);
        if f_end <= f_start {
            continue;
        }

        let start_local_us = frame_to_us(comp, f_start);
        let start_px = crate::editing_studio::evaluate_property(comp, &clip_id, AnimationProperty::PositionX, start_local_us);
        let start_py = crate::editing_studio::evaluate_property(comp, &clip_id, AnimationProperty::PositionY, start_local_us);
        let start_sx = crate::editing_studio::evaluate_property(comp, &clip_id, AnimationProperty::ScaleX, start_local_us);
        let start_sy = crate::editing_studio::evaluate_property(comp, &clip_id, AnimationProperty::ScaleY, start_local_us);
        let start_rot =
            crate::editing_studio::evaluate_property(comp, &clip_id, AnimationProperty::RotationDegrees, start_local_us);

        let mut upsert_kf = |prop: AnimationProperty, frame: u32, value: f64, it: KeyframeInterpolation| {
            let v = clamp_property_value(comp, prop, value);
            if let Some(existing) = comp
                .keyframes
                .iter_mut()
                .find(|k| k.clip_id == clip_id && k.property == prop && k.frame == frame)
            {
                existing.value = v;
                existing.interpolation = it;
            } else {
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: uuid::Uuid::new_v4().to_string(),
                    clip_id: clip_id.clone(),
                    property: prop,
                    frame,
                    value: v,
                    interpolation: it,
                });
            }
        };

        upsert_kf(AnimationProperty::PositionX, f_start, start_px, interp.clone());
        upsert_kf(
            AnimationProperty::PositionX,
            f_end,
            start_px + pan_x * parallax_factor,
            KeyframeInterpolation::Linear,
        );
        upsert_kf(AnimationProperty::PositionY, f_start, start_py, interp.clone());
        upsert_kf(
            AnimationProperty::PositionY,
            f_end,
            start_py + pan_y * parallax_factor,
            KeyframeInterpolation::Linear,
        );
        upsert_kf(AnimationProperty::ScaleX, f_start, start_sx, interp.clone());
        upsert_kf(
            AnimationProperty::ScaleX,
            f_end,
            (start_sx * zoom_factor).clamp(0.05, 20.0),
            KeyframeInterpolation::Linear,
        );
        upsert_kf(AnimationProperty::ScaleY, f_start, start_sy, interp.clone());
        upsert_kf(
            AnimationProperty::ScaleY,
            f_end,
            (start_sy * zoom_factor).clamp(0.05, 20.0),
            KeyframeInterpolation::Linear,
        );
        if tilt_deg.abs() > 0.001 {
            upsert_kf(AnimationProperty::RotationDegrees, f_start, start_rot, interp.clone());
            upsert_kf(
                AnimationProperty::RotationDegrees,
                f_end,
                start_rot + tilt_deg * (1.0 + depth * 0.25),
                KeyframeInterpolation::Linear,
            );
        }
        affected_clips += 1;
    }

    if affected_clips == 0 {
        return Err("Aucun calque n'a une durée suffisante sur cette plage.".to_string());
    }
    comp.validate()?;
    Ok(affected_clips)
}

pub fn handle_composition_apply_camera_25d(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let cid = required_str(params, "compositionId")?;

    let mut track_depths = std::collections::HashMap::new();
    if let Some(obj) = params.get("trackDepths").and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(num) = v.as_f64() {
                track_depths.insert(k.clone(), num);
            }
        }
    }
    let clip_ids = params
        .get("clipIds")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        });

    let opts = Camera25dOptions {
        start_us: params.get("startUs").and_then(Value::as_i64).unwrap_or(0),
        duration_us: params
            .get("durationUs")
            .and_then(Value::as_i64)
            .unwrap_or(3_000_000),
        pan_x: params.get("panX").and_then(Value::as_f64).unwrap_or(0.0),
        pan_y: params.get("panY").and_then(Value::as_f64).unwrap_or(0.0),
        zoom: params.get("zoom").and_then(Value::as_f64).unwrap_or(1.12),
        tilt_deg: params.get("tiltDeg").and_then(Value::as_f64).unwrap_or(0.0),
        easing: params
            .get("easing")
            .and_then(Value::as_str)
            .unwrap_or("ease")
            .to_string(),
        track_depths,
        clip_ids,
    };

    let mut affected = 0_usize;
    let mut response = mutate_composition(project_id, cid, |comp| {
        affected = apply_camera_25d(comp, &opts)?;
        Ok(())
    })?;
    response["affectedClips"] = json!(affected);
    Ok(response)
}

pub(crate) fn build_motion_scene_json(comp: &Composition) -> Value {
    let graphics: Vec<Value> = comp
        .graphic_clips
        .iter()
        .map(|g| {
            json!({
                "clip_id": g.clip_id,
                "track_id": g.track_id,
                "start_us": g.start_us,
                "duration_us": g.duration_us,
                "label": g.label,
                "color_hex": g.color_hex,
                "x_percent": g.x_percent,
                "y_percent": g.y_percent,
                "box_style": g.box_style,
            })
        })
        .collect();

    let mut kf_map: std::collections::BTreeMap<String, Vec<Value>> =
        std::collections::BTreeMap::new();
    for k in &comp.keyframes {
        let mut entry = json!({
            "property": k.property,
            "frame": k.frame,
            "value": k.value,
        });
        match k.interpolation {
            KeyframeInterpolation::Hold => {
                entry["interpolation"] = json!("Hold");
            }
            KeyframeInterpolation::Linear => {
                entry["interpolation"] = json!("Linear");
            }
            KeyframeInterpolation::CubicBezier { x1, y1, x2, y2 } => {
                entry["interpolation"] = json!("CubicBezier");
                entry["x1"] = json!(x1);
                entry["y1"] = json!(y1);
                entry["x2"] = json!(x2);
                entry["y2"] = json!(y2);
            }
        }
        kf_map.entry(k.clip_id.clone()).or_default().push(entry);
    }

    let keyframes: Vec<Value> = kf_map
        .into_iter()
        .map(|(clip_id, upsert)| {
            json!({
                "clip_id": clip_id,
                "upsert": upsert,
            })
        })
        .collect();

    json!({
        "schema_version": "motion-scene-patch.v1",
        "composition_meta": {
            "composition_id": comp.composition_id,
            "name": comp.name,
            "width": comp.width,
            "height": comp.height,
            "fps_num": comp.fps_num,
            "fps_den": comp.fps_den,
        },
        "graphics": graphics,
        "masks": comp.clip_masks,
        "transform_groups": comp.transform_groups,
        "keyframes": keyframes,
    })
}

pub(crate) fn apply_motion_scene_json(
    comp: &mut Composition,
    patch: &Value,
) -> Result<Value, String> {
    if patch.get("schema_version").and_then(Value::as_str) != Some("motion-scene-patch.v1") {
        return Err("schema_version invalide : attendu 'motion-scene-patch.v1'.".to_string());
    }

    let mut graphics_applied = 0_usize;
    if let Some(graphics) = patch.get("graphics").and_then(Value::as_array) {
        for g in graphics {
            let clip_id_opt = g
                .get("clip_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            if let Some(cid) = clip_id_opt
                && comp.graphic_clips.iter().any(|c| c.clip_id == cid)
            {
                apply_update_graphic(comp, cid, g)?;
                graphics_applied += 1;
                continue;
            }
            let color_hex = g
                .get("color_hex")
                .and_then(Value::as_str)
                .unwrap_or("#22b8cf")
                .to_string();
            if parse_color(&color_hex).is_none() {
                return Err(format!("Couleur invalide : {color_hex}"));
            }
            let box_style: TextClipBoxStyle = match g.get("box_style") {
                Some(v) if !v.is_null() => serde_json::from_value(v.clone())
                    .map_err(|e| format!("box_style invalide : {e}"))?,
                _ => TextClipBoxStyle::default(),
            };
            if let Some(ref rig) = box_style.vector_rig {
                validate_vector_rig(rig)?;
            }
            let input = AddGraphicInput {
                clip_id: clip_id_opt
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("gfx-{}", uuid::Uuid::new_v4().simple())),
                requested_track: g.get("track_id").and_then(Value::as_str).map(ToString::to_string),
                create_track_on_drop: false,
                start_us: g.get("start_us").and_then(Value::as_i64).unwrap_or(0),
                duration_us: g.get("duration_us").and_then(Value::as_i64).unwrap_or(3_000_000),
                label: g.get("label").and_then(Value::as_str).unwrap_or("Graphique").to_string(),
                placeholder_label: None,
                color_hex,
                x_percent: g.get("x_percent").and_then(Value::as_f64).unwrap_or(50.0) as f32,
                y_percent: g.get("y_percent").and_then(Value::as_f64).unwrap_or(50.0) as f32,
                box_style,
            };
            apply_add_graphic(comp, input)?;
            graphics_applied += 1;
        }
    }

    let mut masks_applied = 0_usize;
    if let Some(masks) = patch.get("masks").and_then(Value::as_object) {
        for (clip_id, mask_val) in masks {
            apply_set_clip_mask(comp, clip_id, mask_val)?;
            masks_applied += 1;
        }
    }

    let mut groups_applied = 0_usize;
    if let Some(groups) = patch.get("transform_groups").and_then(Value::as_array) {
        for grp in groups {
            let group_id = grp.get("group_id").and_then(Value::as_str);
            let name = grp.get("name").and_then(Value::as_str);
            let members: Vec<String> = grp
                .get("member_clip_ids")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(ToString::to_string).collect())
                .unwrap_or_default();
            apply_upsert_transform_group(comp, group_id, name, &members)?;
            groups_applied += 1;
        }
    }

    let mut keyframes_batches_applied = 0_usize;
    if let Some(batches) = patch.get("keyframes").and_then(Value::as_array) {
        for batch in batches {
            let clip_id = batch
                .get("clip_id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "keyframes[].clip_id requis".to_string())?;
            let remove = batch
                .get("remove")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let upsert = batch
                .get("upsert")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            apply_batch_update_keyframes(comp, clip_id, &remove, &upsert)?;
            keyframes_batches_applied += 1;
        }
    }

    comp.validate()?;
    Ok(json!({
        "graphicsApplied": graphics_applied,
        "masksApplied": masks_applied,
        "groupsApplied": groups_applied,
        "keyframesBatchesApplied": keyframes_batches_applied,
    }))
}

pub fn handle_composition_export_motion_scene_json(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let cid = required_str(params, "compositionId")?;
    let comp = read_composition_readonly(project_id, cid)?;
    Ok(json!({ "scene": build_motion_scene_json(&comp) }))
}

pub fn handle_composition_apply_motion_scene_json(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let cid = required_str(params, "compositionId")?;
    let patch_val = match params.get("patch") {
        Some(Value::String(raw)) => serde_json::from_str::<Value>(raw)
            .map_err(|e| ("invalid_params", format!("JSON patch invalide: {e}")))?,
        Some(v) if v.is_object() => v.clone(),
        _ => return Err(("invalid_params", "Paramètre 'patch' (objet JSON ou chaîne JSON) requis".to_string())),
    };

    let mut summary = Value::Null;
    let mut response = mutate_composition(project_id, cid, |comp| {
        summary = apply_motion_scene_json(comp, &patch_val)?;
        Ok(())
    })?;
    response["appliedSummary"] = summary;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        ClipMaskShape, CompositionAspectRatio, CompositionAsset, CompositionAssetKind,
        TemplateInstanceMetadata, VideoClip,
    };

    fn test_comp() -> Composition {
        Composition::blank_with_aspect_ratio(
            "proj-test",
            "Test Motion",
            CompositionAspectRatio::Landscape16x9,
        )
    }

    #[test]
    fn add_graphic_with_vector_rig_validates_and_persists() {
        let mut comp = test_comp();
        let rig: VectorRigSpec = serde_json::from_value(json!({
            "version": 1,
            "elements": [
                {
                    "kind": "rect",
                    "x": 10.0,
                    "y": 10.0,
                    "w": 80.0,
                    "h": 80.0,
                    "rx": 6.0,
                    "fill": "surface",
                    "stroke": "accent",
                    "stroke_width": 2.0
                },
                {
                    "kind": "path",
                    "d": "M 10 50 L 90 50",
                    "stroke": "accent",
                    "stroke_width": 3.0,
                    "trim_start": 0.0,
                    "trim_end": { "from": 0.0, "to": 1.0, "phase": "intro", "easing": "ease_out" }
                }
            ]
        }))
        .expect("valid rig");
        validate_vector_rig(&rig).expect("validate rig");

        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "gfx-1".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "Cadre & Tracé".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle {
                    width_percent: Some(28.0),
                    height_percent: Some(28.0),
                    vector_rig: Some(rig),
                    ..Default::default()
                },
                placeholder_label: None,
            },
        )
        .expect("add graphic");

        assert_eq!(comp.graphic_clips.len(), 1);
        assert!(comp.graphic_clips[0].box_style.vector_rig.is_some());
    }

    #[test]
    fn update_graphic_updates_style_and_vector_rig_respecting_lock() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "gfx-upd".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "Initial".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add");

        apply_update_graphic(
            &mut comp,
            "gfx-upd",
            &json!({
                "label": "Modifié",
                "boxStyle": { "widthPercent": 42.0, "cornerRadiusPx": 12.0 }
            }),
        )
        .expect("update");
        assert_eq!(comp.graphic_clips[0].label, "Modifié");

        comp.tracks[0].locked = true;
        let err = apply_update_graphic(&mut comp, "gfx-upd", &json!({ "label": "Bloqué" }))
            .expect_err("should fail when locked");
        assert!(err.contains("verrouillée"));
    }

    #[test]
    fn set_clip_mask_adds_updates_and_removes_mask() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "gfx-mask".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "Masquable".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add");

        apply_set_clip_mask(
            &mut comp,
            "gfx-mask",
            &json!({
                "shape": "rounded_rect",
                "x_percent": 50.0,
                "y_percent": 50.0,
                "width_percent": 60.0,
                "height_percent": 60.0,
                "corner_radius_px": 14.0,
                "feather_px": 0.0,
                "invert": false
            }),
        )
        .expect("set mask");
        assert!(comp.clip_masks.contains_key("gfx-mask"));

        apply_set_clip_mask(&mut comp, "gfx-mask", &Value::Null).expect("remove mask");
        assert!(!comp.clip_masks.contains_key("gfx-mask"));
        let _ = ClipMaskShape::Ellipse;
    }

    #[test]
    fn align_clips_centers_text_and_resets_video_position_keyframe() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "gfx-align".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "Align".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 15.0,
                y_percent: 20.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add graphic");

        comp.assets.push(CompositionAsset {
            asset_id: "asset-1".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "clip.mp4".to_owned(),
            path: "clip.mp4".to_owned(),
            sha256: "a".repeat(64),
            duration_us: 10_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        let tid = comp.tracks[0].track_id.clone();
        comp.video_clips.push(VideoClip {
            clip_id: "vid-align-1".to_owned(),
            track_id: tid,
            asset_id: "asset-1".to_owned(),
            start_us: 5_000_000,
            duration_us: 4_000_000,
            source_in_us: 0,
        });

        apply_align_clips(
            &mut comp,
            &["gfx-align".to_owned(), "vid-align-1".to_owned()],
            "center_h",
            6_000_000,
        )
        .expect("align");

        assert_eq!(comp.graphic_clips[0].x_percent, 50.0);
        let kfs: Vec<_> = comp
            .keyframes
            .iter()
            .filter(|k| k.clip_id == "vid-align-1")
            .collect();
        assert_eq!(kfs.len(), 1);
        assert_eq!(kfs[0].value, 0.0);
    }

    #[test]
    fn toggle_template_collapse_flips_is_collapsed_flag() {
        let mut comp = test_comp();
        for cid in ["clip-master", "clip-child"] {
            apply_add_graphic(
                &mut comp,
                AddGraphicInput {
                    clip_id: cid.to_owned(),
                    requested_track: None,
                    create_track_on_drop: false,
                    start_us: 0,
                    duration_us: 4_000_000,
                    label: cid.to_owned(),
                    color_hex: "#22b8cf".to_owned(),
                    x_percent: 50.0,
                    y_percent: 50.0,
                    box_style: TextClipBoxStyle::default(),
                    placeholder_label: None,
                },
            )
            .expect("add");
        }
        let tid = comp.tracks[0].track_id.clone();
        let _ = comp.link_clip_group(vec!["clip-master".into(), "clip-child".into()]);
        comp.template_instances.push(TemplateInstanceMetadata {
            instance_id: "inst-1".to_owned(),
            template_id: "tpl-quiz".to_owned(),
            template_version: 1,
            category: "quiz".to_owned(),
            master_clip_id: "clip-master".to_owned(),
            member_clip_ids: vec!["clip-master".to_owned(), "clip-child".to_owned()],
            role_clip_ids: std::collections::BTreeMap::from([
                ("master".to_owned(), vec!["clip-master".to_owned()]),
                ("child".to_owned(), vec!["clip-child".to_owned()]),
            ]),
            generated_keyframe_ids: vec![],
            tracks_generated_keyframes: false,
            parameters: std::collections::BTreeMap::new(),
            parameter_kinds: std::collections::BTreeMap::new(),
            track_ids: std::collections::BTreeMap::from([("main".to_owned(), tid)]),
            start_us: 0,
            duration_us: 4_000_000,
            is_collapsed: false,
        });

        let state1 = apply_toggle_template_collapse(&mut comp, "inst-1", None).expect("toggle 1");
        assert!(state1);
        let state2 = apply_toggle_template_collapse(&mut comp, "inst-1", None).expect("toggle 2");
        assert!(!state2);
    }

    #[test]
    fn upsert_transform_group_creates_reassigns_and_prunes_empty_previous_group() {
        let mut comp = test_comp();
        for cid in ["g1", "g2"] {
            apply_add_graphic(
                &mut comp,
                AddGraphicInput {
                    clip_id: cid.to_owned(),
                    requested_track: None,
                    create_track_on_drop: false,
                    start_us: 0,
                    duration_us: 4_000_000,
                    label: cid.to_owned(),
                    color_hex: "#22b8cf".to_owned(),
                    x_percent: 50.0,
                    y_percent: 50.0,
                    box_style: TextClipBoxStyle::default(),
                    placeholder_label: None,
                },
            )
            .expect("add");
        }
        let grp_a = apply_upsert_transform_group(&mut comp, None, Some("Groupe A"), &["g1".to_owned()])
            .expect("upsert A");
        assert_eq!(comp.transform_groups.len(), 1);

        let grp_b = apply_upsert_transform_group(
            &mut comp,
            None,
            Some("Groupe B"),
            &["g1".to_owned(), "g2".to_owned()],
        )
        .expect("upsert B");
        assert_ne!(grp_a, grp_b);
        assert_eq!(comp.transform_groups.len(), 1);
        assert_eq!(comp.transform_groups[0].group_id, grp_b);
    }

    #[test]
    fn delete_transform_group_removes_group_and_its_keyframes() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "g1".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "g1".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add");
        let grp_id = apply_upsert_transform_group(&mut comp, None, Some("Null 1"), &["g1".to_owned()])
            .expect("upsert");
        apply_batch_update_keyframes(
            &mut comp,
            &grp_id,
            &[],
            &[json!({ "property": "PositionX", "frame": 0, "value": 10.0, "interpolation": "Linear" })],
        )
        .expect("add kf");
        assert_eq!(comp.keyframes.len(), 1);

        apply_delete_transform_group(&mut comp, &grp_id).expect("delete");
        assert!(comp.transform_groups.is_empty());
        assert!(comp.keyframes.is_empty());
    }

    #[test]
    fn batch_update_keyframes_moves_and_eases_multiple_keys_atomically() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "g1".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "g1".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add");
        apply_batch_update_keyframes(
            &mut comp,
            "g1",
            &[],
            &[
                json!({ "property": "PositionX", "frame": 0, "value": 0.0, "interpolation": "Linear" }),
                json!({ "property": "PositionX", "frame": 30, "value": 100.0, "interpolation": "Linear" }),
            ],
        )
        .expect("seed");
        apply_batch_update_keyframes(
            &mut comp,
            "g1",
            &[json!({ "property": "PositionX", "frame": 30 })],
            &[json!({ "property": "PositionX", "frame": 45, "value": 100.0, "interpolation": "CubicBezier", "x1": 0.42, "y1": 0.0, "x2": 0.58, "y2": 1.0 })],
        )
        .expect("batch");
        assert_eq!(comp.keyframes.len(), 2);
        assert!(comp.keyframes.iter().any(|k| k.frame == 45));
    }

    #[test]
    fn batch_update_keyframes_supports_transform_group_target() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "g1".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "g1".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add");
        let grp_id = apply_upsert_transform_group(&mut comp, None, Some("Null"), &["g1".to_owned()])
            .expect("upsert");
        apply_batch_update_keyframes(
            &mut comp,
            &grp_id,
            &[],
            &[json!({ "property": "ScaleX", "frame": 10, "value": 1.5, "interpolation": "Linear" })],
        )
        .expect("batch group");
        assert_eq!(comp.keyframes.len(), 1);
        assert_eq!(comp.keyframes[0].clip_id, grp_id);
    }

    #[test]
    fn batch_update_keyframes_rejects_locked_track() {
        let mut comp = test_comp();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "g1".to_owned(),
                requested_track: None,
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 4_000_000,
                label: "g1".to_owned(),
                color_hex: "#22b8cf".to_owned(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: TextClipBoxStyle::default(),
                placeholder_label: None,
            },
        )
        .expect("add");
        comp.tracks[0].locked = true;
        let err = apply_batch_update_keyframes(
            &mut comp,
            "g1",
            &[],
            &[json!({ "property": "PositionX", "frame": 0, "value": 0.0 })],
        )
        .expect_err("locked");
        assert!(err.contains("verrouillée"));
    }

    #[test]
    fn import_svg_graphic_parses_viewbox_paths_and_primitives() {
        let mut comp = test_comp();
        let svg = r##"<svg viewBox="0 0 200 100"><rect x="10" y="10" width="80" height="80" fill="#22b8cf"/><path d="M 100 10 L 180 90" stroke="#ffffff" stroke-width="4"/></svg>"##;
        let count = apply_import_svg_graphic(
            &mut comp,
            "gfx-svg-1".to_owned(),
            svg,
            "Logo SVG".to_owned(),
            0,
            4_000_000,
            50.0,
            50.0,
            None,
            None,
            None,
        )
        .expect("import svg");
        assert_eq!(count, 2);
        assert_eq!(comp.graphic_clips.len(), 1);
        let rig = comp.graphic_clips[0].box_style.vector_rig.as_ref().expect("rig");
        assert_eq!(rig.elements.len(), 2);
    }

    #[test]
    fn import_svg_graphic_rejects_empty_or_invalid_svg() {
        let mut comp = test_comp();
        let err = apply_import_svg_graphic(
            &mut comp,
            "gfx-bad".to_owned(),
            "<svg></svg>",
            "Vide".to_owned(),
            0,
            4_000_000,
            50.0,
            50.0,
            None,
            None,
            None,
        )
        .expect_err("empty svg");
        assert!(err.contains("Aucune primitive"));
    }

    #[test]
    fn combine_graphics_merges_two_vector_layers_atomically() {
        let mut comp = test_comp();
        for (id, x) in [("g1", 30.0), ("g2", 70.0)] {
            apply_add_graphic(
                &mut comp,
                AddGraphicInput {
                    clip_id: id.to_owned(),
                    requested_track: None,
                    create_track_on_drop: false,
                    start_us: 0,
                    duration_us: 4_000_000,
                    label: id.to_owned(),
                    color_hex: "#22b8cf".to_owned(),
                    x_percent: x,
                    y_percent: 50.0,
                    box_style: TextClipBoxStyle {
                        width_percent: Some(20.0),
                        height_percent: Some(20.0),
                        vector_rig: Some(VectorRigSpec {
                            version: 1,
                            elements: vec![VectorRigElement::Rect {
                                x: RigNumber::Constant(0.0),
                                y: RigNumber::Constant(0.0),
                                w: RigNumber::Constant(100.0),
                                h: RigNumber::Constant(100.0),
                                rx: 0.0,
                                fill: Some("#22b8cf".to_owned()),
                                stroke: None,
                                stroke_width: 0.0,
                                alpha: RigNumber::Constant(1.0),
                    }],
                    }),
                        ..Default::default()
                    },
                    placeholder_label: None,
                },
            )
            .expect("add");
        }
        apply_combine_graphics(&mut comp, &["g1".to_owned(), "g2".to_owned()], "merge", "gfx-merged".to_owned())
            .expect("merge");
        assert_eq!(comp.graphic_clips.len(), 1);
        assert_eq!(comp.graphic_clips[0].clip_id, "gfx-merged");
        assert_eq!(comp.graphic_clips[0].box_style.vector_rig.as_ref().unwrap().elements.len(), 2);
    }

    #[test]
    fn combine_graphics_subtract_builds_compound_evenodd_path() {
        let mut comp = test_comp();
        for (id, x) in [("g1", 40.0), ("g2", 50.0)] {
            apply_add_graphic(
                &mut comp,
                AddGraphicInput {
                    clip_id: id.to_owned(),
                    requested_track: None,
                    create_track_on_drop: false,
                    start_us: 0,
                    duration_us: 4_000_000,
                    label: id.to_owned(),
                    color_hex: "#22b8cf".to_owned(),
                    x_percent: x,
                    y_percent: 50.0,
                    box_style: TextClipBoxStyle {
                        width_percent: Some(24.0),
                        height_percent: Some(24.0),
                        vector_rig: Some(VectorRigSpec {
                            version: 1,
                            elements: vec![VectorRigElement::Rect {
                                x: RigNumber::Constant(0.0),
                                y: RigNumber::Constant(0.0),
                                w: RigNumber::Constant(100.0),
                                h: RigNumber::Constant(100.0),
                                rx: 0.0,
                                fill: Some("#22b8cf".to_owned()),
                                stroke: None,
                                stroke_width: 0.0,
                                alpha: RigNumber::Constant(1.0),
                    }],
                    }),
                        ..Default::default()
                    },
                    placeholder_label: None,
                },
            )
            .expect("add");
        }
        apply_combine_graphics(&mut comp, &["g1".to_owned(), "g2".to_owned()], "subtract", "gfx-sub".to_owned())
            .expect("subtract");
        assert_eq!(comp.graphic_clips.len(), 1);
        let rig = comp.graphic_clips[0].box_style.vector_rig.as_ref().unwrap();
        assert_eq!(rig.elements.len(), 1);
        assert!(matches!(rig.elements[0], VectorRigElement::Path { .. }));
    }

    #[test]
    fn combine_graphics_projects_lines_and_paths_preserving_relative_positions() {
        let mut comp = test_comp();
        for (id, x) in [("p1", 25.0_f32), ("p2", 75.0_f32)] {
            apply_add_graphic(
                &mut comp,
                AddGraphicInput {
                    clip_id: id.to_owned(),
                    requested_track: None,
                    create_track_on_drop: false,
                    start_us: 0,
                    duration_us: 2_000_000,
                    label: id.to_owned(),
                    color_hex: "#22b8cf".to_owned(),
                    x_percent: x,
                    y_percent: 50.0,
                    box_style: TextClipBoxStyle {
                        width_percent: Some(20.0),
                        height_percent: Some(20.0),
                        vector_rig: Some(VectorRigSpec {
                            version: 1,
                            elements: vec![VectorRigElement::Path {
                                d: "M 10 10 L 90 90".to_owned(),
                                view_box: Some([0.0, 0.0, 100.0, 100.0]),
                                fill: None,
                                stroke: Some("#22b8cf".to_owned()),
                                stroke_width: 3.0,
                                line_cap: RigLineCap::Round,
                                trim_start: RigNumber::Constant(0.0),
                                trim_end: RigNumber::Constant(1.0),
                                alpha: RigNumber::Constant(1.0),
                    }],
                    }),
                        ..Default::default()
                    },
                    placeholder_label: None,
                },
            )
            .expect("add");
        }
        apply_combine_graphics(&mut comp, &["p1".to_owned(), "p2".to_owned()], "merge", "gfx-merge".to_owned())
            .expect("merge");
        let rig = comp.graphic_clips[0].box_style.vector_rig.as_ref().unwrap();
        assert_eq!(rig.elements.len(), 2);
        let first_x = match &rig.elements[0] {
            VectorRigElement::Path { d, .. } => d
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap(),
            _ => panic!("expected path"),
        };
        let second_x = match &rig.elements[1] {
            VectorRigElement::Path { d, .. } => d
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap(),
            _ => panic!("expected path"),
        };
        assert!(first_x < 50.0, "first_x={first_x} should be in left half");
        assert!(second_x > 50.0, "second_x={second_x} should be in right half");
    }

    fn test_comp_with_video() -> Composition {
        let mut comp = test_comp();
        comp.assets.push(CompositionAsset {
            asset_id: "asset-1".to_string(),
            kind: CompositionAssetKind::Video,
            name: "dummy.mp4".to_string(),
            path: "dummy.mp4".to_string(),
            sha256: "0".repeat(64),
            duration_us: 3_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.assets.push(CompositionAsset {
            asset_id: "asset-a".to_string(),
            kind: CompositionAssetKind::Audio,
            name: "dummy.wav".to_string(),
            path: "dummy.wav".to_string(),
            sha256: "0".repeat(64),
            duration_us: 3_000_000,
            width: 0,
            height: 0,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.tracks.push(crate::editing_studio::CompositionTrack {
            track_id: "track-a".to_string(),
            name: "A1".to_string(),
            visible: true,
            muted: false,
            locked: false,
        });
        comp.tracks.push(crate::editing_studio::CompositionTrack {
            track_id: "track-v".to_string(),
            name: "V1".to_string(),
            visible: true,
            muted: false,
            locked: false,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "vid-1".to_string(),
            track_id: "track-v".to_string(),
            asset_id: "asset-1".to_string(),
            start_us: 0,
            duration_us: 3_000_000,
            source_in_us: 0,
        });
        comp
    }

    #[test]
    fn bake_audio_reactive_generates_smoothed_clamped_keyframes_from_peak_profile() {
        let mut comp = test_comp_with_video();
        comp.audio_clips.push(crate::editing_studio::AudioClip {
            clip_id: "aud-1".to_string(),
            track_id: "track-a".to_string(),
            asset_id: "asset-a".to_string(),
            kind: crate::editing_studio::AudioClipKind::Music,
            start_us: 0,
            duration_us: 2_000_000,
            source_in_us: 0,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        let profile = crate::editing_studio::peak_profile::PeakProfile {
            bucket_us: 50_000,
            peaks: vec![0.05, 0.2, 0.9, 0.95, 0.5, 0.1, 0.85, 0.4, 0.0, 0.0],
        };
        let opts = AudioReactiveBakeOptions {
            property: "Opacity".to_string(),
            base_value: Some(0.4),
            amplitude: 1.2,
            threshold: 0.15,
            smoothing: 0.5,
            step_frames: 6,
            replace_existing: true,
        };
        let count = apply_bake_audio_reactive(&mut comp, "vid-1", "aud-1", &profile, &opts)
            .expect("bake audio reactive");
        assert!(count > 0);
        assert!(comp
            .keyframes
            .iter()
            .filter(|k| k.clip_id == "vid-1" && k.property == AnimationProperty::Opacity)
            .all(|k| (0.0..=1.0).contains(&k.value)));
    }

    #[test]
    fn bake_audio_reactive_supports_scale_xy_and_rejects_locked_track() {
        let mut comp = test_comp_with_video();
        comp.audio_clips.push(crate::editing_studio::AudioClip {
            clip_id: "aud-1".to_string(),
            track_id: "track-a".to_string(),
            asset_id: "asset-a".to_string(),
            kind: crate::editing_studio::AudioClipKind::Music,
            start_us: 0,
            duration_us: 1_000_000,
            source_in_us: 0,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        let profile = crate::editing_studio::peak_profile::PeakProfile {
            bucket_us: 50_000,
            peaks: vec![0.8; 20],
        };
        let opts = AudioReactiveBakeOptions {
            property: "ScaleXY".to_string(),
            base_value: None,
            amplitude: 0.3,
            threshold: 0.1,
            smoothing: 0.5,
            step_frames: 10,
            replace_existing: true,
        };
        let count = apply_bake_audio_reactive(&mut comp, "vid-1", "aud-1", &profile, &opts)
            .expect("scale xy");
        assert!(count >= 4);
        assert!(comp
            .keyframes
            .iter()
            .any(|k| k.clip_id == "vid-1" && k.property == AnimationProperty::ScaleX));
        assert!(comp
            .keyframes
            .iter()
            .any(|k| k.clip_id == "vid-1" && k.property == AnimationProperty::ScaleY));

        comp.tracks.last_mut().unwrap().locked = true;
        let err = apply_bake_audio_reactive(&mut comp, "vid-1", "aud-1", &profile, &opts)
            .expect_err("locked track must fail");
        assert!(err.contains("verrouillée"));
    }

    #[test]
    fn apply_camera_25d_generates_parallax_keyframes_proportional_to_depth() {
        let mut comp = test_comp_with_video();
        let mut track_bg = comp.tracks[0].clone();
        track_bg.track_id = "track-bg".to_string();
        track_bg.name = "BG".to_string();
        comp.tracks.push(track_bg);
        let mut vid_bg = comp.video_clips[0].clone();
        vid_bg.clip_id = "vid-bg".to_string();
        vid_bg.track_id = "track-bg".to_string();
        comp.video_clips.push(vid_bg);
        let mut depths = std::collections::HashMap::new();
        depths.insert("track-v".to_string(), 1.0);
        depths.insert("track-bg".to_string(), -1.0);
        let opts = Camera25dOptions {
            start_us: 0,
            duration_us: 2_000_000,
            pan_x: 100.0,
            pan_y: 0.0,
            zoom: 1.2,
            tilt_deg: 4.0,
            easing: "ease_out_expo".to_string(),
            track_depths: depths,
            clip_ids: None,
        };
        let affected = apply_camera_25d(&mut comp, &opts).expect("camera 2.5d");
        assert_eq!(affected, 2);
        let fg_end_px = comp
            .keyframes
            .iter()
            .find(|k| k.clip_id == "vid-1" && k.property == AnimationProperty::PositionX && k.frame == 60)
            .map(|k| k.value)
            .unwrap();
        let bg_end_px = comp
            .keyframes
            .iter()
            .find(|k| k.clip_id == "vid-bg" && k.property == AnimationProperty::PositionX && k.frame == 60)
            .map(|k| k.value)
            .unwrap();
        assert!(fg_end_px > bg_end_px, "fg={fg_end_px} should move more than bg={bg_end_px}");
    }

    #[test]
    fn export_and_apply_motion_scene_json_roundtrips_vectors_masks_groups_and_keyframes() {
        let mut comp = test_comp_with_video();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "gfx-rt".to_string(),
                requested_track: Some("track-v".to_string()),
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 2_000_000,
                label: "Card".to_string(),
                placeholder_label: None,
                color_hex: "#22b8cf".to_string(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: Default::default(),
            },
        )
        .unwrap();
        apply_set_clip_mask(
            &mut comp,
            "vid-1",
            &json!({
                "shape": "rounded_rect",
                "x_percent": 50.0,
                "y_percent": 50.0,
                "width_percent": 70.0,
                "height_percent": 70.0,
                "corner_radius_px": 12.0,
                "feather_px": 0.0,
                "invert": false
            }),
        )
        .unwrap();
        apply_upsert_transform_group(
            &mut comp,
            Some("grp-rt"),
            Some("Rig"),
            &["vid-1".to_string(), "gfx-rt".to_string()],
        )
        .unwrap();
        apply_batch_update_keyframes(
            &mut comp,
            "grp-rt",
            &[],
            &[json!({"property": "PositionX", "frame": 15, "value": 42.0, "interpolation": "Linear"})],
        )
        .unwrap();

        let exported = build_motion_scene_json(&comp);
        assert_eq!(exported["schema_version"], "motion-scene-patch.v1");

        let mut target = test_comp_with_video();
        let summary = apply_motion_scene_json(&mut target, &exported).expect("roundtrip apply");
        assert_eq!(summary["graphicsApplied"], 1);
        assert_eq!(summary["masksApplied"], 1);
        assert_eq!(summary["groupsApplied"], 1);
        assert_eq!(summary["keyframesBatchesApplied"], 1);
        assert!(target.graphic_clips.iter().any(|g| g.clip_id == "gfx-rt"));
        assert!(target.clip_masks.contains_key("vid-1"));
        assert!(target.transform_groups.iter().any(|g| g.group_id == "grp-rt"));
    }

    #[test]
    fn apply_motion_scene_json_rejects_invalid_schema_or_locked_track() {
        let mut comp = test_comp_with_video();
        let bad_schema = json!({ "schema_version": "invalid.v0" });
        assert!(apply_motion_scene_json(&mut comp, &bad_schema).is_err());

        comp.tracks.last_mut().unwrap().locked = true;
        let locked_patch = json!({
            "schema_version": "motion-scene-patch.v1",
            "masks": {
                "vid-1": {
                    "shape": "rectangle",
                    "x_percent": 50.0,
                    "y_percent": 50.0,
                    "width_percent": 50.0,
                    "height_percent": 50.0,
                    "corner_radius_px": 0.0,
                    "feather_px": 0.0,
                    "invert": false
                }
            }
        });
        let err = apply_motion_scene_json(&mut comp, &locked_patch).expect_err("locked must fail");
        assert!(err.contains("verrouillée"));
    }

    #[test]
    fn apply_motion_scene_json_updates_existing_graphic_in_snake_case_and_creates_without_clip_id() {
        let mut comp = test_comp_with_video();
        apply_add_graphic(
            &mut comp,
            AddGraphicInput {
                clip_id: "gfx-edit".to_string(),
                requested_track: Some("track-v".to_string()),
                create_track_on_drop: false,
                start_us: 0,
                duration_us: 2_000_000,
                label: "Initial".to_string(),
                placeholder_label: None,
                color_hex: "#22b8cf".to_string(),
                x_percent: 50.0,
                y_percent: 50.0,
                box_style: Default::default(),
            },
        )
        .unwrap();

        let patch = json!({
            "schema_version": "motion-scene-patch.v1",
            "graphics": [
                {
                    "clip_id": "gfx-edit",
                    "color_hex": "#ff5500",
                    "x_percent": 25.0,
                    "box_style": { "width_percent": 40.0 }
                },
                {
                    "track_id": "track-v",
                    "start_us": 0,
                    "duration_us": 1_500_000,
                    "label": "AutoCreated",
                    "color_hex": "#ffffff",
                    "x_percent": 75.0,
                    "y_percent": 30.0,
                    "box_style": {}
                }
            ]
        });

        let summary = apply_motion_scene_json(&mut comp, &patch).expect("patch apply");
        assert_eq!(summary["graphicsApplied"], 2);

        let edited = comp
            .graphic_clips
            .iter()
            .find(|g| g.clip_id == "gfx-edit")
            .unwrap();
        assert_eq!(edited.color_hex, "#ff5500");
        assert!((edited.x_percent - 25.0).abs() < 0.01);
        assert_eq!(edited.box_style.width_percent, Some(40.0));

        let created = comp
            .graphic_clips
            .iter()
            .find(|g| g.label == "AutoCreated")
            .unwrap();
        assert!(created.clip_id.starts_with("gfx-"));
    }
}
