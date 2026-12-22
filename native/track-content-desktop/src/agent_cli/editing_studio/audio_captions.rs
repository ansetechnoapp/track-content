//! CLI Lot X4 (T15–T17) : captions, copyright, transcript + SRT sidecar (MC1).

use std::path::PathBuf;

use crate::agent_cli::print_json;
use crate::editing_studio::auto_captions::{
    CaptionStylePreset, apply_caption_style_batch, export_composition_srt,
    generate_auto_captions_with_options, probe_whisper_runtime,
};
use crate::editing_studio::copyright_audit::run_copyright_audit;
use crate::editing_studio::StudioStore;
use crate::editing_studio::transcript_edit::{
    run_transcript_delete_ripple, run_transcript_list, run_transcript_update,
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
    args.iter().any(|arg| arg == name)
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

pub fn handle_captions_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("Usage: editing-studio captions <probe|generate|style-batch|export-srt> ...".to_string());
    };
    let rest = &args[1..];
    match sub {
        "probe" => {
            let probe = probe_whisper_runtime();
            print_json(&probe)?;
            Ok(())
        }
        "generate" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let language = take_flag(rest, "--language").unwrap_or_else(|| "fr".to_string());
            let style = CaptionStylePreset::from_str_opt(take_flag(rest, "--style").as_deref());
            let max_chars = take_flag(rest, "--max-chars").and_then(|s| s.parse().ok()).unwrap_or(36);
            let clip_id = take_flag(rest, "--clip-id");
            let sidecar_only = has_flag(rest, "--sidecar-only");
            let res = generate_auto_captions_with_options(
                &project_id,
                composition_id.as_deref(),
                &language,
                style,
                max_chars,
                clip_id.as_deref(),
                sidecar_only,
            )?;
            if let Some(composition) = res.get("composition")
                && let Some(cid) = composition.get("composition_id").and_then(|v| v.as_str())
                && let Some(revision) = composition.get("revision").and_then(|v| v.as_u64())
            {
                crate::events::cli_notify::notify_composition_changed(
                    &project_id,
                    cid,
                    revision,
                    false,
                );
            }
            print_json(&res)?;
            Ok(())
        }
        "export-srt" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let output_path = take_flag(rest, "--output").map(PathBuf::from);
            let res = export_composition_srt(
                &project_id,
                composition_id.as_deref(),
                output_path.as_deref(),
            )?;
            print_json(&res)?;
            Ok(())
        }
        "style-batch" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let style = CaptionStylePreset::from_str_opt(take_flag(rest, "--style").as_deref());
            let track_id = take_flag(rest, "--track-id");
            let mut store = StudioStore::open()?;
            let comps = store.list_compositions(&project_id)?;
            let mut comp = if let Some(cid) = composition_id.as_deref() {
                comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
            } else {
                comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
            };
            let updated = apply_caption_style_batch(&mut comp, style, track_id.as_deref())?;
            let saved = store.save_composition(&comp)?;
            crate::events::cli_notify::notify_composition_changed(
                &project_id,
                &saved.composition_id,
                saved.revision,
                false,
            );
            print_json(&json!({ "ok": true, "updatedCount": updated, "style": style.as_str(), "composition": saved }))?;
            Ok(())
        }
        other => Err(format!("Sous-commande captions inconnue: {other}")),
    }
}

pub fn handle_copyright_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("Usage: editing-studio copyright audit [--project <id>]".to_string());
    };
    let rest = &args[1..];
    match sub {
        "audit" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let report = run_copyright_audit(&project_id, composition_id.as_deref())?;
            print_json(&report)?;
            Ok(())
        }
        other => Err(format!("Sous-commande copyright inconnue: {other}")),
    }
}

pub fn handle_transcript_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("Usage: editing-studio transcript <list|edit|delete-ripple> ...".to_string());
    };
    let rest = &args[1..];
    match sub {
        "list" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let res = run_transcript_list(&project_id, composition_id.as_deref())?;
            print_json(&res)?;
            Ok(())
        }
        "edit" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let clip_id = take_flag(rest, "--clip-id").ok_or_else(|| "Paramètre --clip-id requis".to_string())?;
            let text = take_flag(rest, "--text").ok_or_else(|| "Paramètre --text requis".to_string())?;
            let res = run_transcript_update(&project_id, composition_id.as_deref(), &clip_id, &text)?;
            print_json(&res)?;
            Ok(())
        }
        "delete-ripple" => {
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let clip_id = take_flag(rest, "--clip-id").ok_or_else(|| "Paramètre --clip-id requis".to_string())?;
            let ripple = take_flag(rest, "--ripple").map(|v| v != "false" && v != "0").unwrap_or(true);
            let res = run_transcript_delete_ripple(&project_id, composition_id.as_deref(), &clip_id, ripple)?;
            print_json(&res)?;
            Ok(())
        }
        other => Err(format!("Sous-commande transcript inconnue: {other}")),
    }
}
