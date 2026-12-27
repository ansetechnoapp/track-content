use serde_json::json;

use crate::agent_cli::print_json;
use crate::editing_studio::StudioStore;
use crate::editing_studio::intelli_search::run_intellisearch as exec_intellisearch;
use crate::editing_studio::packaging_audit::{PackagingDraft, audit_packaging_request};
use crate::editing_studio::retention_audit::{
    audit_composition_retention_with_config, load_channel_retention_config_from_db,
};
use crate::editing_studio::timeline_diff::{
    inspect_agent_checkpoint_diff, resolve_agent_checkpoint_diff,
};
use crate::editing_studio::write_guard::{lease_timeline, notify_agent_write};

fn take_flag(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == name {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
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

fn load_comp(args: &[String]) -> Result<(StudioStore, crate::editing_studio::Composition), String> {
    let project_id = resolve_project_id(args)?;
    let comp_id = take_flag(args, "--composition");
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

pub fn run_timeline_diff(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "inspect" => {
            let (_store, comp) = load_comp(args)?;
            let cp = take_flag(args, "--checkpoint");
            let report = inspect_agent_checkpoint_diff(None, &comp, cp.as_deref())?;
            let val = serde_json::to_value(report).map_err(|e| e.to_string())?;
            print_json(&val)
        }
        "resolve" => {
            let (mut store, mut comp) = load_comp(args)?;
            let cp = take_flag(args, "--checkpoint").ok_or("--checkpoint requis")?;
            let action = take_flag(args, "--action").ok_or("--action requis")?;
            let clip_id = take_flag(args, "--clip-id");
            // Pas de nouveau point de retour : on traite justement un point existant.
            let _guard = lease_timeline(
                &comp.project_id,
                &comp.composition_id,
                "Revue des changements agent",
            )?;
            let before = comp.clone();
            let ok = resolve_agent_checkpoint_diff(
                None,
                &mut comp,
                &cp,
                &action,
                clip_id.as_deref(),
            )?;
            let saved = store.save_composition(&comp)?;
            notify_agent_write(Some(&before), &saved, "Changements agent revus", None);
            print_json(&json!({ "ok": ok, "revision": saved.revision }))
        }
        _ => Err(format!("Sous-commande timeline-diff inconnue : {subcommand}")),
    }
}

pub fn run_intellisearch(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "query" => {
            let query = take_flag(args, "--query").ok_or("--query requis")?;
            let limit = take_flag(args, "--limit")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(10);
            let res = exec_intellisearch(&query, limit)?;
            let val = serde_json::to_value(res).map_err(|e| e.to_string())?;
            print_json(&val)
        }
        _ => Err(format!("Sous-commande intellisearch inconnue : {subcommand}")),
    }
}

pub fn run_retention(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "audit" => {
            let (_store, comp) = load_comp(args)?;
            let mut cfg = load_channel_retention_config_from_db(&comp.project_id);
            if let Some(raw) = take_flag(args, "--max-static-span-sec") {
                cfg.max_static_span_sec = raw
                    .parse::<f64>()
                    .map_err(|_| format!("Valeur --max-static-span-sec invalide : {raw}"))?;
            }
            if let Some(raw) = take_flag(args, "--hook-window-sec") {
                cfg.hook_window_sec = raw
                    .parse::<f64>()
                    .map_err(|_| format!("Valeur --hook-window-sec invalide : {raw}"))?;
            }
            let report = audit_composition_retention_with_config(&comp, &cfg);
            let val = serde_json::to_value(report).map_err(|e| e.to_string())?;
            print_json(&val)
        }
        _ => Err(format!("Sous-commande retention inconnue : {subcommand}")),
    }
}

pub fn run_packaging(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "audit" => {
            let project_id = resolve_project_id(args).ok();
            let max_words = take_flag(args, "--max-words")
                .map(|raw| {
                    raw.parse::<usize>()
                        .map_err(|_| format!("Valeur --max-words invalide : {raw}"))
                })
                .transpose()?;
            let draft = PackagingDraft {
                title: take_flag(args, "--title").unwrap_or_default(),
                thumbnail_headline: take_flag(args, "--thumbnail-headline").unwrap_or_default(),
                badge: take_flag(args, "--badge").unwrap_or_default(),
                max_words,
            };
            let channel_hint = take_flag(args, "--channel-id");
            let report = audit_packaging_request(
                project_id.as_deref(),
                channel_hint.as_deref(),
                &draft,
            )?;
            let val = serde_json::to_value(report).map_err(|e| e.to_string())?;
            print_json(&val)
        }
        _ => Err(format!("Sous-commande packaging inconnue : {subcommand}")),
    }
}
