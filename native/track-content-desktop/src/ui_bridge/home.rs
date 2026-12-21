//! RPC handlers for Home dashboard: artifacts (export/open/preview) and Sites & Media panel.

use super::browser::BrowserUiCommand;
use super::handlers::BridgeContext;
use crate::sites;
use crate::storage::Database;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const TEXT_PREVIEW_LIMIT: usize = 512 * 1024;

/// Synthèse lecture seule légère du montage actif et de la chaîne propriétaire
/// pour l'écran `Accueil agents`. Retourne `Null` si aucun projet actif ou en cas
/// d'erreur non bloquante.
pub fn build_studio_snapshot(project_id: &str) -> Value {
    let pid = project_id.trim();
    if pid.is_empty() {
        return Value::Null;
    }
    let compositions = crate::editing_studio::StudioStore::open()
        .and_then(|store| store.list_compositions(pid))
        .unwrap_or_default();
    let (composition_count, timeline_clip_count, visual_clip_count, audio_clip_count, text_clip_count) =
        if let Some(comp) = compositions.first() {
            let visual = comp.video_clips.len() + comp.image_clips.len();
            let audio = comp.audio_clips.len();
            let text = comp.text_clips.len();
            let total = visual + audio + text + comp.graphic_clips.len() + comp.quiz_clips.len();
            (compositions.len(), total, visual, audio, text)
        } else {
            (compositions.len(), 0, 0, 0, 0)
        };

    let (owning_channel_id, owning_channel_name) = crate::workspace_hub::bootstrap_summary_json()
        .ok()
        .and_then(|summary| {
            let channel_id = summary
                .get("projectChannelMap")
                .and_then(|map| map.get(pid))
                .and_then(|entry| entry.get("channelId"))
                .and_then(Value::as_str)?
                .to_owned();
            let channel_name = summary
                .get("channels")
                .and_then(Value::as_array)
                .and_then(|channels| {
                    channels.iter().find(|ch| {
                        ch.get("channelId").and_then(Value::as_str) == Some(channel_id.as_str())
                    })
                })
                .and_then(|ch| ch.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            Some((Some(channel_id), Some(channel_name)))
        })
        .unwrap_or((None, None));

    json!({
        "compositionCount": composition_count,
        "timelineClipCount": timeline_clip_count,
        "visualClipCount": visual_clip_count,
        "audioClipCount": audio_clip_count,
        "textClipCount": text_clip_count,
        "owningChannelId": owning_channel_id,
        "owningChannelName": owning_channel_name,
    })
}

pub fn handle_artifact_export(params: &Value) -> Result<Value, (&'static str, String)> {
    let storage_ref = params
        .get("storageRef")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "storageRef requis".to_owned()))?;
    let source = Path::new(storage_ref);
    if !source.is_file() {
        return Err(("not_found", format!("Fichier introuvable : {storage_ref}")));
    }
    let default_name = params
        .get("fileName")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_owned())
        .or_else(|| {
            source
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_owned())
        })
        .unwrap_or_else(|| "artefact".to_owned());

    let Some(target) = rfd::FileDialog::new().set_file_name(&default_name).save_file() else {
        return Ok(json!({ "cancelled": true }));
    };
    fs::copy(source, &target).map_err(|e| ("io_failed", format!("Copie impossible : {e}")))?;
    Ok(json!({
        "cancelled": false,
        "exportedPath": target.to_string_lossy(),
    }))
}

pub fn handle_artifact_open(params: &Value) -> Result<Value, (&'static str, String)> {
    let storage_ref = params
        .get("storageRef")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "storageRef requis".to_owned()))?;
    let reveal = params.get("reveal").and_then(Value::as_bool).unwrap_or(false);
    let path = Path::new(storage_ref);
    if !path.exists() {
        return Err(("not_found", format!("Chemin introuvable : {storage_ref}")));
    }
    #[cfg(windows)]
    {
        if reveal {
            let arg = format!("/select,{}", path.display());
            std::process::Command::new("explorer.exe")
                .arg(arg)
                .spawn()
                .map_err(|e| ("open_failed", format!("Impossible d'ouvrir l'Explorateur : {e}")))?;
        } else {
            crate::system_command::background_command("cmd")
                .args(["/C", "start", "", &path.to_string_lossy()])
                .spawn()
                .map_err(|e| ("open_failed", format!("Impossible d'ouvrir le fichier : {e}")))?;
        }
    }
    #[cfg(not(windows))]
    {
        let target = if reveal {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        crate::system_command::background_command("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| ("open_failed", format!("Impossible d'ouvrir : {e}")))?;
    }
    Ok(json!({ "ok": true, "revealed": reveal }))
}

pub fn handle_artifact_preview(
    params: &Value,
    bridge_port: u16,
) -> Result<Value, (&'static str, String)> {
    let storage_ref = params
        .get("storageRef")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "storageRef requis".to_owned()))?;
    let path = Path::new(storage_ref);
    if !path.is_file() {
        return Err(("not_found", format!("Fichier introuvable : {storage_ref}")));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = params
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_text = mime.starts_with("text/")
        || matches!(
            ext.as_str(),
            "json" | "txt" | "md" | "srt" | "vtt" | "csv" | "log" | "yaml" | "yml"
        );
    if is_text {
        let bytes = fs::read(path).map_err(|e| ("io_failed", format!("Lecture impossible : {e}")))?;
        let truncated = bytes.len() > TEXT_PREVIEW_LIMIT;
        let slice = if truncated {
            &bytes[..TEXT_PREVIEW_LIMIT]
        } else {
            &bytes[..]
        };
        let text = String::from_utf8_lossy(slice).into_owned();
        return Ok(json!({
            "kind": "text",
            "text": text,
            "truncated": truncated,
        }));
    }

    let kind = if mime.starts_with("video/") || matches!(ext.as_str(), "mp4" | "mov" | "webm" | "mkv")
    {
        "video"
    } else if mime.starts_with("audio/") || matches!(ext.as_str(), "mp3" | "wav" | "aac" | "ogg" | "m4a")
    {
        "audio"
    } else {
        "image"
    };

    let encoded: String = storage_ref
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    let media_url = format!("http://127.0.0.1:{bridge_port}/media?path={encoded}");
    Ok(json!({
        "kind": kind,
        "mediaUrl": media_url,
    }))
}

pub fn handle_sites_state(
    project_id: &str,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let providers: Vec<Value> = sites::PROVIDERS
        .iter()
        .map(|p| {
            let supports_api_key = p.capabilities.iter().any(|capability| {
                matches!(*capability, "media.search" | "media.download")
            });
            let api_key_saved = if supports_api_key {
                sites::api_key_saved(p.id).unwrap_or(false)
            } else {
                false
            };
            json!({
                "id": p.id,
                "label": p.title,
                "supportsApiKey": supports_api_key,
                "apiKeySaved": api_key_saved,
                "supportsSearch": p.capabilities.contains(&"media.search"),
            })
        })
        .collect();

    let jobs: Vec<Value> = if project_id.trim().is_empty() {
        Vec::new()
    } else {
        let database = Database::open().map_err(|e| ("db_open_failed", e))?;
        sites::list_project_jobs(&database, project_id, 20)
            .unwrap_or_default()
            .into_iter()
            .map(|job| serde_json::to_value(job).unwrap_or(Value::Null))
            .collect()
    };

    let bookmarks_snapshot = context
        .browser_state
        .lock()
        .map(|s| s.snapshot.clone())
        .unwrap_or_else(|_| json!({}));

    Ok(json!({
        "projectId": project_id,
        "providers": providers,
        "jobs": jobs,
        "bookmarks": bookmarks_snapshot,
    }))
}

pub fn handle_sites_save_api_key(params: &Value) -> Result<Value, (&'static str, String)> {
    let provider_id = params
        .get("providerId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let api_key = params
        .get("apiKey")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if provider_id.is_empty() || api_key.is_empty() {
        return Err(("invalid_params", "providerId et apiKey requis".to_owned()));
    }
    sites::save_api_key(provider_id, api_key).map_err(|e| ("sites_key_save_failed", e))?;
    Ok(json!({ "ok": true, "providerId": provider_id }))
}

pub fn handle_sites_delete_api_key(params: &Value) -> Result<Value, (&'static str, String)> {
    let provider_id = params
        .get("providerId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if provider_id.is_empty() {
        return Err(("invalid_params", "providerId requis".to_owned()));
    }
    sites::delete_api_key(provider_id).map_err(|e| ("sites_key_delete_failed", e))?;
    Ok(json!({ "ok": true, "providerId": provider_id }))
}

pub fn handle_sites_search(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err(("project_required", "Aucun projet actif".to_owned()));
    }
    let provider_id = params
        .get("providerId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let query = params
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let media_type = params
        .get("mediaType")
        .and_then(Value::as_str)
        .unwrap_or("video")
        .trim();
    if provider_id.is_empty() || query.is_empty() {
        return Err(("invalid_params", "providerId et query requis".to_owned()));
    }
    let request = sites::SiteRequest {
        schema_version: 1,
        request_id: format!("ui-v2-search-{}", uuid::Uuid::new_v4().simple()),
        project_id: project_id.to_owned(),
        provider: provider_id.to_owned(),
        action: "media.search".to_owned(),
        params: json!({
            "query": query,
            "media_type": media_type,
        }),
    };
    sites::submit_request(request).map_err(|e| ("sites_search_failed", e))
}

pub fn handle_sites_download(
    project_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err(("project_required", "Aucun projet actif".to_owned()));
    }
    let provider_id = params
        .get("providerId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let media_type = params
        .get("mediaType")
        .and_then(Value::as_str)
        .unwrap_or("video")
        .trim();
    let title = params.get("title").and_then(Value::as_str).unwrap_or("");
    if provider_id.is_empty() || url.is_empty() {
        return Err(("invalid_params", "providerId et url requis".to_owned()));
    }
    let request = sites::SiteRequest {
        schema_version: 1,
        request_id: format!("ui-v2-download-{}", uuid::Uuid::new_v4().simple()),
        project_id: project_id.to_owned(),
        provider: provider_id.to_owned(),
        action: "media.download".to_owned(),
        params: json!({
            "url": url,
            "media_type": media_type,
            "title": title,
        }),
    };
    sites::submit_request(request).map_err(|e| ("sites_download_failed", e))
}

pub fn handle_sites_transition_job(params: &Value) -> Result<Value, (&'static str, String)> {
    let job_id = params
        .get("jobId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let action = params
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if job_id.is_empty() || action.is_empty() {
        return Err(("invalid_params", "jobId et action requis".to_owned()));
    }
    sites::transition_job(job_id, action).map_err(|e| ("sites_transition_failed", e))
}

pub fn handle_sites_bookmarks_open(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if url.is_empty() {
        return Err(("invalid_params", "url requise".to_owned()));
    }
    let _ = context
        .browser_tx
        .send(BrowserUiCommand::Nav("open_url".to_owned(), Some(url.to_owned())));
    context.notify_host_wakeup();
    Ok(json!({ "ok": true, "url": url }))
}

pub fn handle_sites_bookmarks_add(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let title = params
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let url = params
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if url.is_empty() {
        return Err(("invalid_params", "url requise".to_owned()));
    }
    let _ = context.browser_tx.send(BrowserUiCommand::Nav(
        "open_bookmarks".to_owned(),
        None,
    ));
    context.notify_host_wakeup();
    Ok(json!({ "ok": true, "title": title, "url": url }))
}

pub fn handle_sites_bookmarks_retry(context: &BridgeContext) -> Result<Value, (&'static str, String)> {
    let _ = context.browser_tx.send(BrowserUiCommand::BookmarksRetry);
    context.notify_host_wakeup();
    Ok(json!({ "ok": true }))
}
