use serde_json::json;
use std::path::Path;

use crate::agent_cli::print_json;
use crate::editing_studio::StudioStore;
use crate::editing_studio::auto_reframe::{
    reframe_composition_to_9x16, sample_clip_subject_for_reframe,
};
use crate::editing_studio::proxies::resolve_canonical_project_dir;
use crate::editing_studio::subject_fx::{SubjectFxKind, apply_subject_fx_in_comp};
use crate::editing_studio::subject_mask::{extract_subject_mask, probe_subject_mask_runtime};
use crate::editing_studio::write_guard::commit_agent_write;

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

pub fn run_subject_mask(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "probe" => {
            let probe = probe_subject_mask_runtime();
            let val = serde_json::to_value(probe).map_err(|e| e.to_string())?;
            print_json(&val)
        }
        "extract" => {
            let source = take_flag(args, "--source").ok_or("--source requis")?;
            let time_us = take_flag(args, "--time-us")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let project_dir = resolve_project_id(args)
                .ok()
                .and_then(|p| resolve_canonical_project_dir(&p).ok());
            let res = extract_subject_mask(Path::new(&source), time_us, project_dir.as_deref())?;
            let val = serde_json::to_value(res).map_err(|e| e.to_string())?;
            print_json(&val)
        }
        _ => Err(format!("Sous-commande subject-mask inconnue : {subcommand}")),
    }
}

pub fn run_subject_fx(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "apply" => {
            let (mut store, mut comp) = load_comp(args)?;
            let kind_raw = take_flag(args, "--kind").ok_or("--kind requis")?;
            let kind = SubjectFxKind::from_slug(&kind_raw)?;
            let clip_id = take_flag(args, "--clip-id");
            let text_clip_id = take_flag(args, "--text-clip-id");
            let project_dir = resolve_canonical_project_dir(&comp.project_id).ok();
            let report = apply_subject_fx_in_comp(
                &mut comp,
                kind,
                clip_id.as_deref(),
                text_clip_id.as_deref(),
                project_dir.as_deref(),
            )?;
            let saved = commit_agent_write(&mut store, &comp, "Effet sujet")?;
            print_json(&json!({ "report": report, "revision": saved.revision }))
        }
        _ => Err(format!("Sous-commande subject-fx inconnue : {subcommand}")),
    }
}

pub fn run_auto_reframe(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "run" => {
            let (mut store, comp) = load_comp(args)?;
            let create_copy = take_flag(args, "--create-copy")
                .map(|v| v != "false" && v != "0")
                .unwrap_or(true);
            let project_dir = resolve_canonical_project_dir(&comp.project_id).ok();
            let report = reframe_composition_to_9x16(&comp, create_copy, &|cid, t| {
                sample_clip_subject_for_reframe(&comp, cid, t, project_dir.as_deref())
            })?;
            let saved =
                commit_agent_write(&mut store, &report.composition, "Recadrage 9:16")?;
            print_json(&json!({
                "ok": report.ok,
                "sourceCompositionId": report.source_composition_id,
                "targetCompositionId": report.target_composition_id,
                "createdCopy": report.created_copy,
                "aspectRatio": report.aspect_ratio,
                "reframedClipCount": report.reframed_clip_count,
                "keyframeCount": report.keyframe_count,
                "adjustedTextCount": report.adjusted_text_count,
                "revision": saved.revision,
            }))
        }
        _ => Err(format!("Sous-commande auto-reframe inconnue : {subcommand}")),
    }
}
