//! CLI Lot X4 (T15–T17) : captions, copyright, transcript + SRT sidecar (MC1).

use std::path::PathBuf;

use crate::agent_cli::print_json;
use crate::editing_studio::auto_captions::{
    AutoCaptionsRequest, CaptionStylePreset, apply_caption_style_batch, export_composition_srt,
    generate_auto_captions_v2, probe_whisper_runtime,
};
use crate::editing_studio::cloud_stt::{
    CloudSttConfigRequest, SttEnginePreference, SttPrivacyMode, apply_cloud_config,
};
use crate::editing_studio::copyright_audit::run_copyright_audit;
use crate::editing_studio::{Composition, StudioStore};
use crate::editing_studio::write_guard::{
    begin_timeline_write, commit_agent_write, notify_agent_write,
};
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

fn find_target_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Composition, String> {
    let mut compositions = store.list_compositions(project_id)?.into_iter();
    match composition_id {
        Some(id) => compositions
            .find(|composition| composition.composition_id == id)
            .ok_or_else(|| format!("Composition introuvable: {id}")),
        None => compositions
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}")),
    }
}

pub fn handle_captions_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("Usage: editing-studio captions <probe|generate|cloud-config|style-batch|export-srt> ...".to_string());
    };
    let rest = &args[1..];
    match sub {
        "probe" => {
            let probe = probe_whisper_runtime();
            print_json(&probe)?;
            Ok(())
        }
        "cloud-config" => {
            let res = apply_cloud_config(&CloudSttConfigRequest {
                provider: take_flag(rest, "--provider"),
                api_key: take_flag(rest, "--api-key"),
                account_id: take_flag(rest, "--account-id"),
                delete: has_flag(rest, "--delete"),
            })?;
            print_json(&res)?;
            Ok(())
        }
        "generate" => {
            let engine = SttEnginePreference::parse(take_flag(rest, "--engine").as_deref())?;
            let privacy = SttPrivacyMode::parse(take_flag(rest, "--privacy").as_deref())?;
            let project_id = resolve_project_id(rest)?;
            let composition_id = take_flag(rest, "--composition");
            let language = take_flag(rest, "--language").unwrap_or_else(|| "fr".to_string());
            let style = CaptionStylePreset::from_str_opt(take_flag(rest, "--style").as_deref());
            let max_chars = take_flag(rest, "--max-chars").and_then(|s| s.parse().ok()).unwrap_or(36);
            let clip_id = take_flag(rest, "--clip-id");
            let sidecar_only = has_flag(rest, "--sidecar-only");
            let store = StudioStore::open()?;
            let before = find_target_composition(&store, &project_id, composition_id.as_deref())?;
            let guard = begin_timeline_write(&project_id, &before, "Génération des légendes")?;
            let res = generate_auto_captions_v2(&AutoCaptionsRequest {
                project_id: project_id.clone(),
                composition_id: Some(before.composition_id.clone()),
                language,
                style,
                max_chars,
                clip_id,
                sidecar_only,
                engine,
                privacy,
                diarize: has_flag(rest, "--diarize"),
            })?;
            if let Some(saved) = store.get_composition(&project_id, &before.composition_id)?
                && saved.revision != before.revision
            {
                guard.finish(&saved);
                notify_agent_write(Some(&before), &saved, "Légendes générées", None);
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
            let mut comp =
                find_target_composition(&store, &project_id, composition_id.as_deref())?;
            let updated = apply_caption_style_batch(&mut comp, style, track_id.as_deref())?;
            let saved = commit_agent_write(&mut store, &comp, "Style des légendes")?;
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
