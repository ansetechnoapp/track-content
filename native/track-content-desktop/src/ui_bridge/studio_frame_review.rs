use crate::editing_studio::{
    CompositionAssetKind, DesignAnchor, DesignCommentDraft, DesignCommentKind, DesignStore, StudioStore,
    TimelineImageFilter, TimelineImageSort, VideoCaptureMode, filter_timeline_images,
    timeline_image_entries, track_image_summaries,
};
use crate::editing_studio::video_capture::{
    extract_project_video_frames, list_project_video_captures, purge_project_video_captures,
};
use serde_json::{Value, json};
use std::path::Path;

type RpcResult = Result<Value, (&'static str, String)>;

fn required_str(params: &Value, key: &str) -> Result<String, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or(("invalid_params", format!("Parametre requis manquant : {key}.")))
}

fn deserialize_draft(project_id: &str, params: &Value) -> Result<DesignCommentDraft, String> {
    let revision_id = required_str(params, "revisionId")
        .map_err(|(_, message)| message)?;
    let kind: DesignCommentKind = serde_json::from_value(
        params
            .get("kind")
            .cloned()
            .unwrap_or_else(|| serde_json::json!("note")),
    )
    .map_err(|error| format!("Type de commentaire invalide : {error}"))?;
    let anchor: DesignAnchor = serde_json::from_value(
        params
            .get("anchor")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({ "type": "general" })),
    )
    .map_err(|error| format!("Ancrage invalide : {error}"))?;
    let body = params
        .get("body")
        .or_else(|| params.get("text"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok(DesignCommentDraft {
        project_id: project_id.to_owned(),
        revision_id,
        body,
        kind,
        anchor,
    })
}

pub fn handle_design_board(project_id: &str) -> RpcResult {
    let store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let board = store
        .board(project_id)
        .map_err(|error| ("design_board_failed", error))?;
    Ok(json!({ "board": board, "staleCache": false }))
}

pub fn handle_design_comments(project_id: &str, params: &Value) -> RpcResult {
    let revision_id = required_str(params, "revisionId")?;
    let store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comments = store
        .comments(project_id, &revision_id, 0, 100)
        .map_err(|error| ("design_comments_failed", error))?;
    Ok(json!({ "comments": comments }))
}

pub fn handle_design_save_draft(project_id: &str, params: &Value) -> RpcResult {
    let draft = deserialize_draft(project_id, params)
        .map_err(|error| ("invalid_design_draft", error.to_string()))?;
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    store
        .save_comment_draft(&draft)
        .map_err(|error| ("design_draft_save_failed", error))?;
    Ok(json!({ "saved": true, "projectId": project_id }))
}

pub fn handle_design_publish_comment(project_id: &str, params: &Value) -> RpcResult {
    let draft = deserialize_draft(project_id, params)
        .map_err(|error| ("invalid_design_draft", error.to_string()))?;
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comment = store
        .publish_comment(&draft)
        .map_err(|error| ("design_comment_publish_failed", error))?;
    let board = store
        .board(project_id)
        .map_err(|error| ("design_board_failed", error))?;
    Ok(json!({ "comment": comment, "board": board }))
}

pub fn handle_design_resolve_comment(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comment = store
        .resolve_comment(project_id, &comment_id)
        .map_err(|error| ("design_comment_resolve_failed", error))?;
    Ok(json!({ "comment": comment }))
}

pub fn handle_design_approve_board(project_id: &str) -> RpcResult {
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let receipt = store
        .approve_board(project_id)
        .map_err(|error| ("design_board_approve_failed", error))?;
    Ok(json!(receipt))
}

pub fn handle_timeline_images_list(project_id: &str, params: &Value) -> RpcResult {
    let composition_id = params
        .get("compositionId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    let composition = match composition_id {
        Some(id) => compositions
            .into_iter()
            .find(|item| item.composition_id == id)
            .ok_or(("composition_not_found", "Composition introuvable.".to_owned()))?,
        None => compositions
            .into_iter()
            .next()
            .ok_or(("composition_not_found", "Aucune composition n’existe pour ce projet.".to_owned()))?,
    };
    let entries = timeline_image_entries(&composition);
    let track_id = params
        .get("trackId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned);
    let visible_tracks_only = params
        .get("visibleTracksOnly")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let query = params
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let sort = match params.get("sort").and_then(Value::as_str) {
        Some("by_track") => TimelineImageSort::ByTrack,
        _ => TimelineImageSort::Chronological,
    };
    let filtered = filter_timeline_images(
        &entries,
        &TimelineImageFilter {
            track_id,
            visible_tracks_only,
            query,
            sort,
        },
    );
    let tracks = track_image_summaries(&composition, &entries);
    Ok(json!({
        "compositionId": composition.composition_id,
        "entries": filtered,
        "tracks": tracks,
    }))
}

pub fn handle_capture_sources(project_id: &str, _params: &Value) -> RpcResult {
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    let mut sources = Vec::new();
    for composition in compositions {
        for asset in composition.assets {
            let path = Path::new(&asset.path);
            let is_video = asset.kind == CompositionAssetKind::Video
                || path.extension().is_some_and(|extension| {
                    matches!(extension.to_string_lossy().to_lowercase().as_str(), "mp4" | "mov" | "webm")
                });
            if is_video && path.is_file() {
                sources.push(json!({ "label": format!("{} (Médias)", asset.name), "path": asset.path }));
            }
        }
    }
    if let Ok(renders) = store.list_renders(project_id, 0, 50) {
        for render in renders {
            if let Some(version) = render.latest_version
                && Path::new(&version.storage_path).is_file()
            {
                sources.push(json!({
                    "label": format!("{} v{} (Rendu)", render.name, version.version_number),
                    "path": version.storage_path,
                }));
            }
        }
    }
    Ok(json!({ "sources": sources }))
}

pub fn handle_capture_list(project_id: &str, params: &Value) -> RpcResult {
    let video_path = required_str(params, "videoPath")?;
    let summary = list_project_video_captures(project_id, Path::new(&video_path))
        .map_err(|error| ("captures_list_failed", error))?;
    Ok(json!(summary))
}

pub fn handle_capture_extract(project_id: &str, params: &Value) -> RpcResult {
    let video_path = required_str(params, "videoPath")?;
    let mode = match params.get("mode").and_then(Value::as_str) {
        Some("every_second") => VideoCaptureMode::EverySecond,
        _ => VideoCaptureMode::Intelligent,
    };
    let summary = extract_project_video_frames(project_id, Path::new(&video_path), mode)
        .map_err(|error| ("captures_extract_failed", error))?;
    Ok(json!(summary))
}

pub fn handle_capture_purge(project_id: &str, params: &Value) -> RpcResult {
    let video_path = required_str(params, "videoPath")?;
    let kept_hashes = params
        .get("keptHashes")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let summary = purge_project_video_captures(project_id, Path::new(&video_path), &kept_hashes)
        .map_err(|error| ("captures_purge_failed", error))?;
    Ok(json!(summary))
}
