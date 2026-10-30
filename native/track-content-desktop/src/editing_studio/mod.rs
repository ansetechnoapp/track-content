//! Revue durable de rendus présentés par les agents ou ajoutés localement.

mod animation;
mod composition;
mod composition_store;
mod design;
mod media;
mod media_server;
mod player;
mod scene_detection;
mod store;
mod text_audio;
mod timeline_edit;
mod workspace;

pub use animation::{
    AnimationProperty, CompositionKeyframe, KeyframeInterpolation, MAX_COMPOSITION_KEYFRAMES,
    evaluate_property, frame_to_us, max_keyframe_frame, prune_keyframes_for_clip, us_to_frame,
};
pub use composition::{
    AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind,
    CompositionSequence, CompositionTrack, ImageClip, MAX_COMPOSITION_DURATION_US,
    MAX_COMPOSITION_TRACKS, TextAlignment, TextClip, VideoClip, composition_canvas_size,
    composition_frame_rate, import_composition_asset, parse_color, scale_video_time_us,
    validate_video_playback_rate,
};
pub use design::{
    DesignAnchor, DesignBoard, DesignComment, DesignCommentDraft, DesignCommentKind,
    DesignEventsPage, DesignFrame, DesignPlanRequest, DesignPresentRequest, DesignRevision,
    DesignScene, DesignStore, REQUIRED_DESIGN_FRAMES_PER_SCENE,
};
pub(crate) use media::extract_frame_png;
pub use media::{FrameIndex, FramePoint, MediaInfo, hash_file, inspect_media, present_media};
pub use player::{Player, PlayerEvent, PlayerMedia};
pub(crate) use scene_detection::detect_scene_change_times_in_range;
pub use store::{
    Comment, CommentDraft, CorrectionBatch, CorrectionResult, PresentRequest, Render, StudioStore,
    Version,
};
pub use text_audio::{
    AudioAnchor, AudioAnchorKind, AudioTreatment, BackgroundStyle, DuckingSettings, FrameStyle,
    GainPoint, OutlineStyle, PassageReviewState, ReviewIssue, ReviewRecord, ShadowStyle,
    TEXT_AUDIO_SCHEMA_VERSION, TextAccent, TextAnimation, TextAnimationKey, TextAnimationProperty,
    TextAnimationTarget, TextAudioEdit, TextAudioStudio, TextDecoration, TextDecorationKind,
    TextPassage, TextRecipe, TextRole, TextToken, TextTreatment, TimingSource,
};
pub use timeline_edit::TimelineEdit;
pub use workspace::TimelineDragMode;
pub use workspace::{
    CompositionEditorState, CorrectionReview, DesignAnchorTool, ReviewFilter, TimelineShareContext,
    TimelineShareSelection, TimelineShareSnapshot, TimelineShareTarget, Workspace,
    timeline_share_target_label,
};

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
