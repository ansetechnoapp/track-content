use std::{
    path::PathBuf,
    sync::atomic::AtomicBool,
};

use super::{StudioStore, Version};

pub mod composition_editor;
mod composition_render;
pub mod composition_silence;
mod creative_proposals;
mod design_composition_sync;
mod timeline_tools;
pub use composition_editor::{
    CompositionEditorState, PreparedRecapClip, RECAP_TRACK_NAME, TrackPasteTiming,
    import_recap_media,
};
pub(crate) use composition_editor::{Destination, apply_track_payload, capture_track};
pub use composition_render::CompositionRenderState;
pub use composition_render::CompositionRenderStatus;
pub use composition_silence::{
    SilenceAnalysisParams, SilenceAnalysisReview, detect_voice_pause_ends,
    run_clip_silence_analysis, validate_clip_silence_analysis, verify_clip_silence_source,
};
pub use design_composition_sync::sync_composition_with_design_board;
pub use timeline_tools::{
    TimelineShareContext, TimelineShareSnapshot, TimelineShareTarget, timeline_share_target_label,
};

#[derive(Default)]
pub struct Workspace {
    pub composition: CompositionEditorState,
    pub composition_render: CompositionRenderState,
    pub project_id: String,
    pub notice: Option<String>,
}

pub fn import_request_cancellable(
    project_id: String,
    render_id: Option<String>,
    name: Option<String>,
    expected_previous_version_id: Option<String>,
    path: PathBuf,
    cancelled: &AtomicBool,
) -> Result<Version, String> {
    let sha = super::media::hash_file_cancellable(&path, cancelled)?;
    import_hashed_request(project_id, render_id, name, expected_previous_version_id, path, sha, cancelled)
}

/// Même importation pour un fichier dont l'appelant connaît déjà l'empreinte ; elle est revérifiée.
pub fn import_hashed_request(
    project_id: String,
    render_id: Option<String>,
    name: Option<String>,
    expected_previous_version_id: Option<String>,
    path: PathBuf,
    sha: String,
    cancelled: &AtomicBool,
) -> Result<Version, String> {
    let request = super::PresentRequest {
        schema_version: super::SCHEMA_VERSION,
        request_id: uuid::Uuid::new_v4().to_string(),
        project_id,
        render_id,
        name,
        expected_previous_version_id,
        artifact_id: None,
        path: Some(path),
        sha256: sha,
        origin: "user".into(),
        agent_id: None,
        correction_batch_id: None,
    };
    let mut store = StudioStore::open()?;
    super::media::present_media_cancellable(&mut store, &request, "user", cancelled)
}
