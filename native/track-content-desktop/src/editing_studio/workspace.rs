use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool, mpsc::Receiver},
    time::{Duration, Instant},
};

use super::{
    Comment, CommentDraft, FrameIndex, MediaInfo, Player, ReferencePlayersState, Render,
    StudioStore, Version,
};
use eframe::egui;

mod comment_composer;
mod composition_editor;
mod composition_render;
mod composition_silence;
mod composition_speech;
mod creative_proposals;
mod design_composition_sync;
mod design_review;
mod playback;
mod render_review;
mod timeline_tools;
mod work_area;
mod workers;
pub use composition_editor::{
    CompositionEditorState, PreparedRecapClip, RECAP_TRACK_NAME, RecapClipReceipt,
    TimelineDragMode, TrackContentRole, TrackPasteTiming, TrackTransferMode, TrackTransferTarget,
    import_recap_media, track_content_role,
};
pub(crate) use composition_editor::{
    Destination, apply_track_payload, capture_track, read_image_preview_scaled,
};
pub use composition_render::CompositionPreviewAsset;
pub use composition_render::CompositionRenderState;
pub use composition_render::CompositionRenderStatus;
pub use composition_silence::CompositionSilenceState;
pub(crate) use composition_silence::{
    SilenceAnalysisParams, SilenceAnalysisReview, detect_voice_pause_ends,
    run_clip_silence_analysis, validate_clip_silence_analysis, verify_clip_silence_source,
};
pub use composition_speech::{CompositionSpeechJobState, CompositionSpeechState};
pub use creative_proposals::AppliedProposal;
use design_composition_sync::DesignCompositionSyncState;
pub use design_composition_sync::sync_composition_with_design_board;
pub use design_review::{DesignAnchorTool, DesignUiState};
pub use timeline_tools::{
    TimelineShareContext, TimelineShareSnapshot, TimelineShareTarget, timeline_share_target_label,
};
pub use work_area::{WorkAreaRange, snap_time_to_timeline};

pub struct Workspace {
    pub player: Player,
    pub reference_players: ReferencePlayersState,
    pub design: DesignUiState,
    pub composition: CompositionEditorState,
    pub composition_render: CompositionRenderState,
    pub composition_speech: CompositionSpeechState,
    pub composition_silence: CompositionSilenceState,
    design_composition_sync: DesignCompositionSyncState,
    pub video_capture: super::video_capture::VideoCaptureState,
    pub project_id: String,
    project_generation: u64,
    inactive_project_cache: Option<ProjectReviewCache>,
    pub render_id: String,
    pub version_id: String,
    pub renders: Vec<Render>,
    renders_loaded_project_id: String,
    pub versions: Vec<Version>,
    pub comments: Vec<Comment>,
    pub frame_index: Option<FrameIndex>,
    pub media_info: Option<MediaInfo>,
    pub current_time_seconds: f64,
    pub current_frame_index: u64,
    pub time_entry: String,
    pub editing_time_entry: bool,
    pub is_playing: bool,
    pub composition_preview_active: bool,
    pub subrender_preview: Option<CompositionPreviewAsset>,
    pub subrender_preview_pending: bool,
    pub volume: f32,
    pub muted: bool,
    pub timeline_zoom: f32,
    pub timeline_start_seconds: f64,
    pub timeline_height_override: Option<f32>,
    pub composition_media_width_override: Option<f32>,
    pub composition_inspector_width_override: Option<f32>,
    pub refresh_at: Instant,
    pub refresh_error: Option<String>,
    review_read_errors: std::collections::BTreeMap<ReviewReadKind, String>,
    pub notice: Option<String>,
    pub composing: bool,
    pub draft_text: String,
    pub draft_anchor: Option<PreparedProof>,
    draft_target_point: Option<super::media::FramePoint>,
    pub proof_loading: bool,
    pub draft_dirty: bool,
    pub draft_save_error: Option<String>,
    draft_revision: u64,
    draft_saving_revision: Option<u64>,
    pub draft_save_at: Option<Instant>,
    pub editing_comment: Option<(String, u64, String)>,
    pub history_comment_id: Option<String>,
    pub selected_comment_id: Option<String>,
    pub filter: ReviewFilter,
    pub instruction_general: String,
    pub batch_dialog_open: bool,
    pub import_dialog_open: bool,
    pub import_path: Option<PathBuf>,
    pub import_target_new: bool,
    pub import_render_id: String,
    pub import_render_name: String,
    pub import_feedback: Option<String>,
    import_picker_rx: Option<Receiver<render_review::ImportFilePickerMessage>>,
    import_picker_generation: u64,
    import_picker_error: Option<String>,
    pub info_dialog_version: Option<String>,
    pub correction_review: Option<CorrectionReview>,
    pub pending_seek_after_load: Option<(String, f64)>,
    pub preview_textures: std::collections::HashMap<String, egui::TextureHandle>,
    pub preview_errors: std::collections::HashMap<String, String>,
    pub thumbnail_paths: std::collections::HashMap<String, String>,
    pub thumbnail_queue: std::collections::VecDeque<Version>,
    pub thumbnail_attempted: std::collections::HashSet<String>,
    comment_preview_queue: std::collections::VecDeque<(String, String)>,
    comment_preview_attempted: std::collections::HashSet<String>,
    comment_preview_rx: Option<Receiver<CommentPreviewResult>>,
    index_rx: Option<Receiver<IndexResult>>,
    index_cancel: Option<Arc<AtomicBool>>,
    index_generation: u64,
    proof_rx: Option<Receiver<ProofResult>>,
    thumbnail_rx: Option<Receiver<ThumbnailResult>>,
    #[allow(clippy::type_complexity)]
    pub import_rx: Option<Receiver<(String, u64, Result<Version, String>)>>,
    pub import_cancel: Option<Arc<AtomicBool>>,
    pub import_generation: u64,
    pub import_context: Option<(String, u64)>,
    export_rx: Option<Receiver<render_review::VersionExportMessage>>,
    export_generation: u64,
    export_retry_version: Option<(String, u64, Version)>,
    render_mutation_rx: Option<Receiver<render_review::RenderMutationResult>>,
    render_mutation_generation: u64,
    render_mutation_request: Option<render_review::RenderMutationRequest>,
    render_mutation_error: Option<String>,
    pub draft_save_rx: Option<Receiver<Result<(), String>>>,
    draft_cancel_rx: Option<Receiver<Result<(), String>>>,
    draft_cancel_key: Option<(String, String)>,
    cancelled_draft_key: Option<(String, String)>,
    pub player_dimensions: Option<(u32, u32)>,
    pub player_error: Option<String>,
    pub last_event_id: i64,
    pub event_poll_at: Instant,
    render_read_rx: Option<Receiver<ProjectReadResult<Vec<Render>>>>,
    render_read_generation: u64,
    version_read_rx: Option<Receiver<SelectionReadResult<Vec<Version>>>>,
    version_read_key: Option<(String, String)>,
    version_read_generation: u64,
    comments_read_rx: Option<Receiver<SelectionReadResult<Vec<Comment>>>>,
    comments_read_key: Option<(String, String)>,
    comments_read_generation: u64,
    draft_read_rx: Option<Receiver<SelectionReadResult<Option<CommentDraft>>>>,
    draft_read_key: Option<(String, String)>,
    draft_read_generation: u64,
    event_read_rx: Option<Receiver<ProjectReadResult<i64>>>,
    event_read_generation: u64,
    correction_read_rx: Option<Receiver<CorrectionReadResult>>,
    correction_read_key: Option<(String, String)>,
    correction_selection_key: Option<(String, String)>,
    correction_read_generation: u64,
    pub loading_version_id: Option<String>,
    pub loading_project_id: Option<String>,
    pub indexed_version_id: Option<String>,
    pub draft_loaded_key: Option<(String, String)>,
    pub pending_proof_frame_index: Option<u64>,
    pub export_status: Option<String>,
    history_read_rx: Option<Receiver<render_review::CommentHistoryMessage>>,
    history_read_generation: u64,
    history_read_key: Option<(String, String)>,
    history_revisions: Vec<(u64, String, i64)>,
    history_read_error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewFilter {
    All,
    NeedsCorrection,
    InProgress,
    ToVerify,
    Resolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ReviewReadKind {
    Renders,
    Versions,
    Comments,
    Draft,
    EventCursor,
    Correction,
}

#[derive(Clone, Debug)]
pub struct PreparedProof {
    pub version_id: String,
    pub point: super::media::FramePoint,
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub struct CorrectionReview {
    pub source_version_id: String,
    pub comment_id: String,
    pub source_comment: Comment,
}

struct IndexResult {
    version_id: String,
    generation: u64,
    result: Result<(MediaInfo, FrameIndex), String>,
}
struct ProofResult {
    version_id: String,
    point: super::media::FramePoint,
    result: Result<(PathBuf, String), String>,
}
struct ThumbnailResult {
    version_id: String,
    result: Result<(PathBuf, egui::ColorImage), String>,
}
struct CommentPreviewResult {
    path: String,
    result: Result<egui::ColorImage, String>,
}

struct ProjectReviewCache {
    project_id: String,
    reference_players: ReferencePlayersState,
    renders: Vec<Render>,
    render_id: String,
    versions: Vec<Version>,
    version_id: String,
    comments: Vec<Comment>,
    frame_index: Option<FrameIndex>,
    media_info: Option<MediaInfo>,
    preview_textures: std::collections::HashMap<String, egui::TextureHandle>,
    preview_errors: std::collections::HashMap<String, String>,
    thumbnail_paths: std::collections::HashMap<String, String>,
    thumbnail_attempted: std::collections::HashSet<String>,
    comment_preview_attempted: std::collections::HashSet<String>,
}

fn limit_workspace_texture_cache(
    textures: &mut std::collections::HashMap<String, egui::TextureHandle>,
    max_bytes: usize,
    preferred: Option<&str>,
) {
    let mut entries = std::mem::take(textures).into_iter().collect::<Vec<_>>();
    entries.sort_by_key(|(key, texture)| {
        let [width, height] = texture.size();
        let estimated_bytes = width.saturating_mul(height).saturating_mul(4);
        (
            preferred.is_none_or(|preferred| preferred != key.as_str()),
            estimated_bytes,
        )
    });

    let mut used_bytes = 0usize;
    for (key, texture) in entries {
        let [width, height] = texture.size();
        let estimated_bytes = width.saturating_mul(height).saturating_mul(4);
        if estimated_bytes <= max_bytes.saturating_sub(used_bytes) {
            used_bytes = used_bytes.saturating_add(estimated_bytes);
            textures.insert(key, texture);
        }
    }
}

struct ProjectReadResult<T> {
    project_id: String,
    generation: u64,
    result: Result<T, String>,
}

struct SelectionReadResult<T> {
    project_id: String,
    selection_id: String,
    generation: u64,
    result: Result<T, String>,
}

struct CorrectionReadResult {
    project_id: String,
    comment_id: String,
    generation: u64,
    result: Result<Comment, String>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            player: Player::default(),
            reference_players: ReferencePlayersState::default(),
            design: DesignUiState::default(),
            composition: CompositionEditorState::default(),
            composition_render: CompositionRenderState::default(),
            composition_speech: CompositionSpeechState::default(),
            composition_silence: CompositionSilenceState::default(),
            design_composition_sync: DesignCompositionSyncState::default(),
            video_capture: super::video_capture::VideoCaptureState::default(),
            project_id: String::new(),
            project_generation: 0,
            inactive_project_cache: None,
            render_id: String::new(),
            version_id: String::new(),
            renders: Vec::new(),
            renders_loaded_project_id: String::new(),
            versions: Vec::new(),
            comments: Vec::new(),
            frame_index: None,
            media_info: None,
            current_time_seconds: 0.0,
            current_frame_index: 0,
            time_entry: "00:00.000".into(),
            editing_time_entry: false,
            is_playing: false,
            composition_preview_active: false,
            subrender_preview: None,
            subrender_preview_pending: false,
            volume: 0.8,
            muted: false,
            timeline_zoom: 1.0,
            timeline_start_seconds: 0.0,
            timeline_height_override: None,
            composition_media_width_override: None,
            composition_inspector_width_override: None,
            refresh_at: Instant::now(),
            refresh_error: None,
            review_read_errors: std::collections::BTreeMap::new(),
            notice: None,
            composing: false,
            draft_text: String::new(),
            draft_anchor: None,
            draft_target_point: None,
            proof_loading: false,
            draft_dirty: false,
            draft_save_error: None,
            draft_revision: 0,
            draft_saving_revision: None,
            draft_save_at: None,
            editing_comment: None,
            history_comment_id: None,
            selected_comment_id: None,
            filter: ReviewFilter::All,
            instruction_general: String::new(),
            batch_dialog_open: false,
            import_dialog_open: false,
            import_path: None,
            import_target_new: true,
            import_render_id: String::new(),
            import_render_name: String::new(),
            import_feedback: None,
            import_picker_rx: None,
            import_picker_generation: 0,
            import_picker_error: None,
            info_dialog_version: None,
            correction_review: None,
            pending_seek_after_load: None,
            preview_textures: std::collections::HashMap::new(),
            preview_errors: std::collections::HashMap::new(),
            thumbnail_paths: std::collections::HashMap::new(),
            thumbnail_queue: std::collections::VecDeque::new(),
            thumbnail_attempted: std::collections::HashSet::new(),
            comment_preview_queue: std::collections::VecDeque::new(),
            comment_preview_attempted: std::collections::HashSet::new(),
            comment_preview_rx: None,
            index_rx: None,
            index_cancel: None,
            index_generation: 0,
            proof_rx: None,
            thumbnail_rx: None,
            import_rx: None,
            import_cancel: None,
            import_generation: 0,
            import_context: None,
            export_rx: None,
            export_generation: 0,
            export_retry_version: None,
            render_mutation_rx: None,
            render_mutation_generation: 0,
            render_mutation_request: None,
            render_mutation_error: None,
            draft_save_rx: None,
            draft_cancel_rx: None,
            draft_cancel_key: None,
            cancelled_draft_key: None,
            player_dimensions: None,
            player_error: None,
            last_event_id: 0,
            event_poll_at: Instant::now(),
            render_read_rx: None,
            render_read_generation: 0,
            version_read_rx: None,
            version_read_key: None,
            version_read_generation: 0,
            comments_read_rx: None,
            comments_read_key: None,
            comments_read_generation: 0,
            draft_read_rx: None,
            draft_read_key: None,
            draft_read_generation: 0,
            event_read_rx: None,
            event_read_generation: 0,
            correction_read_rx: None,
            correction_read_key: None,
            correction_selection_key: None,
            correction_read_generation: 0,
            loading_version_id: None,
            loading_project_id: None,
            indexed_version_id: None,
            draft_loaded_key: None,
            pending_proof_frame_index: None,
            export_status: None,
            history_read_rx: None,
            history_read_generation: 0,
            history_read_key: None,
            history_revisions: Vec::new(),
            history_read_error: None,
        }
    }
}

impl Workspace {
    pub fn stop_subrender_preview(&mut self) {
        if self.subrender_preview_pending {
            self.cancel_composition_render();
        }
        self.subrender_preview_pending = false;
        if self.subrender_preview.take().is_some() {
            let _ = self.player.command("pause", None);
            self.is_playing = false;
        }
    }

    pub fn reader_error(&self) -> Option<&str> {
        self.player.error().or(self.player_error.as_deref())
    }

    pub fn renders_loaded_for(&self, project_id: &str) -> bool {
        !project_id.trim().is_empty() && self.renders_loaded_project_id == project_id
    }

    pub fn render_list_loading(&self) -> bool {
        self.render_read_rx.is_some()
    }

    pub fn render_list_failed(&self) -> bool {
        self.review_read_errors
            .contains_key(&ReviewReadKind::Renders)
            || self.refresh_error.is_some()
    }

    pub fn mark_draft_changed(&mut self) {
        self.draft_revision = self.draft_revision.wrapping_add(1);
        self.draft_dirty = true;
        if self.draft_save_error.take().is_some() {
            self.notice = None;
        }
        self.draft_save_at = Some(Instant::now() + Duration::from_millis(450));
    }

    pub fn use_project(&mut self, project_id: &str) -> bool {
        if self.project_id == project_id {
            return true;
        }
        if let Err(error) = self.prepare_project_change(project_id) {
            self.notice = Some(error);
            return false;
        }
        self.stop_subrender_preview();
        self.commit_project_change(project_id);
        true
    }

    pub fn prepare_project_change(&mut self, project_id: &str) -> Result<(), String> {
        if self.project_id == project_id {
            return Ok(());
        }
        self.reference_players.pause_all_slots();
        self.reference_players
            .restore_montage_mute_override(&mut self.player);
        if self.render_mutation_request.is_some() || self.design_mutation_locked() {
            return Err(
                "Une écriture Studio attend sa confirmation; reprends-la ou abandonne-la avant de changer de projet.".into(),
            );
        }
        self.composition.prepare_project_change()?;
        if let Err(error) = self.persist_design_draft_now_checked() {
            return Err(self.project_change_persistence_error(error, true));
        }
        if let Err(error) = self.persist_composer_before_navigation() {
            return Err(self.project_change_persistence_error(error, false));
        }
        Ok(())
    }

    fn project_change_persistence_error(&self, cause: String, design: bool) -> String {
        let (owner, save_error, pending, scheduled) = if design {
            (
                "de conception",
                self.design.draft_save_error.as_deref(),
                self.design_draft_save_pending(),
                self.design.draft_save_at.is_some()
                    && self.design.draft_dirty
                    && !self.design.selected_revision_id.is_empty(),
            )
        } else {
            (
                "de commentaire",
                self.draft_save_error.as_deref(),
                self.draft_save_rx.is_some(),
                self.draft_save_at.is_some()
                    && self.draft_dirty
                    && self.comment_draft_for_current_state().is_some(),
            )
        };
        if let Some(error) = save_error {
            format!(
                "La sauvegarde Studio du brouillon {owner} a échoué : {error}. Le texte est conservé; reprends l’enregistrement dans son panneau, puis rechoisis le projet après confirmation."
            )
        } else if pending {
            format!(
                "La sauvegarde Studio du brouillon {owner} est en cours; le projet courant reste actif. Rechoisis le projet après confirmation."
            )
        } else if scheduled {
            format!(
                "La sauvegarde Studio du brouillon {owner} a été lancée; le projet courant reste actif. Rechoisis le projet après confirmation."
            )
        } else {
            cause
        }
    }

    fn take_project_review_cache(&mut self) -> Option<ProjectReviewCache> {
        if self.project_id.is_empty()
            || (self.renders.is_empty()
                && self.versions.is_empty()
                && self.comments.is_empty()
                && self.preview_textures.is_empty()
                && self.frame_index.is_none()
                && !self.reference_players.has_cached_state())
        {
            return None;
        }

        let preferred_preview = self.thumbnail_paths.get(&self.version_id).cloned();
        let mut preview_textures = std::mem::take(&mut self.preview_textures);
        limit_workspace_texture_cache(
            &mut preview_textures,
            48 * 1024 * 1024,
            preferred_preview.as_deref(),
        );
        let preview_errors = std::mem::take(&mut self.preview_errors);
        let thumbnail_paths = std::mem::take(&mut self.thumbnail_paths);
        let mut thumbnail_attempted = std::mem::take(&mut self.thumbnail_attempted);
        thumbnail_attempted.retain(|version_id| thumbnail_paths.contains_key(version_id));
        let mut comment_preview_attempted = std::mem::take(&mut self.comment_preview_attempted);
        comment_preview_attempted.retain(|path| {
            preview_textures.contains_key(path) || preview_errors.contains_key(path)
        });

        Some(ProjectReviewCache {
            project_id: self.project_id.clone(),
            reference_players: std::mem::take(&mut self.reference_players),
            renders: std::mem::take(&mut self.renders),
            render_id: std::mem::take(&mut self.render_id),
            versions: std::mem::take(&mut self.versions),
            version_id: std::mem::take(&mut self.version_id),
            comments: std::mem::take(&mut self.comments),
            frame_index: self.frame_index.take(),
            media_info: self.media_info.take(),
            preview_textures,
            preview_errors,
            thumbnail_paths,
            thumbnail_attempted,
            comment_preview_attempted,
        })
    }

    fn restore_project_review_cache(&mut self, cache: ProjectReviewCache) {
        debug_assert_eq!(cache.project_id, self.project_id);
        self.reference_players = cache.reference_players;
        self.renders = cache.renders;
        self.renders_loaded_project_id = cache.project_id;
        self.render_id = cache.render_id;
        self.versions = cache.versions;
        self.version_id = cache.version_id;
        self.comments = cache.comments;
        self.frame_index = cache.frame_index;
        self.media_info = cache.media_info;
        self.indexed_version_id = None;
        self.preview_textures = cache.preview_textures;
        self.preview_errors = cache.preview_errors;
        self.thumbnail_paths = cache.thumbnail_paths;
        self.thumbnail_attempted = cache.thumbnail_attempted;
        self.comment_preview_attempted = cache.comment_preview_attempted;
    }

    pub fn commit_project_change(&mut self, project_id: &str) {
        if self.project_id == project_id {
            return;
        }
        if let Some(cancelled) = &self.import_cancel {
            cancelled.store(true, std::sync::atomic::Ordering::Release);
        }
        self.import_generation = self.import_generation.saturating_add(1);
        self.import_context = None;
        self.import_dialog_open = false;
        self.invalidate_review_reads();
        let outgoing_review_cache = self.take_project_review_cache();
        let previous_review_cache = self.inactive_project_cache.take();
        let (restored_review_cache, previous_review_cache) = match previous_review_cache {
            Some(cache) if cache.project_id == project_id => (Some(cache), None),
            cache => (None, cache),
        };
        self.inactive_project_cache = outgoing_review_cache.or(previous_review_cache);

        let outgoing_design_cache = self.design.take_project_cache(&self.project_id);
        let previous_design_cache = self.design.inactive_project_cache.take();
        let (restored_design_cache, previous_design_cache) = match previous_design_cache {
            Some(cache) if cache.project_id == project_id => (Some(cache), None),
            cache => (None, cache),
        };

        self.cancel_composition_render();
        self.composition_speech.reset();
        self.composition_silence.reset();
        self.project_generation = self.project_generation.wrapping_add(1);
        self.render_mutation_rx = None;
        self.render_mutation_request = None;
        self.render_mutation_error = None;
        self.project_id = project_id.to_owned();
        self.reference_players = ReferencePlayersState::new(project_id);
        self.design = DesignUiState::default();
        self.design.inactive_project_cache = outgoing_design_cache.or(previous_design_cache);
        self.composition.switch_project(project_id);
        self.render_id.clear();
        self.version_id.clear();
        self.current_time_seconds = 0.0;
        self.current_frame_index = 0;
        self.time_entry = "00:00.000".into();
        self.editing_time_entry = false;
        self.is_playing = false;
        self.player_dimensions = None;
        self.player_error = None;
        self.pending_seek_after_load = None;
        self.renders.clear();
        self.renders_loaded_project_id.clear();
        self.versions.clear();
        self.comments.clear();
        self.frame_index = None;
        self.media_info = None;
        self.composing = false;
        self.draft_text.clear();
        self.draft_anchor = None;
        self.draft_target_point = None;
        self.draft_dirty = false;
        self.draft_save_error = None;
        self.correction_review = None;
        self.draft_loaded_key = None;
        self.refresh_error = None;
        self.review_read_errors.clear();
        self.refresh_at = Instant::now() - Duration::from_secs(5);
        self.selected_comment_id = None;
        self.history_comment_id = None;
        self.editing_comment = None;
        self.preview_textures.clear();
        self.preview_errors.clear();
        self.comment_preview_queue.clear();
        self.comment_preview_attempted.clear();
        self.comment_preview_rx = None;
        self.thumbnail_paths.clear();
        self.thumbnail_queue.clear();
        self.thumbnail_attempted.clear();
        self.loading_project_id = None;
        self.loading_version_id = None;
        self.indexed_version_id = None;
        self.index_rx = None;
        self.frame_index = None;
        self.media_info = None;
        self.pending_proof_frame_index = None;
        self.proof_loading = false;
        self.proof_rx = None;
        self.thumbnail_rx = None;

        if let Some(cache) = restored_review_cache {
            self.restore_project_review_cache(cache);
            self.refresh_selected_render();
            self.refresh_version();
        }
        if let Some(cache) = restored_design_cache {
            self.design.restore_project_cache(cache);
        }
    }
}

#[cfg(test)]
mod draft_save_tests {
    use super::*;

    #[test]
    fn completing_an_older_draft_save_keeps_newer_edits_dirty() {
        let mut workspace = Workspace::default();
        workspace.draft_dirty = true;
        workspace.draft_revision = 2;
        workspace.draft_saving_revision = Some(1);
        workspace.draft_save_at = Some(Instant::now());

        workspace.complete_draft_save();

        assert!(workspace.draft_dirty);
        assert!(workspace.draft_save_at.is_some());
    }

    #[test]
    fn import_result_requires_exact_project_and_generation() {
        assert!(import_result_is_current("project-a", 8, "project-a", 8));
        assert!(!import_result_is_current("project-a", 9, "project-a", 8));
        assert!(!import_result_is_current("project-a", 8, "project-b", 8));
    }

    #[test]
    fn changing_projects_clears_the_previous_reader_state() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.current_time_seconds = 12.5;
        workspace.current_frame_index = 375;
        workspace.time_entry = "00:12.500".into();
        workspace.is_playing = true;
        workspace.player_dimensions = Some((1920, 1080));
        workspace.player_error = Some("ancienne erreur".into());
        workspace.pending_seek_after_load = Some(("old-version".into(), 12.5));

        assert!(workspace.use_project("project-two"));

        assert_eq!(workspace.current_time_seconds, 0.0);
        assert_eq!(workspace.current_frame_index, 0);
        assert_eq!(workspace.time_entry, "00:00.000");
        assert!(!workspace.is_playing);
        assert_eq!(workspace.player_dimensions, None);
        assert_eq!(workspace.player_error, None);
        assert_eq!(workspace.pending_seek_after_load, None);
    }

    #[test]
    fn reader_error_reports_the_worker_error_and_disappears_once_cleared() {
        let mut workspace = Workspace::default();
        assert_eq!(workspace.reader_error(), None);

        workspace.player_error =
            Some("Le lecteur n’a pas pu décoder cette version (code 4).".into());
        assert_eq!(
            workspace.reader_error(),
            Some("Le lecteur n’a pas pu décoder cette version (code 4).")
        );

        workspace.player_error = None;
        assert_eq!(workspace.reader_error(), None);
    }

    #[test]
    fn project_change_preparation_keeps_the_current_identity_until_commit() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();

        workspace.prepare_project_change("project-two").unwrap();
        assert_eq!(workspace.project_id, "project-one");

        workspace.commit_project_change("project-two");
        assert_eq!(workspace.project_id, "project-two");
    }

    #[test]
    fn project_change_preserves_unpersistable_design_draft_and_reports_why() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.design.draft_text = "Conserver ce commentaire".into();
        workspace.design.draft_dirty = true;

        let error = workspace
            .prepare_project_change("project-two")
            .expect_err("a draft without a revision cannot be persisted");

        assert!(error.contains("n’a pas encore de révision cible"));
        assert_eq!(workspace.project_id, "project-one");
        assert_eq!(workspace.design.draft_text, "Conserver ce commentaire");
        assert!(workspace.design.draft_dirty);
    }

    #[test]
    fn project_change_starts_design_draft_save_and_requires_explicit_reselection() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.design.selected_revision_id = "revision-one".into();
        workspace.design.draft_text = "Conserver ce commentaire".into();
        workspace.design.draft_dirty = true;

        let error = workspace
            .prepare_project_change("project-two")
            .expect_err("project change must wait for the asynchronous draft save");

        assert!(error.contains("sauvegarde Studio"));
        assert!(error.contains("Rechoisis le projet après confirmation"));
        assert!(workspace.design.draft_save_at.is_some());
        assert_eq!(workspace.project_id, "project-one");
        assert_eq!(workspace.design.draft_text, "Conserver ce commentaire");
    }

    #[test]
    fn failed_design_draft_save_stays_dirty_without_automatic_retry() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.design.selected_revision_id = "revision-one".into();
        workspace.design.draft_text = "Conserver ce commentaire".into();
        workspace.design.draft_dirty = true;
        workspace.design.draft_save_error = Some("base indisponible".into());

        let error = workspace
            .prepare_project_change("project-two")
            .expect_err("failed persistence must hold the current project");

        assert!(error.contains("a échoué"));
        assert!(error.contains("reprends l’enregistrement"));
        assert_eq!(workspace.design.draft_save_at, None);
        assert_eq!(workspace.project_id, "project-one");
        assert_eq!(workspace.design.draft_text, "Conserver ce commentaire");
        assert!(workspace.design.draft_dirty);
    }

    #[test]
    fn retrying_failed_composer_draft_save_clears_error_and_schedules_only_on_request() {
        let mut workspace = Workspace::default();
        workspace.composing = true;
        workspace.draft_dirty = true;
        workspace.draft_text = "Conserver ce commentaire".into();
        workspace.draft_save_error = Some("base indisponible".into());

        workspace.retry_comment_draft_save();

        assert!(workspace.draft_save_error.is_none());
        assert!(workspace.draft_save_at.is_some());
        assert!(workspace.draft_dirty);
    }

    #[test]
    fn failed_composer_draft_save_holds_navigation_without_automatic_retry() {
        let mut workspace = Workspace::default();
        workspace.composing = true;
        workspace.draft_dirty = true;
        workspace.draft_text = "Conserver ce commentaire".into();
        workspace.draft_save_error = Some("base indisponible".into());

        let error = workspace
            .persist_composer_before_navigation()
            .expect_err("a failed draft save must require an explicit retry");

        assert!(error.contains("a échoué"));
        assert!(error.contains("panneau Commentaires"));
        assert_eq!(workspace.draft_save_at, None);
        assert!(workspace.draft_dirty);
        assert_eq!(workspace.draft_text, "Conserver ce commentaire");
    }

    #[test]
    fn retrying_failed_design_draft_save_clears_error_and_preserves_text() {
        let mut workspace = Workspace::default();
        workspace.design.selected_revision_id = "revision-one".into();
        workspace.design.draft_text = "Conserver ce commentaire".into();
        workspace.design.draft_dirty = true;
        workspace.design.draft_save_error = Some("base indisponible".into());

        workspace.retry_design_draft_save();

        assert!(workspace.design.draft_save_error.is_none());
        assert!(workspace.design.draft_save_at.is_some());
        assert_eq!(workspace.design.draft_text, "Conserver ce commentaire");
        assert!(workspace.design.draft_dirty);
    }

    #[test]
    fn selecting_a_revision_binds_an_unanchored_design_draft_without_clearing_it() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.design.draft_text = "Commentaire à conserver".into();
        workspace.design.draft_dirty = true;

        workspace.select_design_revision("revision-one");

        assert_eq!(workspace.design.selected_revision_id, "revision-one");
        assert_eq!(workspace.design.draft_text, "Commentaire à conserver");
        assert!(workspace.design.draft_dirty);
    }

    #[test]
    fn empty_unanchored_design_draft_does_not_block_project_change() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.design.draft_dirty = true;

        workspace.prepare_project_change("project-two").unwrap();

        assert_eq!(workspace.project_id, "project-one");
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        self.cancel_composition_render();
        self.composition_speech.reset();
        self.composition_silence.reset();
        self.flush_design_draft_on_shutdown();
        self.flush_composer_draft_on_shutdown();
    }
}

#[cfg(test)]
mod proof_preview_tests {
    use super::workers::decode_proof_preview;
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
    use sha2::{Digest, Sha256};
    use std::io::Cursor;

    #[test]
    fn proof_preview_checks_its_hash_and_decodes_on_the_worker_shape() {
        let source = RgbaImage::from_pixel(640, 360, Rgba([24, 48, 72, 255]));
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(source)
            .write_to(&mut output, ImageFormat::Png)
            .unwrap();
        let png = output.into_inner();
        let sha256 = format!("{:x}", Sha256::digest(&png));

        let preview = decode_proof_preview(&png, &sha256).unwrap();

        assert_eq!(preview.size, [320, 180]);
        assert!(decode_proof_preview(&png, &"0".repeat(64)).is_err());
    }
}

fn format_timestamp(seconds: f64) -> String {
    let milliseconds = (seconds.max(0.0) * 1_000.0).round() as u64;
    let whole_seconds = milliseconds / 1_000;
    let millis = milliseconds % 1_000;
    if whole_seconds >= 3_600 {
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            whole_seconds / 3_600,
            (whole_seconds / 60) % 60,
            whole_seconds % 60,
            millis
        )
    } else {
        format!(
            "{:02}:{:02}.{:03}",
            whole_seconds / 60,
            whole_seconds % 60,
            millis
        )
    }
}

pub fn import_request(
    project_id: String,
    render_id: Option<String>,
    name: Option<String>,
    expected_previous_version_id: Option<String>,
    path: PathBuf,
) -> Result<Version, String> {
    let cancelled = AtomicBool::new(false);
    import_request_cancellable(
        project_id,
        render_id,
        name,
        expected_previous_version_id,
        path,
        &cancelled,
    )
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

pub fn import_result_is_current(
    current_project_id: &str,
    current_generation: u64,
    reply_project_id: &str,
    reply_generation: u64,
) -> bool {
    current_project_id == reply_project_id && current_generation == reply_generation
}
