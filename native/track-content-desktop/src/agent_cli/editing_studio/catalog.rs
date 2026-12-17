//! CLI pour StudioCatalog et Subprojects (Lot X3 — T09 + T12).

use crate::agent_cli::print_json;
use crate::editing_studio::catalog::{
    StudioCatalogQuery, apply_catalog_item, search_studio_catalog, set_catalog_favorite,
};
use crate::editing_studio::subprojects::{
    create_subproject, delete_subproject, insert_subproject, list_subprojects,
};
use serde_json::json;

fn take_flag(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn resolve_project_id(args: &[String]) -> Result<String, String> {
    if let Some(pid) = take_flag(args, "--project")
        && !pid.trim().is_empty()
    {
        return Ok(pid);
    }
    let db = crate::storage::Database::open()?;
    if let Ok(Some(active_val)) = db.setting_value("active_project_id")
        && let Some(active) = active_val.as_str()
        && !active.trim().is_empty()
    {
        return Ok(active.trim().to_string());
    }
    Err("Aucun projet actif trouvé (préciser --project <id>).".to_string())
}

pub fn handle_catalog_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("Usage: editing-studio catalog <search|favorite|apply> ...".to_string());
    };
    let rest = &args[1..];
    match sub {
        "search" => {
            let query = StudioCatalogQuery {
                project_id: take_flag(rest, "--project"),
                domain: take_flag(rest, "--domain"),
                query: take_flag(rest, "--query"),
                category: take_flag(rest, "--category"),
                aspect_ratio: take_flag(rest, "--aspect-ratio"),
                min_slots: take_flag(rest, "--min-slots").and_then(|s| s.parse().ok()),
                max_slots: take_flag(rest, "--max-slots").and_then(|s| s.parse().ok()),
                max_duration_sec: take_flag(rest, "--max-duration-sec").and_then(|s| s.parse().ok()),
                for_niche: has_flag(rest, "--for-niche"),
                favorites_only: has_flag(rest, "--favorites-only"),
            };
            let res = search_studio_catalog(&query)?;
            print_json(&res)?;
            Ok(())
        }
        "favorite" => {
            let item_id = take_flag(rest, "--id")
                .ok_or_else(|| "Paramètre --id requis".to_string())?;
            let fav = take_flag(rest, "--favorite")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(true);
            let domain = take_flag(rest, "--domain").unwrap_or_else(|| "general".to_string());
            let saved = set_catalog_favorite(&item_id, &domain, fav)?;
            print_json(&json!({ "ok": true, "itemId": item_id, "favorite": saved }))?;
            Ok(())
        }
        "apply" => {
            let item_id = take_flag(rest, "--id")
                .ok_or_else(|| "Paramètre --id requis".to_string())?;
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let playhead_us = take_flag(rest, "--playhead-us").and_then(|s| s.parse::<i64>().ok());
            let clip_id = take_flag(rest, "--clip-id");
            let res = apply_catalog_item(
                &project_id,
                composition_id.as_deref(),
                &item_id,
                playhead_us,
                clip_id.as_deref(),
            )?;
            print_json(&res)?;
            Ok(())
        }
        other => Err(format!("Sous-commande catalog inconnue: {other}")),
    }
}

pub fn handle_subprojects_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("Usage: editing-studio subprojects <create|list|insert|delete> ...".to_string());
    };
    let rest = &args[1..];
    match sub {
        "create" => {
            let name = take_flag(rest, "--name")
                .ok_or_else(|| "Paramètre --name requis".to_string())?;
            let clip_ids_raw = take_flag(rest, "--clip-ids")
                .ok_or_else(|| "Paramètre --clip-ids requis".to_string())?;
            let clip_ids: Vec<String> = clip_ids_raw
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let summary = create_subproject(&project_id, composition_id.as_deref(), &name, &clip_ids)?;
            print_json(&json!({ "ok": true, "subproject": summary }))?;
            Ok(())
        }
        "list" => {
            let project_id = take_flag(rest, "--project");
            let items = list_subprojects(project_id.as_deref())?;
            print_json(&json!({ "ok": true, "subprojects": items }))?;
            Ok(())
        }
        "insert" => {
            let subproject_id = take_flag(rest, "--id")
                .ok_or_else(|| "Paramètre --id requis".to_string())?;
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let playhead_us = take_flag(rest, "--playhead-us")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let res = insert_subproject(
                &project_id,
                composition_id.as_deref(),
                &subproject_id,
                playhead_us,
            )?;
            print_json(&res)?;
            Ok(())
        }
        "delete" => {
            let subproject_id = take_flag(rest, "--id")
                .ok_or_else(|| "Paramètre --id requis".to_string())?;
            let deleted = delete_subproject(&subproject_id)?;
            print_json(&json!({ "ok": deleted, "subprojectId": subproject_id }))?;
            Ok(())
        }
        other => Err(format!("Sous-commande subprojects inconnue: {other}")),
    }
}
