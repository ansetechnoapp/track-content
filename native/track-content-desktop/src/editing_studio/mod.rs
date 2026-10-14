//! Revue durable de rendus présentés par les agents ou ajoutés localement.

mod design;
mod media;
mod media_server;
mod player;
mod store;
mod workspace;

pub use design::{
    DesignAnchor, DesignBoard, DesignComment, DesignCommentDraft, DesignCommentKind,
    DesignEventsPage, DesignFrame, DesignPlanRequest, DesignPresentRequest, DesignRevision,
    DesignScene, DesignStore,
};
pub use media::{FrameIndex, MediaInfo, hash_file, inspect_media, present_media};
pub use player::{Player, PlayerEvent};
pub use store::{
    Comment, CommentDraft, CorrectionBatch, CorrectionResult, PresentRequest, Render, StudioStore,
    Version,
};
pub use workspace::{CorrectionReview, DesignAnchorTool, ReviewFilter, Workspace};

pub fn import_request(
    project_id: String,
    render_id: Option<String>,
    name: Option<String>,
    expected_previous_version_id: Option<String>,
    path: std::path::PathBuf,
) -> Result<Version, String> {
    workspace::import_request(
        project_id,
        render_id,
        name,
        expected_previous_version_id,
        path,
    )
}

pub const SCHEMA_VERSION: u32 = 1;
pub const CLAIM_LEASE_MS: i64 = 15 * 60 * 1000;
