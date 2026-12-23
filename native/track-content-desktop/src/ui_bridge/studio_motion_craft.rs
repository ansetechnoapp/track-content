//! Pont RPC UI v2 pour Motion Craft 30 fps, Recettes Ré-éditables & Fast Preview
//! (`studio.motion.craft.*`, Lots MC1 + MC2 + MC3).

use serde_json::{Value, json};

use crate::editing_studio::fast_preview::{FastPreviewRequest, run_fast_preview};
use crate::editing_studio::motion_craft::{
    MotionCraftRenderRequest, MotionCraftUpdateClipRequest, get_motion_craft_clip_recipe,
    motion_craft_catalog_json, render_motion_craft_clip, update_motion_craft_clip_on_timeline,
};
use crate::ui_bridge::protocol::PushEvent;

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.motion.craft.catalog" => Ok(motion_craft_catalog_json()),
        "studio.motion.craft.render" => handle_render(pid, params, events),
        "studio.motion.craft.get_recipe" => handle_get_recipe(pid, params),
        "studio.motion.craft.update_clip" => handle_update_clip(pid, params, events),
        "studio.motion.craft.fast_preview" => handle_fast_preview(pid, params),
        _ => return None,
    };
    Some(res.map_err(|err| ("studio_motion_craft_error", err)))
}

fn handle_render(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let dry_run = params
        .get("dryRun")
        .or_else(|| params.get("dry_run"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut payload = params.get("request").cloned().unwrap_or_else(|| params.clone());
    if let Some(obj) = payload.as_object_mut() {
        obj.remove("dryRun");
        obj.remove("dry_run");
        if !pid.trim().is_empty() && !obj.contains_key("projectId") {
            obj.insert("projectId".to_owned(), json!(pid.trim()));
        }
    }
    let req: MotionCraftRenderRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête Motion Craft invalide : {e}"))?;
    let result = render_motion_craft_clip(&req, dry_run)?;
    if let Some(comp) = result.get("composition") {
        let project_id = req.project_id.as_deref().unwrap_or(pid);
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": comp }),
        ));
    }
    Ok(result)
}

fn handle_get_recipe(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = params
        .get("projectId")
        .or_else(|| params.get("project_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(pid.trim());
    if project_id.is_empty() {
        return Err("projectId requis pour lire la recette Motion Craft.".to_owned());
    }
    let composition_id = params
        .get("compositionId")
        .or_else(|| params.get("composition_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let clip_id = params
        .get("clipId")
        .or_else(|| params.get("clip_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "clipId requis pour lire la recette Motion Craft.".to_owned())?;
    get_motion_craft_clip_recipe(project_id, composition_id, clip_id)
}

fn handle_update_clip(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let mut payload = params.get("request").cloned().unwrap_or_else(|| params.clone());
    if let Some(obj) = payload.as_object_mut()
        && !pid.trim().is_empty()
        && !obj.contains_key("projectId")
    {
        obj.insert("projectId".to_owned(), json!(pid.trim()));
    }
    let req: MotionCraftUpdateClipRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête mise à jour Motion Craft invalide : {e}"))?;
    let result = update_motion_craft_clip_on_timeline(&req)?;
    if let Some(comp) = result.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": req.project_id, "composition": comp }),
        ));
    }
    Ok(result)
}

fn handle_fast_preview(pid: &str, params: &Value) -> Result<Value, String> {
    let mut payload = params.get("request").cloned().unwrap_or_else(|| params.clone());
    if let Some(obj) = payload.as_object_mut()
        && !pid.trim().is_empty()
        && !obj.contains_key("projectId")
    {
        obj.insert("projectId".to_owned(), json!(pid.trim()));
    }
    let req: FastPreviewRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête fast-preview invalide : {e}"))?;
    run_fast_preview(&req)
}
