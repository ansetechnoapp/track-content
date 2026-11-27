//! Live control of the ephemeral video-capture panel (`StudioVideoCaptureControl`).
//!
//! The panel's extract/list/purge work lives in
//! `editing_studio::video_capture`; this module only maps the bounded live
//! operations onto that shared domain and keeps the UI state in sync.

use super::TrackContentApp;
use crate::agent_runtime::contract::{StudioVideoCaptureMode, StudioVideoCaptureOperation};
use crate::editing_studio::video_capture::{
    VideoCaptureMode, extract_project_video_frames, list_project_video_captures,
    preview_purge_project_video_captures, purge_project_video_captures,
};

pub(super) fn apply(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioVideoCaptureOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let workspace = &mut app.workspaces.editing_studio;
    match operation {
        StudioVideoCaptureOperation::SelectVideo { video_path } => {
            let available = super::editing_studio_video_capture_ui::discover_project_videos(workspace);
            let (name, path) = available
                .into_iter()
                .find(|(_, path)| path.to_string_lossy() == video_path.as_str())
                .ok_or("La vidéo demandée n’appartient pas à ce projet.")?;
            workspace.video_capture.selected_video_name = Some(name);
            workspace.video_capture.selected_video_path = Some(path.clone());
            workspace.video_capture.error = None;
            reload_state(workspace, &path);
        }
        StudioVideoCaptureOperation::SetMode { mode } => {
            workspace.video_capture.mode = match mode {
                StudioVideoCaptureMode::Intelligent => VideoCaptureMode::Intelligent,
                StudioVideoCaptureMode::EverySecond => VideoCaptureMode::EverySecond,
            };
        }
        StudioVideoCaptureOperation::Extract {} => {
            if workspace.video_capture.is_extracting {
                return Err("Une extraction de captures est déjà en cours.".into());
            }
            let video_path = workspace
                .video_capture
                .selected_video_path
                .clone()
                .ok_or("Sélectionne d’abord une vidéo du projet.")?;
            workspace.video_capture.is_extracting = true;
            workspace.video_capture.error = None;
            workspace.video_capture.status = Some("Extraction des captures en cours…".into());
            let mode = workspace.video_capture.mode;
            let result = extract_project_video_frames(project_id, &video_path, mode);
            workspace.video_capture.is_extracting = false;
            match result {
                Ok(summary) => {
                    workspace.video_capture.total_cache_bytes = summary.total_cache_bytes;
                    workspace.video_capture.frames = summary.frames;
                    workspace.video_capture.selected_frame_index =
                        (!workspace.video_capture.frames.is_empty()).then_some(0);
                    workspace.video_capture.status = Some(format!(
                        "{} captures extraites avec succès.",
                        workspace.video_capture.frames.len()
                    ));
                }
                Err(error) => {
                    workspace.video_capture.error = Some(error.clone());
                    workspace.video_capture.status = None;
                    return Err(error);
                }
            }
        }
        StudioVideoCaptureOperation::SelectFrame { index } => {
            if *index >= workspace.video_capture.frames.len() {
                return Err("La frame demandée n’existe pas dans le cache.".into());
            }
            workspace.video_capture.selected_frame_index = Some(*index);
        }
        StudioVideoCaptureOperation::StepFrame { delta } => {
            let current = workspace.video_capture.selected_frame_index.unwrap_or(0) as i64;
            let count = workspace.video_capture.frames.len() as i64;
            if count == 0 {
                return Err("Aucune capture n’est disponible.".into());
            }
            let next = (current + i64::from(*delta)).clamp(0, count - 1);
            workspace.video_capture.selected_frame_index = Some(next as usize);
        }
        StudioVideoCaptureOperation::Purge { confirm } => {
            let video_path = workspace
                .video_capture
                .selected_video_path
                .clone()
                .ok_or("Sélectionne d’abord une vidéo du projet.")?;
            let keep: Vec<String> = workspace
                .video_capture
                .frames
                .iter()
                .filter(|frame| frame.has_comment)
                .map(|frame| frame.sha256.clone())
                .collect();
            if !*confirm {
                let (purgeable, kept, bytes) = preview_purge_project_video_captures(
                    project_id,
                    &video_path,
                    &keep,
                )?;
                workspace.video_capture.status = Some(format!(
                    "Aperçu de purge : {purgeable} frames supprimables, {kept} conservées, {bytes} octets récupérables."
                ));
                return Ok(());
            }
            let summary = purge_project_video_captures(project_id, &video_path, &keep)?;
            reload_state(workspace, &video_path);
            workspace.video_capture.status = Some(format!(
                "Cache des captures vidé : {} frames supprimées, {} conservées, {} octets libérés.",
                summary.purged_count, summary.kept_commented_count, summary.bytes_reclaimed
            ));
        }
    }
    Ok(())
}

fn reload_state(workspace: &mut crate::editing_studio::Workspace, video_path: &std::path::Path) {
    if let Ok(summary) = list_project_video_captures(&workspace.project_id, video_path) {
        workspace.video_capture.frames = summary.frames;
        workspace.video_capture.total_cache_bytes = summary.total_cache_bytes;
        workspace.video_capture.selected_frame_index =
            (!workspace.video_capture.frames.is_empty()).then_some(0);
    }
}
