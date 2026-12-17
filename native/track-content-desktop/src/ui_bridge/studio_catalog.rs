//! Handlers RPC pour StudioCatalog et Subprojects (Lot X3 — T09 + T12).

use serde_json::{Value, json};

use crate::editing_studio::catalog::{
    StudioCatalogQuery, apply_catalog_item, search_studio_catalog, set_catalog_favorite,
};
use crate::editing_studio::subprojects::{
    create_subproject, delete_subproject, insert_subproject, list_subprojects,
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

fn opt_i64(params: &Value, camel: &str, snake: &str) -> Option<i64> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_i64)
}

fn opt_usize(params: &Value, camel: &str, snake: &str) -> Option<usize> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_u64)
        .map(|v| v as usize)
}

fn opt_bool(params: &Value, camel: &str, snake: &str) -> bool {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.catalog.search" => handle_catalog_search(pid, params),
        "studio.catalog.favorite" => handle_catalog_favorite(params),
        "studio.catalog.apply" => handle_catalog_apply(pid, params, events),
        "studio.subprojects.create" => handle_subprojects_create(pid, params),
        "studio.subprojects.list" => handle_subprojects_list(pid, params),
        "studio.subprojects.insert" => handle_subprojects_insert(pid, params, events),
        "studio.subprojects.delete" => handle_subprojects_delete(params),
        _ => return None,
    };
    Some(res.map_err(|err| ("studio_catalog_error", err)))
}

fn handle_catalog_search(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").or_else(|| {
        if pid.trim().is_empty() {
            None
        } else {
            Some(pid.to_string())
        }
    });
    let query = StudioCatalogQuery {
        project_id,
        domain: opt_str(params, "domain", "domain"),
        query: opt_str(params, "query", "query"),
        category: opt_str(params, "category", "category"),
        aspect_ratio: opt_str(params, "aspectRatio", "aspect_ratio"),
        min_slots: opt_usize(params, "minSlots", "min_slots"),
        max_slots: opt_usize(params, "maxSlots", "max_slots"),
        max_duration_sec: params
            .get("maxDurationSec")
            .or_else(|| params.get("max_duration_sec"))
            .and_then(Value::as_f64),
        for_niche: opt_bool(params, "forNiche", "for_niche"),
        favorites_only: opt_bool(params, "favoritesOnly", "favorites_only"),
    };
    let result = search_studio_catalog(&query)?;
    serde_json::to_value(result).map_err(|e| format!("serialize catalog search: {e}"))
}

fn handle_catalog_favorite(params: &Value) -> Result<Value, String> {
    let item_id = opt_str(params, "itemId", "item_id")
        .ok_or_else(|| "Paramètre itemId requis".to_string())?;
    let domain = opt_str(params, "domain", "domain").unwrap_or_else(|| "general".to_string());
    let favorite = params
        .get("favorite")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let saved = set_catalog_favorite(&item_id, &domain, favorite)?;
    Ok(json!({
        "ok": true,
        "itemId": item_id,
        "favorite": saved,
    }))
}

fn handle_catalog_apply(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id")
        .unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let item_id = opt_str(params, "itemId", "item_id")
        .ok_or_else(|| "Paramètre itemId requis".to_string())?;
    let playhead_us = opt_i64(params, "playheadUs", "playhead_us");
    let clip_id = opt_str(params, "clipId", "clip_id");

    let value = apply_catalog_item(
        &project_id,
        composition_id.as_deref(),
        &item_id,
        playhead_us,
        clip_id.as_deref(),
    )?;
    if let Some(comp) = value.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({
                "projectId": project_id,
                "composition": comp,
            }),
        ));
    }
    Ok(value)
}

fn handle_subprojects_create(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id")
        .unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let name = opt_str(params, "name", "name")
        .ok_or_else(|| "Paramètre name requis".to_string())?;
    let clip_ids: Vec<String> = params
        .get("clipIds")
        .or_else(|| params.get("clip_ids"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let summary = create_subproject(&project_id, composition_id.as_deref(), &name, &clip_ids)?;
    Ok(json!({
        "ok": true,
        "subproject": summary,
    }))
}

fn handle_subprojects_list(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").or_else(|| {
        if pid.trim().is_empty() {
            None
        } else {
            Some(pid.to_string())
        }
    });
    let items = list_subprojects(project_id.as_deref())?;
    Ok(json!({
        "ok": true,
        "subprojects": items,
    }))
}

fn handle_subprojects_insert(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id")
        .unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let subproject_id = opt_str(params, "subprojectId", "subproject_id")
        .ok_or_else(|| "Paramètre subprojectId requis".to_string())?;
    let playhead_us = opt_i64(params, "playheadUs", "playhead_us").unwrap_or(0);

    let value = insert_subproject(
        &project_id,
        composition_id.as_deref(),
        &subproject_id,
        playhead_us,
    )?;
    if let Some(comp) = value.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({
                "projectId": project_id,
                "composition": comp,
            }),
        ));
    }
    Ok(value)
}

fn handle_subprojects_delete(params: &Value) -> Result<Value, String> {
    let subproject_id = opt_str(params, "subprojectId", "subproject_id")
        .ok_or_else(|| "Paramètre subprojectId requis".to_string())?;
    let deleted = delete_subproject(&subproject_id)?;
    Ok(json!({
        "ok": deleted,
        "subprojectId": subproject_id,
    }))
}
