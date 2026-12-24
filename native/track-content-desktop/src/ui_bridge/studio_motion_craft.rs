//! Pont RPC UI v2 pour LiveScene / Motion Craft 30 fps (Lots MC1 → LS1).

use serde_json::{Value, json};

use crate::editing_studio::fast_preview::{FastPreviewRequest, run_fast_preview};
use crate::editing_studio::motion_craft::{
    MotionCraftPreviewHtmlRequest, MotionCraftRenderRequest, MotionCraftSaveRecipeRequest,
    MotionCraftUpdateClipRequest, build_motion_craft_preview_html,
    ensure_dirty_live_scenes_baked_for_composition, get_motion_craft_clip_recipe,
    list_composition_live_scenes, motion_craft_catalog_json, render_motion_craft_clip,
    save_motion_craft_clip_recipe_only, update_motion_craft_clip_on_timeline,
};
use crate::editing_studio::motion_craft_unpack::{
    MotionCraftUnpackRequest, unpack_motion_craft_clip_on_timeline,
};
use crate::editing_studio::StudioStore;
use crate::ui_bridge::protocol::PushEvent;

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.motion.craft.catalog" => Ok(motion_craft_catalog_json()),
        "studio.motion.craft.list_live_scenes" => handle_list_live_scenes(pid, params),
        "studio.motion.craft.render" => handle_render(pid, params, events),
        "studio.motion.craft.get_recipe" => handle_get_recipe(pid, params),
        "studio.motion.craft.preview_html" => handle_preview_html(pid, params),
        "studio.motion.craft.save_recipe" => handle_save_recipe(pid, params),
        "studio.motion.craft.update_clip" => handle_update_clip(pid, params, events),
        "studio.motion.craft.bake_dirty" => handle_bake_dirty(pid, params, events),
        "studio.motion.craft.unpack_layers" => handle_unpack_layers(pid, params, events),
        "studio.motion.craft.fast_preview" => handle_fast_preview(pid, params),
        _ => return None,
    };
    Some(res.map_err(|err| ("studio_motion_craft_error", err)))
}

fn inject_project_id(pid: &str, params: &Value) -> Value {
    let mut payload = params.get("request").cloned().unwrap_or_else(|| params.clone());
    if let Some(obj) = payload.as_object_mut()
        && !pid.trim().is_empty()
        && !obj.contains_key("projectId")
    {
        obj.insert("projectId".to_owned(), json!(pid.trim()));
    }
    payload
}

fn handle_list_live_scenes(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = params
        .get("projectId")
        .or_else(|| params.get("project_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(pid.trim());
    if project_id.is_empty() {
        return Err("projectId requis pour lister les LiveScenes.".to_owned());
    }
    let composition_id = params
        .get("compositionId")
        .or_else(|| params.get("composition_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    list_composition_live_scenes(project_id, composition_id)
}

fn handle_bake_dirty(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = params
        .get("projectId")
        .or_else(|| params.get("project_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(pid.trim());
    if project_id.is_empty() {
        return Err("projectId requis pour synchroniser les LiveScenes.".to_owned());
    }
    let composition_id = params
        .get("compositionId")
        .or_else(|| params.get("composition_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let mut comp = if let Some(cid) = composition_id {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable : {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    let baked = ensure_dirty_live_scenes_baked_for_composition(
        &mut store,
        project_id,
        &mut comp,
        None,
    )?;
    if !baked.is_empty() {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": comp }),
        ));
    }
    Ok(json!({
        "ok": true,
        "bakedClipIds": baked,
        "bakedCount": baked.len(),
        "compositionId": comp.composition_id,
        "revision": comp.revision,
    }))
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
    let mut payload = inject_project_id(pid, params);
    if let Some(obj) = payload.as_object_mut() {
        obj.remove("dryRun");
        obj.remove("dry_run");
    }
    let mut req: MotionCraftRenderRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête Motion Craft invalide : {e}"))?;
    req.from_studio_ui = true;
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

fn handle_preview_html(pid: &str, params: &Value) -> Result<Value, String> {
    let payload = inject_project_id(pid, params);
    let req: MotionCraftPreviewHtmlRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête preview_html Motion Craft invalide : {e}"))?;
    build_motion_craft_preview_html(&req)
}

fn handle_save_recipe(pid: &str, params: &Value) -> Result<Value, String> {
    let payload = inject_project_id(pid, params);
    let req: MotionCraftSaveRecipeRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête save_recipe Motion Craft invalide : {e}"))?;
    save_motion_craft_clip_recipe_only(&req)
}

fn handle_update_clip(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let payload = inject_project_id(pid, params);
    let mut req: MotionCraftUpdateClipRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête mise à jour Motion Craft invalide : {e}"))?;
    req.from_studio_ui = true;
    let result = update_motion_craft_clip_on_timeline(&req)?;
    if let Some(comp) = result.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": req.project_id, "composition": comp }),
        ));
    }
    Ok(result)
}

fn handle_unpack_layers(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let payload = inject_project_id(pid, params);
    let mut req: MotionCraftUnpackRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête éclatement Motion Craft invalide : {e}"))?;
    req.from_studio_ui = true;
    let result = unpack_motion_craft_clip_on_timeline(&req)?;
    if let Some(comp) = result.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": req.project_id, "composition": comp }),
        ));
    }
    Ok(result)
}

fn handle_fast_preview(pid: &str, params: &Value) -> Result<Value, String> {
    let payload = inject_project_id(pid, params);
    let req: FastPreviewRequest = serde_json::from_value(payload)
        .map_err(|e| format!("Requête fast-preview invalide : {e}"))?;
    run_fast_preview(&req)
}
