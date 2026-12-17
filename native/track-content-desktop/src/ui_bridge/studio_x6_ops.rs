use serde_json::{Value, json};
use std::path::Path;

use crate::editing_studio::StudioStore;
use crate::editing_studio::auto_reframe::{
    reframe_composition_to_9x16, sample_clip_subject_for_reframe,
};
use crate::editing_studio::proxies::resolve_canonical_project_dir;
use crate::editing_studio::subject_fx::{SubjectFxKind, apply_subject_fx_in_comp};
use crate::editing_studio::subject_mask::{extract_subject_mask, probe_subject_mask_runtime};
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

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.subject_mask.probe" => {
            let probe = probe_subject_mask_runtime();
            serde_json::to_value(probe).map_err(|e| e.to_string())
        }
        "studio.subject_mask.extract" => (|| {
            let source_path = opt_str(params, "sourcePath", "source_path")
                .ok_or_else(|| "Paramètre 'sourcePath' requis.".to_string())?;
            let time_us = params.get("timeUs").and_then(Value::as_i64).unwrap_or(0);
            let project_dir = opt_str(params, "projectId", "project_id")
                .or_else(|| Some(pid.to_string()))
                .and_then(|p| resolve_canonical_project_dir(&p).ok());
            let res = extract_subject_mask(
                Path::new(&source_path),
                time_us,
                project_dir.as_deref(),
            )?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        })(),
        "studio.subject_fx.apply" => (|| {
            let (mut store, mut comp) = load_target_comp(pid, params)?;
            let kind_raw = opt_str(params, "kind", "kind")
                .ok_or_else(|| "Paramètre 'kind' requis.".to_string())?;
            let kind = SubjectFxKind::from_slug(&kind_raw)?;
            let clip_id = opt_str(params, "clipId", "clip_id");
            let text_clip_id = opt_str(params, "textClipId", "text_clip_id");
            let project_dir = resolve_canonical_project_dir(&comp.project_id).ok();
            let report = apply_subject_fx_in_comp(
                &mut comp,
                kind,
                clip_id.as_deref(),
                text_clip_id.as_deref(),
                project_dir.as_deref(),
            )?;
            comp.revision = comp.revision.saturating_add(1);
            let saved = store.save_composition(&comp)?;
            events.push(PushEvent::new(
                "studio.composition.updated",
                json!({
                    "projectId": saved.project_id,
                    "composition": saved,
                }),
            ));
            Ok(json!({
                "report": report,
                "composition": saved,
            }))
        })(),
        "studio.auto_reframe.run" => (|| {
            let (mut store, comp) = load_target_comp(pid, params)?;
            let create_copy = params
                .get("createCopy")
                .or_else(|| params.get("create_copy"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let project_dir = resolve_canonical_project_dir(&comp.project_id).ok();
            let report = reframe_composition_to_9x16(&comp, create_copy, &|cid, t| {
                sample_clip_subject_for_reframe(&comp, cid, t, project_dir.as_deref())
            })?;
            let saved = store.save_composition(&report.composition)?;
            events.push(PushEvent::new(
                "studio.composition.updated",
                json!({
                    "projectId": saved.project_id,
                    "composition": saved,
                }),
            ));
            Ok(json!({
                "ok": report.ok,
                "sourceCompositionId": report.source_composition_id,
                "targetCompositionId": report.target_composition_id,
                "createdCopy": report.created_copy,
                "aspectRatio": report.aspect_ratio,
                "reframedClipCount": report.reframed_clip_count,
                "keyframeCount": report.keyframe_count,
                "adjustedTextCount": report.adjusted_text_count,
                "composition": saved,
            }))
        })(),
        _ => return None,
    };
    Some(res.map_err(|err| ("studio_x6_error", err)))
}
