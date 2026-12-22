//! Pont RPC UI v2 pour Motion Craft 30 fps & Fast Preview (`studio.motion.craft.*`, Lots MC1 + MC2).

use serde_json::{Value, json};

use crate::editing_studio::fast_preview::{FastPreviewRequest, run_fast_preview};
use crate::editing_studio::motion_craft::{
    MotionCraftRenderRequest, motion_craft_catalog_json, render_motion_craft_clip,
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
