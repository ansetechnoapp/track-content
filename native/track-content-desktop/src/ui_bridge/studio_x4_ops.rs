//! Handlers RPC Lot X4 (T14–T17) : SFX preview, Captions, Copyright Audit, Transcript Edit + SRT export (MC1).

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::editing_studio::auto_captions::{
    AutoCaptionsRequest, CaptionStylePreset, apply_caption_style_batch, export_composition_srt,
    generate_auto_captions_v2, probe_whisper_runtime,
};
use crate::editing_studio::cloud_stt::{
    CloudSttConfigRequest, SttEnginePreference, SttPrivacyMode, apply_cloud_config,
};
use crate::editing_studio::copyright_audit::run_copyright_audit;
use crate::editing_studio::sfx_pack::{find_sfx_preset, materialize_sfx_file};
use crate::editing_studio::StudioStore;
use crate::editing_studio::transcript_edit::{
    run_transcript_delete_ripple, run_transcript_list, run_transcript_update,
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

fn to_rpc_err(message: String) -> (&'static str, String) {
    if message.starts_with("BILLING_REQUIRED_BLOCKED") {
        ("billing_required_blocked", message)
    } else {
        ("studio_x4_error", message)
    }
}

pub(super) fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    let res = match method {
        "studio.sfx.preview" => handle_sfx_preview(pid, params),
        "studio.captions.probe" => handle_captions_probe(),
        "studio.captions.generate" => handle_captions_generate(pid, params, events),
        "studio.captions.cloud_config" => handle_captions_cloud_config(params),
        "studio.captions.export_srt" => handle_captions_export_srt(pid, params),
        "studio.captions.style_batch" => handle_captions_style_batch(pid, params, events),
        "studio.copyright.audit" => handle_copyright_audit(pid, params),
        "studio.transcript.list" => handle_transcript_list(pid, params),
        "studio.transcript.update" => handle_transcript_update(pid, params, events),
        "studio.transcript.delete_ripple" => handle_transcript_delete_ripple(pid, params, events),
        _ => return None,
    };
    Some(res.map_err(to_rpc_err))
}

fn handle_sfx_preview(pid: &str, params: &Value) -> Result<Value, String> {
    let slug = opt_str(params, "slug", "slug")
        .or_else(|| opt_str(params, "itemId", "item_id").and_then(|s| s.strip_prefix("sfx:").map(str::to_string)))
        .ok_or_else(|| "Paramètre slug requis".to_string())?;
    let preset = find_sfx_preset(&slug).ok_or_else(|| format!("SFX inconnu: {slug}"))?;
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let path = materialize_sfx_file(&project_id, &slug)?;
    Ok(json!({
        "ok": true,
        "slug": slug,
        "path": path.to_string_lossy().to_string(),
        "durationSec": preset.duration_sec,
        "license": "cc0_procedural",
    }))
}

fn handle_captions_probe() -> Result<Value, String> {
    let probe = probe_whisper_runtime();
    serde_json::to_value(probe).map_err(|e| format!("serialize probe: {e}"))
}

/// Statut masqué, enregistrement ou suppression des clés cloud. La clé brute n'est jamais renvoyée.
fn handle_captions_cloud_config(params: &Value) -> Result<Value, String> {
    apply_cloud_config(&CloudSttConfigRequest {
        provider: opt_str(params, "provider", "provider"),
        api_key: opt_str(params, "apiKey", "api_key"),
        account_id: opt_str(params, "accountId", "account_id"),
        delete: params.get("delete").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn handle_captions_generate(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let language = opt_str(params, "language", "language").unwrap_or_else(|| "fr".to_string());
    let style = CaptionStylePreset::from_str_opt(opt_str(params, "style", "style").as_deref());
    let max_chars = params
        .get("maxCharsPerLine")
        .or_else(|| params.get("max_chars_per_line"))
        .and_then(Value::as_u64)
        .unwrap_or(36) as usize;
    let clip_id = opt_str(params, "clipId", "clip_id");
    let sidecar_only = params
        .get("sidecarOnly")
        .or_else(|| params.get("sidecar_only"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let val = generate_auto_captions_v2(&AutoCaptionsRequest {
        project_id: project_id.clone(),
        composition_id,
        language,
        style,
        max_chars,
        clip_id,
        sidecar_only,
        engine: SttEnginePreference::parse(opt_str(params, "engine", "engine").as_deref())?,
        privacy: SttPrivacyMode::parse(opt_str(params, "privacyMode", "privacy_mode").as_deref())?,
        diarize: params.get("diarize").and_then(Value::as_bool).unwrap_or(false),
    })?;
    if let Some(comp) = val.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": comp }),
        ));
    }
    Ok(val)
}

fn handle_captions_export_srt(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let output_path = opt_str(params, "outputPath", "output_path").map(PathBuf::from);
    export_composition_srt(&project_id, composition_id.as_deref(), output_path.as_deref())
}

fn handle_captions_style_batch(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let style = CaptionStylePreset::from_str_opt(opt_str(params, "style", "style").as_deref());
    let track_id = opt_str(params, "trackId", "track_id");

    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(&project_id)?;
    let mut comp = if let Some(cid) = composition_id.as_deref() {
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };

    let updated = apply_caption_style_batch(&mut comp, style, track_id.as_deref())?;
    let saved = store.save_composition(&comp)?;
    events.push(PushEvent::new(
        "studio.composition.updated",
        json!({ "projectId": project_id, "composition": saved }),
    ));
    Ok(json!({ "ok": true, "updatedCount": updated, "style": style.as_str(), "composition": saved }))
}

fn handle_copyright_audit(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let report = run_copyright_audit(&project_id, composition_id.as_deref())?;
    serde_json::to_value(report).map_err(|e| format!("serialize audit: {e}"))
}

fn handle_transcript_list(pid: &str, params: &Value) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    run_transcript_list(&project_id, composition_id.as_deref())
}

fn handle_transcript_update(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let clip_id = opt_str(params, "clipId", "clip_id").ok_or_else(|| "Paramètre clipId requis".to_string())?;
    let text = params.get("text").and_then(Value::as_str).ok_or_else(|| "Paramètre text requis".to_string())?;
    let val = run_transcript_update(&project_id, composition_id.as_deref(), &clip_id, text)?;
    if let Some(comp) = val.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": comp }),
        ));
    }
    Ok(val)
}

fn handle_transcript_delete_ripple(
    pid: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, String> {
    let project_id = opt_str(params, "projectId", "project_id").unwrap_or_else(|| pid.to_string());
    let composition_id = opt_str(params, "compositionId", "composition_id");
    let clip_id = opt_str(params, "clipId", "clip_id").ok_or_else(|| "Paramètre clipId requis".to_string())?;
    let ripple = params.get("ripple").and_then(Value::as_bool).unwrap_or(true);
    let val = run_transcript_delete_ripple(&project_id, composition_id.as_deref(), &clip_id, ripple)?;
    if let Some(comp) = val.get("composition") {
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": comp }),
        ));
    }
    Ok(val)
}
