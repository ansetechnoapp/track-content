use crate::editing_studio::thumbnail_composer::{
    THUMBNAIL_SCHEMA_VERSION, ThumbnailExportRequest, export_project_thumbnail,
};
use crate::editing_studio::{
    CompositionAssetKind, DesignAnchor, DesignCommentDraft, DesignCommentKind, DesignStore,
    StudioStore, TimelineImageFilter, TimelineImageSort, VideoCaptureMode, filter_timeline_images,
    timeline_image_entries, track_image_summaries,
};
use crate::editing_studio::video_capture::{
    extract_project_video_frames, list_project_video_captures, purge_project_video_captures,
};
use serde_json::{Value, json};
use std::collections::HashSet;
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

fn opt_str(params: &Value, camel: &str, snake: &str) -> Option<String> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn opt_f32(params: &Value, camel: &str, snake: &str) -> Option<f32> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_f64)
        .map(|v| v as f32)
}

fn opt_u32(params: &Value, camel: &str, snake: &str) -> Option<u32> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

fn opt_bool(params: &Value, camel: &str, snake: &str) -> Option<bool> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_bool)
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
    let comment = if opt_bool(params, "resolved", "resolved") == Some(false) {
        store
            .reopen_comment(project_id, &comment_id)
            .map_err(|error| ("design_comment_reopen_failed", error))?
    } else {
        store
            .resolve_comment(project_id, &comment_id)
            .map_err(|error| ("design_comment_resolve_failed", error))?
    };
    Ok(json!({ "comment": comment }))
}

pub fn handle_design_accept_correction(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comment = store
        .accept_correction(project_id, &comment_id)
        .map_err(|error| ("design_correction_accept_failed", error))?;
    let board = store
        .board(project_id)
        .map_err(|error| ("design_board_failed", error))?;
    Ok(json!({ "comment": comment, "board": board }))
}

pub fn handle_design_request_rework(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let body = params
        .get("body")
        .or_else(|| params.get("text"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comment = store
        .request_rework(project_id, &comment_id, &body)
        .map_err(|error| ("design_correction_rework_failed", error))?;
    let board = store
        .board(project_id)
        .map_err(|error| ("design_board_failed", error))?;
    Ok(json!({ "comment": comment, "board": board }))
}

pub fn handle_design_reopen_comment(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comment = store
        .reopen_comment(project_id, &comment_id)
        .map_err(|error| ("design_comment_reopen_failed", error))?;
    let board = store
        .board(project_id)
        .map_err(|error| ("design_board_failed", error))?;
    Ok(json!({ "comment": comment, "board": board }))
}

pub fn handle_design_dismiss_comment(project_id: &str, params: &Value) -> RpcResult {
    let comment_id = required_str(params, "commentId")?;
    let mut store = DesignStore::open().map_err(|error| ("design_store_failed", error))?;
    let comment = store
        .dismiss_comment(project_id, &comment_id)
        .map_err(|error| ("design_comment_dismiss_failed", error))?;
    let board = store
        .board(project_id)
        .map_err(|error| ("design_board_failed", error))?;
    Ok(json!({ "comment": comment, "board": board }))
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

/// Ajoute une source sauf si son chemin (sans égard à la casse ni au séparateur) est déjà listé.
fn push_unique_source(
    sources: &mut Vec<Value>,
    seen: &mut HashSet<String>,
    label: String,
    path: &str,
) {
    if seen.insert(path.to_lowercase().replace('\\', "/")) {
        sources.push(json!({ "label": label, "path": path }));
    }
}

pub fn handle_capture_sources(project_id: &str, _params: &Value) -> RpcResult {
    let store = StudioStore::open().map_err(|error| ("store_open_failed", error))?;
    let compositions = store
        .list_compositions(project_id)
        .map_err(|error| ("compositions_load_failed", error))?;
    let mut sources = Vec::new();
    let mut seen = HashSet::new();
    for composition in compositions {
        for asset in composition.assets {
            let path = Path::new(&asset.path);
            let is_video = asset.kind == CompositionAssetKind::Video
                || path.extension().is_some_and(|extension| {
                    matches!(extension.to_string_lossy().to_lowercase().as_str(), "mp4" | "mov" | "webm")
                });
            if is_video && path.is_file() {
                let label = format!("{} (Médias)", asset.name);
                push_unique_source(&mut sources, &mut seen, label, &asset.path);
            }
        }
    }
    if let Ok(renders) = store.list_renders(project_id, 0, 50) {
        for render in renders {
            if let Some(version) = render.latest_version
                && Path::new(&version.storage_path).is_file()
            {
                let label = format!("{} v{} (Rendu)", render.name, version.version_number);
                push_unique_source(&mut sources, &mut seen, label, &version.storage_path);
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

pub fn handle_thumbnail_export(project_id: &str, params: &Value) -> RpcResult {
    let pid = opt_str(params, "projectId", "project_id")
        .unwrap_or_else(|| project_id.trim().to_owned());
    if pid.is_empty() {
        return Err(("invalid_params", "project_id requis pour l'export miniature.".to_owned()));
    }
    let dry_run = opt_bool(params, "dryRun", "dry_run").unwrap_or(false);
    let req = ThumbnailExportRequest {
        schema_version: THUMBNAIL_SCHEMA_VERSION.to_owned(),
        project_id: pid,
        source_image_path: opt_str(params, "sourceImagePath", "source_image_path"),
        image_data_base64: opt_str(params, "imageDataBase64", "image_data_base64"),
        output_name: opt_str(params, "outputName", "output_name"),
        format: opt_str(params, "format", "format").unwrap_or_else(|| "png".to_owned()),
        width: opt_u32(params, "width", "width").unwrap_or(1280),
        height: opt_u32(params, "height", "height").unwrap_or(720),
        preset: opt_str(params, "preset", "preset"),
        world_id: opt_str(params, "worldId", "world_id"),
        background_blur_px: opt_f32(params, "backgroundBlurPx", "background_blur_px").unwrap_or(0.0),
        contrast: opt_f32(params, "contrast", "contrast").unwrap_or(1.0),
        saturation: opt_f32(params, "saturation", "saturation").unwrap_or(1.0),
        vignette: opt_f32(params, "vignette", "vignette").unwrap_or(0.0),
        light_color_hex: opt_str(params, "lightColorHex", "light_color_hex"),
        light_x_percent: opt_f32(params, "lightXPercent", "light_x_percent").unwrap_or(72.0),
        light_y_percent: opt_f32(params, "lightYPercent", "light_y_percent").unwrap_or(24.0),
        light_intensity: opt_f32(params, "lightIntensity", "light_intensity").unwrap_or(0.0),
        light_radius_percent: opt_f32(params, "lightRadiusPercent", "light_radius_percent")
            .unwrap_or(48.0),
        headline: opt_str(params, "headline", "headline"),
        badge: opt_str(params, "badge", "badge"),
        accent_color_hex: opt_str(params, "accentColorHex", "accent_color_hex"),
        dry_run,
        cutout_subject: opt_bool(params, "cutoutSubject", "cutout_subject").unwrap_or(false),
        cutout_outline_hex: opt_str(params, "cutoutOutlineHex", "cutout_outline_hex"),
    };
    let result = export_project_thumbnail(&req, dry_run)
        .map_err(|error| ("thumbnail_export_failed", error))?;
    Ok(json!(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_sources_are_unique_by_case_insensitive_path() {
        let mut sources = Vec::new();
        let mut seen = HashSet::new();
        for (label, path) in [
            ("Média", r"C:\Medias\Clip.mp4"),
            ("Autre composition", r"c:\medias\clip.MP4"),
            ("Rendu", "C:/Medias/Clip.mp4"),
            ("Second", r"C:\Medias\Other.mp4"),
        ] {
            push_unique_source(&mut sources, &mut seen, label.to_owned(), path);
        }
        let labels: Vec<_> = sources.iter().map(|source| source["label"].as_str()).collect();
        assert_eq!(labels, [Some("Média"), Some("Second")]);
        assert_eq!(sources[0]["path"], r"C:\Medias\Clip.mp4");
    }
}
