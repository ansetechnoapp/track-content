use serde_json::{Value, json};

use crate::editing_studio::StudioStore;
use crate::editing_studio::visual_fx_ir::{
    ColorGradeSpec, ColorLutPreset, TransitionKind, apply_grade_in_comp, clear_grade_in_comp,
    compile_visual_fx_ir, create_adjustment_layer_in_comp, delete_adjustment_layer_in_comp,
    evaluate_effective_grade_at_time, remove_transition_in_comp, upsert_transition_in_comp,
};
use crate::ui_bridge::protocol::PushEvent;

fn opt_str(params: &Value, camel: &str, snake: &str) -> Option<String> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn parse_grade_from_params(params: &Value) -> Result<ColorGradeSpec, String> {
    let mut grade = if let Some(lut_raw) = opt_str(params, "lutPreset", "lut_preset") {
        let preset = ColorLutPreset::from_slug(&lut_raw)?;
        ColorGradeSpec::from_lut_preset(preset)
    } else {
        ColorGradeSpec::default()
    };

    if let Some(v) = params.get("exposure").and_then(Value::as_f64) {
        grade.exposure = v as f32;
    }
    if let Some(v) = params.get("contrast").and_then(Value::as_f64) {
        grade.contrast = v as f32;
    }
    if let Some(v) = params.get("saturation").and_then(Value::as_f64) {
        grade.saturation = v as f32;
    }
    if let Some(v) = params.get("temperature").and_then(Value::as_f64) {
        grade.temperature = v as f32;
    }
    if let Some(v) = params.get("highlights").and_then(Value::as_f64) {
        grade.highlights = v as f32;
    }
    if let Some(v) = params.get("shadows").and_then(Value::as_f64) {
        grade.shadows = v as f32;
    }
    if let Some(v) = params.get("vignette").and_then(Value::as_f64) {
        grade.vignette = v as f32;
    }
    if let Some(v) = params.get("fade").and_then(Value::as_f64) {
        grade.fade = v as f32;
    }
    if let Some(v) = params.get("intensity").and_then(Value::as_f64) {
        grade.intensity = v as f32;
    }

    Ok(grade.sanitized())
}

fn load_target_comp(
    pid: &str,
    params: &Value,
) -> Result<(StudioStore, crate::editing_studio::Composition), String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let comp_id = opt_str(params, "compositionId", "composition_id");
    let store = StudioStore::open()?;
    let comps = store.list_compositions(&project_id)?;
    let comp = if let Some(cid) = comp_id.as_deref() {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    Ok((store, comp))
}

fn save_and_notify(
    mut store: StudioStore,
    mut comp: crate::editing_studio::Composition,
    events: &mut Vec<PushEvent>,
) -> Result<crate::editing_studio::Composition, String> {
    comp.revision = comp.revision.saturating_add(1);
    let saved = store.save_composition(&comp)?;
    events.push(PushEvent::new(
        "studio.composition.updated",
        json!({
            "projectId": saved.project_id,
            "composition": saved,
        }),
    ));
    Ok(saved)
}

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.visual_fx_ir.compile" => (|| {
            let (_store, comp) = load_target_comp(pid, params)?;
            let ir = compile_visual_fx_ir(&comp);
            serde_json::to_value(ir).map_err(|e| e.to_string())
        })(),
        "studio.transitions.list" => (|| {
            let (_store, comp) = load_target_comp(pid, params)?;
            let available: Vec<Value> = TransitionKind::all()
                .iter()
                .map(|k| {
                    json!({
                        "kind": k.slug(),
                        "label": k.label_fr(),
                        "category": k.category(),
                        "defaultDurationMs": k.default_duration_us() / 1000,
                    })
                })
                .collect();
            Ok(json!({
                "transitions": comp.clip_transitions,
                "available": available,
            }))
        })(),
        "studio.transitions.set" => (|| {
            let (store, mut comp) = load_target_comp(pid, params)?;
            let kind_raw = opt_str(params, "kind", "kind")
                .ok_or_else(|| "Paramètre 'kind' requis.".to_string())?;
            let kind = TransitionKind::from_slug(&kind_raw)?;
            let duration_us = params
                .get("durationMs")
                .and_then(Value::as_i64)
                .map(|ms| ms.saturating_mul(1000))
                .unwrap_or_else(|| kind.default_duration_us());
            let playhead_us = params.get("playheadUs").and_then(Value::as_i64).unwrap_or(0);
            let from_clip = opt_str(params, "fromClipId", "from_clip_id");
            let to_clip = opt_str(params, "toClipId", "to_clip_id");
            let transition = upsert_transition_in_comp(
                &mut comp,
                from_clip.as_deref(),
                to_clip.as_deref(),
                kind,
                duration_us,
                playhead_us,
            )?;
            let saved = save_and_notify(store, comp, events)?;
            Ok(json!({
                "transition": transition,
                "revision": saved.revision,
                "composition": saved,
            }))
        })(),
        "studio.transitions.remove" => (|| {
            let (store, mut comp) = load_target_comp(pid, params)?;
            let transition_id = opt_str(params, "transitionId", "transition_id")
                .ok_or_else(|| "Paramètre 'transitionId' requis.".to_string())?;
            let removed = remove_transition_in_comp(&mut comp, &transition_id)?;
            let saved = save_and_notify(store, comp, events)?;
            Ok(json!({
                "removed": removed,
                "revision": saved.revision,
                "composition": saved,
            }))
        })(),
        "studio.grade.apply" => (|| {
            let (store, mut comp) = load_target_comp(pid, params)?;
            let clip_id = opt_str(params, "clipId", "clip_id");
            let grade = parse_grade_from_params(params)?;
            let target_clip_id = apply_grade_in_comp(&mut comp, clip_id.as_deref(), grade)?;
            let eval_us = params
                .get("playheadUs")
                .and_then(Value::as_i64)
                .or_else(|| {
                    comp.video_clips
                        .iter()
                        .find(|c| c.clip_id == target_clip_id)
                        .map(|c| c.start_us)
                        .or_else(|| {
                            comp.image_clips
                                .iter()
                                .find(|c| c.clip_id == target_clip_id)
                                .map(|c| c.start_us)
                        })
                })
                .unwrap_or(0);
            let effective = evaluate_effective_grade_at_time(&comp, &target_clip_id, eval_us);
            let saved = save_and_notify(store, comp, events)?;
            Ok(json!({
                "clipId": target_clip_id,
                "grade": grade,
                "effectiveGrade": effective,
                "revision": saved.revision,
                "composition": saved,
            }))
        })(),
        "studio.grade.clear" => (|| {
            let (store, mut comp) = load_target_comp(pid, params)?;
            let clip_id = opt_str(params, "clipId", "clip_id")
                .ok_or_else(|| "Paramètre 'clipId' requis.".to_string())?;
            let cleared = clear_grade_in_comp(&mut comp, &clip_id);
            let saved = save_and_notify(store, comp, events)?;
            Ok(json!({
                "cleared": cleared,
                "revision": saved.revision,
                "composition": saved,
            }))
        })(),
        "studio.adjustment_layer.list" => (|| {
            let (_store, comp) = load_target_comp(pid, params)?;
            Ok(json!({
                "adjustmentLayers": comp.adjustment_layers,
            }))
        })(),
        "studio.adjustment_layer.create" => (|| {
            let (store, mut comp) = load_target_comp(pid, params)?;
            let name = opt_str(params, "name", "name")
                .unwrap_or_else(|| "Calque d'ajustement".to_string());
            let start_us = params.get("startUs").and_then(Value::as_i64).unwrap_or(0);
            let duration_us = params
                .get("durationUs")
                .and_then(Value::as_i64)
                .unwrap_or(5_000_000);
            let grade = parse_grade_from_params(params)?;
            let layer =
                create_adjustment_layer_in_comp(&mut comp, &name, start_us, duration_us, grade)?;
            let saved = save_and_notify(store, comp, events)?;
            Ok(json!({
                "layer": layer,
                "revision": saved.revision,
                "composition": saved,
            }))
        })(),
        "studio.adjustment_layer.delete" => (|| {
            let (store, mut comp) = load_target_comp(pid, params)?;
            let layer_id = opt_str(params, "layerId", "layer_id")
                .ok_or_else(|| "Paramètre 'layerId' requis.".to_string())?;
            let deleted = delete_adjustment_layer_in_comp(&mut comp, &layer_id);
            let saved = save_and_notify(store, comp, events)?;
            Ok(json!({
                "deleted": deleted,
                "revision": saved.revision,
                "composition": saved,
            }))
        })(),
        _ => return None,
    };
    Some(res.map_err(|err| ("studio_x5_error", err)))
}
