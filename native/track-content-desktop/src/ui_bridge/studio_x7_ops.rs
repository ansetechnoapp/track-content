use serde_json::{Value, json};

use crate::editing_studio::StudioStore;
use crate::editing_studio::intelli_search::run_intellisearch;
use crate::editing_studio::packaging_audit::{PackagingDraft, audit_packaging_request};
use crate::editing_studio::timeline_diff::{
    inspect_agent_checkpoint_diff, resolve_agent_checkpoint_diff,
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
        "studio.timeline_diff.inspect" => (|| {
            let (_store, comp) = load_target_comp(pid, params)?;
            let cp_id = opt_str(params, "checkpointId", "checkpoint_id");
            let report = inspect_agent_checkpoint_diff(None, &comp, cp_id.as_deref())?;
            serde_json::to_value(report).map_err(|e| e.to_string())
        })(),
        "studio.timeline_diff.resolve" => (|| {
            let (mut store, mut comp) = load_target_comp(pid, params)?;
            let cp_id = opt_str(params, "checkpointId", "checkpoint_id")
                .ok_or_else(|| "Paramètre 'checkpointId' requis.".to_string())?;
            let action = opt_str(params, "action", "action")
                .ok_or_else(|| "Paramètre 'action' requis.".to_string())?;
            let clip_id = opt_str(params, "clipId", "clip_id");
            let ok =
                resolve_agent_checkpoint_diff(None, &mut comp, &cp_id, &action, clip_id.as_deref())?;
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
                "ok": ok,
                "composition": saved,
            }))
        })(),
        "studio.intellisearch.query" => (|| {
            let query = opt_str(params, "query", "query").unwrap_or_default();
            let limit = params
                .get("limit")
                .and_then(Value::as_u64)
                .unwrap_or(10) as usize;
            let res = run_intellisearch(&query, limit)?;
            serde_json::to_value(res).map_err(|e| e.to_string())
        })(),
        "studio.retention.audit" => (|| {
            let (_store, comp) = load_target_comp(pid, params)?;
            let mut cfg = crate::editing_studio::retention_audit::load_channel_retention_config_from_db(&comp.project_id);
            if let Some(v) = params
                .get("maxStaticSpanSec")
                .or_else(|| params.get("max_static_span_sec"))
                .and_then(|v| v.as_f64())
            {
                cfg.max_static_span_sec = v;
            }
            if let Some(v) = params
                .get("hookWindowSec")
                .or_else(|| params.get("hook_window_sec"))
                .and_then(|v| v.as_f64())
            {
                cfg.hook_window_sec = v;
            }
            let report = crate::editing_studio::retention_audit::audit_composition_retention_with_config(&comp, &cfg);
            serde_json::to_value(report).map_err(|e| e.to_string())
        })(),
        "studio.packaging.audit" => (|| {
            let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
            let draft = PackagingDraft {
                title: opt_str(params, "title", "title").unwrap_or_default(),
                thumbnail_headline: opt_str(params, "thumbnailHeadline", "thumbnail_headline")
                    .unwrap_or_default(),
                badge: opt_str(params, "badge", "badge").unwrap_or_default(),
                max_words: params
                    .get("maxWords")
                    .or_else(|| params.get("max_words"))
                    .and_then(Value::as_u64)
                    .map(|n| n as usize),
            };
            let channel_hint = opt_str(params, "channelId", "channel_id");
            let report = audit_packaging_request(Some(project_id.as_str()), channel_hint.as_deref(), &draft)?;
            serde_json::to_value(report).map_err(|e| e.to_string())
        })(),
        _ => return None,
    };
    Some(res.map_err(|err| ("studio_x7_error", err)))
}
