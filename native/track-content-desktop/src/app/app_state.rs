//! Application construction, project selection, and durable workspace state.

use super::{
    Arc, ArtifactJobs, ArtifactRecord, BTreeMap, BTreeSet, BrowserSurface,
    Database, DossierImportMessage, Instant, NativeProjectSummary, OperationRecord, PathBuf,
    ProjectRegistrySyncUiState, Receiver, RecipeManifest, RunPlan, RunSummary, Screen,
    TrackContentApp, VOICE_TTS_DEFAULT_VOICE, Value, VideoPreviewPlayer, WorkspaceTab,
    audacity_comparison_ui, catalog, egui,
    voice_tts_default_settings,
};

pub(super) struct ShellUiState {
    pub(super) recipes: Vec<RecipeManifest>,
    pub(super) selected_recipe: usize,
    pub(super) production_stage: usize,
    pub(super) screen: Screen,
    pub(super) browser_surface: BrowserSurface,
    pub(super) last_native_screen: Screen,
    pub(super) browser_return_tab: Option<WorkspaceTab>,
    pub(super) ui_density: crate::ui_theme::Density,
    pub(super) ui_appearance: crate::ui_theme::Appearance,
    pub(super) browser_restore_tabs: bool,
    pub(super) settings_feedback: Option<String>,
    pub(super) settings_io: super::workspace_screens_ui::SettingsIoState,
    pub(super) layout_feedback: Option<Result<String, String>>,
    pub(super) layout_preferences: crate::layout::LayoutPreferences,
    pub(super) layout_preferences_dirty: bool,
    pub(super) layout_save_attempts: u8,
    pub(super) layout_save_retry_at: Option<Instant>,
    pub(super) layout_save_rx: Option<(u64, Receiver<Result<(), String>>)>,
    pub(super) layout_save_generation: u64,
    pub(super) active_context_signature: Option<String>,
    pub(super) context_notification_started_at: Option<Instant>,
    pub(super) context_notification_until: Option<Instant>,
    pub(super) context_notification_text: String,
    pub(super) context_popover_pinned: bool,
    pub(super) context_hover_suppressed: bool,
    pub(super) context_hover_until: Option<Instant>,
    pub(super) context_popup_rect: Option<egui::Rect>,
    pub(super) primary_section_popup_open: bool,
    pub(super) active_project_selector_popup_open: bool,
    pub(super) project_panel_open: bool,
    #[cfg(windows)]
    pub(super) project_panel_interaction: super::project_selector_ui::ProjectPanelInteraction,
    // Edge tracking for the responsive project dock; this is intentionally transient.
    pub(super) editing_studio_compact_layout: bool,
    // The project dock starts closed on the editing surface to preserve canvas width.
    pub(super) editing_studio_project_dock_initialized: bool,
    pub(super) project_selector_search_query: String,
    pub(super) project_selector_popup_was_open: bool,
    pub(super) open_tabs: Vec<WorkspaceTab>,
    pub(super) active_tab_index: usize,
    pub(super) selected_tool_id: String,
    pub(super) selected_reference_id: String,
    pub(super) module_search: String,
    pub(super) module_action_id: String,
    pub(super) project_id: String,
    pub(super) draft_id: String,
    pub(super) project_title: String,
    pub(super) brief: String,
    pub(super) input_values: BTreeMap<String, String>,
    pub(super) review_notes: BTreeMap<String, String>,
    pub(super) current_plan: Option<RunPlan>,
    pub(super) history: Vec<RunSummary>,
    pub(super) home_snapshot_project_id: String,
    pub(super) home_snapshot_refreshed_at: Option<Instant>,
    pub(super) home_latest_plan: Option<RunPlan>,
    pub(super) operations_search: String,
    pub(super) operations_status: String,
    pub(super) operations_source: String,
    pub(super) operations_selection: String,
    pub(super) operations: Vec<OperationRecord>,
    pub(super) artifacts: Vec<ArtifactRecord>,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) worker_rx: Option<Receiver<Result<RunPlan, String>>>,
    pub(super) worker_active: bool,
    pub(super) worker_plan_context: Option<(String, String)>,
}

pub(super) struct DossierUiState {
    pub(super) store: Option<crate::dossiers::DossierStore>,
    pub(super) initialized: bool,
    pub(super) entries: Vec<crate::dossiers::DossierSummary>,
    pub(super) selected_id: String,
    pub(super) view: Option<std::sync::Arc<crate::dossiers::DossierView>>,
    pub(super) active_document: String,
    pub(super) users_draft: String,
    pub(super) users_drafts: std::collections::HashMap<String, String>,
    pub(super) reload_confirmation: bool,
    pub(super) export_path: String,
    pub(super) conflict: Option<(String, String)>,
    pub(super) search: String,
    pub(super) group_by_type: bool,
    pub(super) import_path: String,
    pub(super) import_preview: Option<crate::dossiers::DossierImportPreview>,
    pub(super) import_report: Option<crate::dossiers::DossierImportReport>,
    pub(super) import_rx: Option<Receiver<DossierImportMessage>>,
    pub(super) import_control: Option<Arc<crate::dossiers::DossierImportControl>>,
    pub(super) import_busy: bool,
    pub(super) import_status: Option<String>,
    pub(super) create_preview: Option<crate::dossiers::DossierCreatePreview>,
    pub(super) reference_name: String,
    pub(super) reference_content: String,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
}

pub(super) struct ProjectCatalogUiState {
    pub(super) projects: Vec<NativeProjectSummary>,
    pub(super) archived_projects: Vec<NativeProjectSummary>,
    pub(super) registry_projects: Vec<crate::storage::ProjectRegistryProjection>,
    pub(super) archived_registry_projects: Vec<crate::storage::ProjectRegistryProjection>,
    pub(super) creation_open: bool,
    pub(super) creation_title: String,
    pub(super) creation_preview: Option<Value>,
    pub(super) creation_rx: Option<Receiver<Result<Value, String>>>,
    pub(super) registry_sync_run_id: Option<String>,
    pub(super) registry_sync_starting: bool,
    pub(super) registry_sync_state: ProjectRegistrySyncUiState,
    pub(super) registry_sync_status: String,
    pub(super) next_registry_sync: Instant,
    pub(super) registry_generation: u64,
    pub(super) registry_refresh_rx: Option<Receiver<(u64, Result<ProjectCatalogSnapshot, String>)>>,
    pub(super) registry_refresh_requested: bool,
    pub(super) registry_refresh_error: Option<String>,
    pub(super) registry_refresh_retry_at: Option<Instant>,
    pub(super) registry_sync_receipt: Option<Value>,
    pub(super) registry_refresh_context: Option<egui::Context>,
    pub(super) active_project_save: super::project_state::ActiveProjectSaveState,
    pub(super) import_io: super::project_state::ProjectImportIoState,
    pub(super) d1_source_path: String,
    pub(super) d1_preview: Option<crate::migration::D1ImportPreview>,
    pub(super) d1_report: Option<crate::migration::D1ImportReport>,
    pub(super) browser_export_path: String,
    pub(super) browser_preview: Option<crate::migration::BrowserImportPreview>,
    pub(super) browser_report: Option<crate::migration::BrowserImportReport>,
    pub(super) gallery_project_id: String,
    pub(super) gallery_operation_id: Option<String>,
    pub(super) gallery_entries: Vec<ProjectMediaGalleryEntry>,
    pub(super) gallery_operations: Vec<OperationRecord>,
    pub(super) gallery_rx: Option<Receiver<Result<ProjectMediaGalleryData, String>>>,
    pub(super) gallery_action_rx: Option<Receiver<super::project_media_ui::GalleryActionResponse>>,
    pub(super) gallery_action_error: Option<String>,
    pub(super) gallery_generation: u64,
    pub(super) gallery_active_request: Option<super::project_media_ui::GalleryLoadRequest>,
    pub(super) gallery_pending_request: Option<super::project_media_ui::GalleryLoadRequest>,
    pub(super) gallery_error: Option<String>,
    pub(super) gallery_search: String,
    pub(super) gallery_type_filter: String,
    pub(super) gallery_source_filter: String,
    pub(super) gallery_details_entry: Option<String>,
    pub(super) gallery_textures: BTreeMap<String, egui::TextureHandle>,
}

pub(super) struct ProjectCatalogSnapshot {
    pub projects: Vec<NativeProjectSummary>,
    pub archived_projects: Vec<NativeProjectSummary>,
    pub registry_projects: Vec<crate::storage::ProjectRegistryProjection>,
    pub archived_registry_projects: Vec<crate::storage::ProjectRegistryProjection>,
    pub registry_refresh_error: Option<String>,
}

pub(super) struct ProjectMediaGalleryData {
    pub entries: Vec<ProjectMediaGalleryEntry>,
    pub operations: Vec<OperationRecord>,
}

pub(super) struct ProjectMediaGalleryEntry {
    pub id: String,
    pub artifacts: Vec<ArtifactRecord>,
    pub asset_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub mime_type: String,
    pub path: String,
    pub sha256: Option<String>,
    pub source: String,
    pub created_at_ms: i64,
    pub verification_time_ms: i64,
    pub bytes: Option<u64>,
    pub dimensions: Option<(u32, u32)>,
    pub present: bool,
    pub verified: bool,
    pub preview_supported: Option<bool>,
    pub verification_error: Option<String>,
    pub operation_ids: Vec<String>,
    pub external: bool,
    pub thumbnail: Option<egui::ColorImage>,
}

pub(super) struct ArtifactUiState {
    pub(super) io: super::artifact_preview_ui::ArtifactIoState,
    pub(super) player: VideoPreviewPlayer,
    pub(super) video_preview_name: Option<String>,
    pub(super) video_preview_project_id: String,
    pub(super) video_preview_loading: bool,
    pub(super) video_preview_error: Option<String>,
    pub(super) jobs: ArtifactJobs,
    pub(super) job_project: String,
    pub(super) image_project: String,
    pub(super) image_preview_artifact_id: String,
    pub(super) image_preview_tool_id: String,
    pub(super) job_status: Option<Result<String, String>>,
    pub(super) text: Option<(String, String, String)>,
    pub(super) image_preview: Option<(String, egui::TextureHandle)>,
    pub(super) audio_preview_name: Option<String>,
    pub(super) audio_preview_loading: bool,
    pub(super) audio_preview_receiver: Option<Receiver<Result<PathBuf, String>>>,
    pub(super) audio_preview_wav_path: Option<PathBuf>,
    pub(super) audio_preview_error: Option<String>,
    pub(super) audio_preview_notice: Option<String>,
    pub(super) audio_player: crate::audio_preview::AudioPlayer,
}

pub(super) struct MediaViewerUiState {
    pub(super) io: super::media_viewer_ui::MediaViewerIoState,
    pub(super) open: bool,
    pub(super) path: Option<PathBuf>,
    pub(super) image_texture: Option<(PathBuf, egui::TextureHandle)>,
    pub(super) player: VideoPreviewPlayer,
    pub(super) video_duration_ms: Option<u64>,
    pub(super) video_duration_rx: Option<Receiver<Result<u64, String>>>,
    pub(super) video_duration_error: Option<String>,
    pub(super) video_duration_limited: bool,
    pub(super) error: Option<String>,
}

pub(super) struct ScriptUiState {
    pub(super) artifact_io: super::script_ui::ScriptArtifactIoState,
    pub(super) bridge: Option<crate::script_bridge::ScriptBridge>,
    pub(super) catalog: Vec<Value>,
    pub(super) history: Vec<Value>,
    pub(super) stage: usize,
    pub(super) family_filter: String,
    pub(super) search: String,
    pub(super) history_search: String,
    pub(super) selected_id: String,
    pub(super) inputs: BTreeMap<String, String>,
    pub(super) plan: Option<Value>,
    pub(super) plan_pending: bool,
    pub(super) plan_project_id: String,
    pub(super) run: Option<Value>,
    pub(super) pending_approval: Option<Value>,
    pub(super) approval_sequence: u64,
    pub(super) pending_approval_request_id: Option<String>,
    /// Autorisation explicite d’écriture ou de rendu, désactivée par défaut.
    pub(super) write_confirmed: bool,
    pub(super) catalog_requested: bool,
    pub(super) next_status_poll: Instant,
}

pub(super) struct CaptureUiState {
    pub(super) caption_conversion_generation: u64,
    pub(super) caption_conversion_context_project_id: String,
    pub(super) caption_conversion_context_run_id: String,
    pub(super) caption_conversion_context_run_project_id: String,
    pub(super) caption_conversion_context_script_id: String,
    pub(super) caption_conversion_context_draft_id: String,
    pub(super) caption_conversion_loading: bool,
    pub(super) caption_conversion_rx:
        Option<Receiver<super::capture_ui::CaptionConversionWorkerMessage>>,
    pub(super) caption_conversion_result: Option<Value>,
    pub(super) caption_conversion_report_path: Option<PathBuf>,
    pub(super) caption_conversion_backup_path: Option<PathBuf>,
    pub(super) caption_conversion_loaded_run_id: String,
    pub(super) caption_conversion_result_error: Option<String>,
    pub(super) caption_conversion_retry_context:
        Option<super::capture_ui::CaptionConversionWorkerContext>,
    pub(super) desktop_open_rx: Option<Receiver<super::capture_ui::DesktopExplorerOpenMessage>>,
    pub(super) desktop_open_generation: u64,
    pub(super) desktop_open_pending: bool,
    pub(super) desktop_open_error: Option<String>,
}

pub(super) struct CapCutUiState {
    pub(super) io: super::capcut_ui::CapCutIoState,
    pub(super) audit_report: Option<Value>,
    pub(super) audit_report_path: Option<PathBuf>,
    pub(super) audit_loading: bool,
    pub(super) audit_started_at: Option<Instant>,
    pub(super) audit_requested_context: Option<(String, String, String)>,
    pub(super) audit_error: Option<String>,
    pub(super) audit_notice: Option<String>,
    pub(super) history_search: String,
    pub(super) templates: Vec<crate::capcut_workspace::CapcutTransitionTemplate>,
    pub(super) templates_loaded: bool,
    pub(super) template_name: String,
    pub(super) template_steps: Vec<String>,
    pub(super) editing_template_id: String,
    pub(super) pending_template_delete: String,
    pub(super) cut_selected: u64,
    pub(super) cut_note: String,
    pub(super) cut_notes: BTreeMap<u64, String>,
    pub(super) notes_scope: String,
    pub(super) preview_loading: bool,
    pub(super) preview_started_at: Option<(Instant, i64)>,
    pub(super) preview_context: Option<(String, String, String, u64)>,
    pub(super) preview_paths: Option<(u64, PathBuf, PathBuf)>,
    pub(super) preview_textures: Option<(u64, egui::TextureHandle, egui::TextureHandle)>,
    pub(super) preview_error: Option<String>,
}

pub(super) struct FrameAnimationUiState {
    pub(super) io: Option<super::frame_animation_ui::FrameAnimationIoState>,
    pub(super) loaded_project_id: String,
    pub(super) report: Option<Value>,
    pub(super) preflight: Option<Value>,
    pub(super) selected_ids: BTreeSet<String>,
    pub(super) session: Option<Value>,
    pub(super) render: Option<Value>,
    pub(super) insert_result: Option<Value>,
    pub(super) templates: Vec<crate::frame_animation::FrameAnimationTemplate>,
    pub(super) template: crate::frame_animation::FrameAnimationTemplate,
    pub(super) mode: String,
    pub(super) capture_density: String,
    pub(super) capture_count: u32,
    pub(super) duration: u32,
    pub(super) audio: bool,
    pub(super) insert_at: String,
    pub(super) insert_time: f64,
    pub(super) output_title: String,
    pub(super) selected_capture: usize,
    pub(super) capture_artifacts: Vec<Value>,
    pub(super) registered_run_id: String,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) import_path: String,
    pub(super) export_path: String,
    pub(super) save_path: String,
    pub(super) preview: Option<(String, egui::TextureHandle)>,
    pub(super) preview_pending_ref: Option<String>,
}

pub(super) struct HyperFramesUiState {
    pub(super) io: super::hyperframes_ui::HyperFramesUiIoState,
    pub(super) registered_run_id: String,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) progress: Option<Value>,
    pub(super) progress_poll_at: Instant,
}

pub(super) struct VoiceTtsState {
    pub(super) io: super::voice_tts::VoiceTtsIoState,
    pub(super) tts_result_io: super::voice_result_io::VoiceTtsResultIoState,
    pub(super) tts_text: String,
    pub(super) tts_purpose: String,
    pub(super) tts_candidate_mode: bool,
    pub(super) tts_approved_audition_request_id: Option<String>,
    pub(super) tts_language: String,
    pub(super) tts_voice: String,
    pub(super) tts_profile: String,
    pub(super) tts_settings: BTreeMap<String, i32>,
    pub(super) tts_loaded_project_id: String,
    pub(super) tts_request_path: Option<PathBuf>,
    pub(super) tts_request_id: String,
    pub(super) tts_request_sha256: String,
    pub(super) tts_request_stale: bool,
    pub(super) tts_preflight: Option<Value>,
    pub(super) tts_audition_history: Vec<Value>,
    pub(super) tts_approved_signature: Option<String>,
    pub(super) tts_error: Option<String>,
}

pub(super) struct AudacityUiState {
    pub(super) io: super::audacity_ui::AudacityUiIoState,
    pub(super) comparison: audacity_comparison_ui::AudacityComparisonState,
    pub(super) loaded_project_id: String,
    pub(super) project_path: String,
    pub(super) app_version: String,
    pub(super) project_info: Option<Value>,
    pub(super) link_preflight: Option<Value>,
    pub(super) link_status: Option<Value>,
    pub(super) watch_status: Option<Value>,
    pub(super) run_files_result: Option<Value>,
    pub(super) capcut_preflight: Option<Value>,
    pub(super) selected_track_id: String,
    pub(super) selected_run_id: String,
    pub(super) variant_profile: String,
    pub(super) approved_variant_profile: String,
    pub(super) audio_approved: bool,
    pub(super) transcription_approved: bool,
    pub(super) replace_existing: bool,
    pub(super) last_workflow_run_signature: String,
    pub(super) watch_poll_plan_pending: Option<Value>,
    pub(super) next_watch_poll: Instant,
}

pub(super) struct SpeechUiState {
    pub(super) io: super::speech_ui::SpeechUiIoState,
    pub(super) review: crate::speech::ReviewRequest,
    pub(super) import_path: String,
    pub(super) search: String,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) sources: Vec<Value>,
    pub(super) selected_media_id: String,
    pub(super) preview_timestamp: f64,
    pub(super) preview_image: Option<(String, u64, egui::ColorImage)>,
    pub(super) preview_texture: Option<(String, u64, egui::TextureHandle)>,
    pub(super) preview_error: Option<String>,
    pub(super) loaded_context: String,
    pub(super) preflight: Option<Value>,
    pub(super) registered_runs: BTreeSet<String>,
    pub(super) action_request_sha256: String,
}

pub(super) struct MediaUiState {
    pub(super) records: Vec<crate::media::ContentMediaRecord>,
    pub(super) loaded_project_id: String,
    pub(super) loaded_revision: i64,
    pub(super) load_rx: Option<Receiver<super::media_ui::MediaLoadMessage>>,
    pub(super) loading_project_id: Option<String>,
    pub(super) load_failed_project_id: Option<String>,
    pub(super) dirty: bool,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) origin_filter: String,
    pub(super) classification_filter: String,
    pub(super) detail_filter: String,
    pub(super) surface_filter: String,
    pub(super) treatment_filter: String,
    pub(super) search_query: String,
    pub(super) capcut_inspection_report: Option<Value>,
    pub(super) capcut_inspection_run_id: String,
}

pub(super) struct VectorizeUiState {
    pub(super) io: super::vectorize_ui::VectorizeUiIoState,
    pub(super) sources_report: Option<Value>,
    pub(super) loaded_project_id: String,
    pub(super) selected_media_id: String,
    pub(super) profile: String,
    pub(super) prompt: String,
    pub(super) preview: Option<(String, egui::TextureHandle)>,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) loading: bool,
    pub(super) request_started_at: Option<Instant>,
    pub(super) preflight: Option<Value>,
    pub(super) job_id: String,
    pub(super) result: Option<Value>,
    pub(super) registered_runs: BTreeSet<String>,
    pub(super) progress: Option<Value>,
    pub(super) progress_poll_at: Instant,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EditingStudioLibraryTab {
    #[default]
    Compositions,
    Renders,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EditingStudioTemplateCatalogTab {
    #[default]
    Scenes,
    Components,
    WebStyles,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EditingStudioCompositionPanel {
    Sequences,
    #[default]
    Media,
    Skills,
    Effects,
    Quiz,
    Template,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EditingStudioCompactCompositionPane {
    Media,
    Skills,
    Effects,
    Quiz,
    Template,
    #[default]
    Preview,
    Inspector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditingStudioTimelineSidebar {
    Workspace,
    Inspector,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum EditingStudioView {
    MontageVideo,
    #[default]
    FrameReview,
    VideoReview,
    Timeline,
    TextAudioWorkshop,
    AudioWorkshop,
    ScriptVisuals,
}

impl EditingStudioView {
    pub(super) fn uses_composition_player(self) -> bool {
        matches!(
            self,
            Self::MontageVideo
                | Self::Timeline
                | Self::TextAudioWorkshop
                | Self::AudioWorkshop
                | Self::ScriptVisuals
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextAudioCompactPanel {
    Script,
    Preview,
    Inspector,
}

pub(super) struct ScriptVisualsLoadMessage {
    pub(super) project_id: String,
    pub(super) result: Result<
        (
            Option<crate::editing_studio::ScriptVisualDocument>,
            Vec<crate::editing_studio::Composition>,
            Vec<crate::editing_studio::ScriptVisualTransferReceipt>,
            Vec<crate::editing_studio::ScriptVisualTransferOperation>,
        ),
        String,
    >,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScriptVisualTransferTargetKey {
    pub(super) placement_id: String,
    pub(super) composition_id: String,
    pub(super) placement_start_us: i64,
    pub(super) placement_end_us: i64,
    pub(super) source_in_us: i64,
    pub(super) candidate_id: String,
    pub(super) candidate_kind: crate::editing_studio::VisualCandidateKind,
    pub(super) candidate_sha256: String,
    pub(super) candidate_fps_num: u32,
    pub(super) candidate_fps_den: u32,
    pub(super) candidate_duration_us: i64,
    pub(super) composition_fps_num: u32,
    pub(super) composition_fps_den: u32,
}

pub(super) struct ScriptVisualCandidateImportMessage {
    pub(super) project_id: String,
    pub(super) generation: u64,
    pub(super) replace_candidate_id: Option<String>,
    pub(super) result: Result<crate::editing_studio::ScriptVisualCandidate, String>,
}

pub(super) struct ScriptVisualTransferMessage {
    pub(super) project_id: String,
    pub(super) result: Result<crate::editing_studio::ScriptVisualTransferReceipt, String>,
}

pub(super) struct ScriptVisualTransferActionMessage {
    pub(super) project_id: String,
    pub(super) result: Result<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScriptVisualPreviewKey {
    pub(super) candidate_id: String,
    pub(super) media_path: String,
    pub(super) media_sha256: String,
}

pub(super) struct ScriptVisualPreviewPixels {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) rgba: Vec<u8>,
}

pub(super) struct ScriptVisualPreviewMessage {
    pub(super) key: ScriptVisualPreviewKey,
    pub(super) result: Result<ScriptVisualPreviewPixels, String>,
}

pub(super) struct ScriptVisualFileStatusMessage {
    pub(super) key: ScriptVisualPreviewKey,
    pub(super) result: Result<(), String>,
}

pub(super) struct ScriptVisualExternalRevisionMessage {
    pub(super) project_id: String,
    pub(super) generation: u64,
    pub(super) identity: Result<Option<(String, u64)>, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ScriptVisualsSection {
    #[default]
    Visuals,
    ScriptPassages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScriptVisualTimelineDragMode {
    Move,
    TrimStart,
    TrimEnd,
}

#[derive(Clone)]
pub(super) struct ScriptVisualTimelineDragState {
    pub(super) placement_id: String,
    pub(super) original_start_us: i64,
    pub(super) original_end_us: i64,
    pub(super) original_source_in_us: i64,
    pub(super) mode: ScriptVisualTimelineDragMode,
}

pub(super) struct ScriptVisualsUiState {
    pub(super) project_id: String,
    pub(super) loaded: bool,
    pub(super) loading: bool,
    pub(super) load_rx: Option<Receiver<ScriptVisualsLoadMessage>>,
    pub(super) save_rx:
        Option<Receiver<Result<crate::editing_studio::ScriptVisualDocument, String>>>,
    pub(super) candidate_import_rx: Option<Receiver<ScriptVisualCandidateImportMessage>>,
    pub(super) candidate_import_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(super) candidate_import_generation: u64,
    pub(super) transfer_rx: Option<Receiver<ScriptVisualTransferMessage>>,
    pub(super) transfer_action_rx: Option<Receiver<ScriptVisualTransferActionMessage>>,
    pub(super) transfer_journal_refresh_required: bool,
    pub(super) file_picker_rx: Option<Receiver<Option<std::path::PathBuf>>>,
    pub(super) file_picker_relink_candidate_id: Option<String>,
    pub(super) file_status_rx: Option<Receiver<ScriptVisualFileStatusMessage>>,
    pub(super) file_status_key: Option<ScriptVisualPreviewKey>,
    pub(super) file_status: Option<(ScriptVisualPreviewKey, Result<(), String>)>,
    pub(super) preview_rx: Option<Receiver<ScriptVisualPreviewMessage>>,
    pub(super) preview_key: Option<ScriptVisualPreviewKey>,
    pub(super) preview_texture: Option<(ScriptVisualPreviewKey, egui::TextureHandle)>,
    pub(super) preview_error: Option<(ScriptVisualPreviewKey, String)>,
    pub(super) gallery: super::editing_studio_script_visuals_ui::gallery::GalleryState,
    pub(super) candidate_video_preview:
        super::editing_studio_script_visuals_ui::candidate_video_preview::CandidateVideoPreviewState,
    pub(super) section: ScriptVisualsSection,
    pub(super) timeline_drag: Option<ScriptVisualTimelineDragState>,
    pub(super) dragging_candidate_id: Option<String>,
    pub(super) observed_document_identity: Option<(String, u64)>,
    pub(super) external_revision_rx: Option<Receiver<ScriptVisualExternalRevisionMessage>>,
    pub(super) external_revision_generation: u64,
    pub(super) external_revision_due: Option<Instant>,
    pub(super) external_revision_pending: bool,
    pub(super) batch_transfer_queue: std::collections::VecDeque<String>,
    pub(super) batch_transfer_current: Option<String>,
    pub(super) batch_transfer_failures: Vec<(String, String)>,
    pub(super) batch_transfer_running: bool,
    pub(super) batch_transfer_mapping_confirmed: bool,
    pub(super) batch_transfer_total: usize,
    pub(super) document: Option<crate::editing_studio::ScriptVisualDocument>,
    pub(super) compositions: Vec<crate::editing_studio::Composition>,
    pub(super) transfer_receipts:
        std::collections::HashMap<String, crate::editing_studio::ScriptVisualTransferReceipt>,
    pub(super) transfer_operations:
        std::collections::HashMap<String, crate::editing_studio::ScriptVisualTransferOperation>,
    pub(super) immediate_undo_available: std::collections::HashSet<String>,
    pub(super) dirty: bool,
    pub(super) save_due: Option<Instant>,
    pub(super) reload_confirmation: bool,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) cached_script_sha256: String,
    pub(super) script_tokens: Vec<crate::editing_studio::ScriptVisualToken>,
    pub(super) selected_source_composition_id: String,
    pub(super) selected_voice_clip_id: String,
    pub(super) selected_passage_id: Option<String>,
    pub(super) selected_candidate_id: Option<String>,
    pub(super) selected_placement_id: Option<String>,
    pub(super) word_range_start: u32,
    pub(super) word_range_end: u32,
    pub(super) passage_start_seconds: f64,
    pub(super) passage_end_seconds: f64,
    pub(super) passage_timing_basis: crate::editing_studio::VisualTimingBasis,
    pub(super) placement_start_seconds: f64,
    pub(super) placement_end_seconds: f64,
    pub(super) placement_source_in_seconds: f64,
    pub(super) transfer_target_key: Option<ScriptVisualTransferTargetKey>,
    pub(super) transfer_target_start_seconds: f64,
    pub(super) transfer_target_end_seconds: f64,
    pub(super) transfer_target_source_in_seconds: f64,
    pub(super) transfer_target_mapping_confirmed: bool,
    pub(super) destination_composition_id: String,
    pub(super) destination_track_id: String,
    pub(super) timeline_pixels_per_second: f32,
}

impl Default for ScriptVisualsUiState {
    fn default() -> Self {
        Self {
            project_id: String::new(),
            loaded: false,
            loading: false,
            load_rx: None,
            save_rx: None,
            candidate_import_rx: None,
            candidate_import_cancel: None,
            candidate_import_generation: 0,
            transfer_rx: None,
            transfer_action_rx: None,
            transfer_journal_refresh_required: false,
            file_picker_rx: None,
            file_picker_relink_candidate_id: None,
            file_status_rx: None,
            file_status_key: None,
            file_status: None,
            preview_rx: None,
            preview_key: None,
            preview_texture: None,
            preview_error: None,
            gallery: Default::default(),
            candidate_video_preview: Default::default(),
            section: ScriptVisualsSection::Visuals,
            timeline_drag: None,
            dragging_candidate_id: None,
            observed_document_identity: None,
            external_revision_rx: None,
            external_revision_generation: 0,
            external_revision_due: Some(Instant::now()),
            external_revision_pending: false,
            batch_transfer_queue: std::collections::VecDeque::new(),
            batch_transfer_current: None,
            batch_transfer_failures: Vec::new(),
            batch_transfer_running: false,
            batch_transfer_mapping_confirmed: false,
            batch_transfer_total: 0,
            document: None,
            compositions: Vec::new(),
            transfer_receipts: std::collections::HashMap::new(),
            transfer_operations: std::collections::HashMap::new(),
            immediate_undo_available: std::collections::HashSet::new(),
            dirty: false,
            save_due: None,
            reload_confirmation: false,
            error: None,
            notice: None,
            cached_script_sha256: String::new(),
            script_tokens: Vec::new(),
            selected_source_composition_id: String::new(),
            selected_voice_clip_id: String::new(),
            selected_passage_id: None,
            selected_candidate_id: None,
            selected_placement_id: None,
            word_range_start: 1,
            word_range_end: 3,
            passage_start_seconds: 0.0,
            passage_end_seconds: 3.0,
            passage_timing_basis: crate::editing_studio::VisualTimingBasis::Manual,
            placement_start_seconds: 0.0,
            placement_end_seconds: 3.0,
            placement_source_in_seconds: 0.0,
            transfer_target_key: None,
            transfer_target_start_seconds: 0.0,
            transfer_target_end_seconds: 3.0,
            transfer_target_source_in_seconds: 0.0,
            transfer_target_mapping_confirmed: false,
            destination_composition_id: String::new(),
            destination_track_id: String::new(),
            timeline_pixels_per_second: 72.0,
        }
    }
}

pub(super) struct CreativeProposalLoadMessage {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) result: Result<Option<crate::editing_studio::ProposalSet>, String>,
}

#[derive(Clone)]
pub(super) enum SkillManagerModal {
    Edit {
        section: crate::editing_studio::SkillSection,
        original_id: Option<String>,
        draft: SkillEditorDraft,
        error: Option<String>,
    },
    Delete {
        section: crate::editing_studio::SkillSection,
        skill_id: String,
        skill_name: String,
        error: Option<String>,
    },
}

#[derive(Clone, Default)]
pub(super) struct SkillEditorDraft {
    pub(super) name_fr: String,
    pub(super) category_fr: String,
    pub(super) summary_fr: String,
    pub(super) intent_fr: String,
    pub(super) use_when_fr: String,
    pub(super) prompt_template_fr: String,
    pub(super) markdown_guide: String,
    pub(super) json_filename: String,
    pub(super) md_filename: String,
}

impl From<&crate::editing_studio::MotionSkillItem> for SkillEditorDraft {
    fn from(skill: &crate::editing_studio::MotionSkillItem) -> Self {
        Self {
            name_fr: skill.name_fr.clone(),
            category_fr: skill.category_fr.clone(),
            summary_fr: skill.summary_fr.clone(),
            intent_fr: skill.intent_fr.clone(),
            use_when_fr: skill.use_when_fr.clone(),
            prompt_template_fr: skill.prompt_template_fr.clone(),
            markdown_guide: skill.markdown_guide.clone(),
            json_filename: skill.json_filename.clone(),
            md_filename: skill.md_filename.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum DesignBoardColumns {
    One,
    #[default]
    Six,
    Twelve,
}

impl DesignBoardColumns {
    pub(super) fn count(self) -> usize {
        match self {
            Self::One => 1,
            Self::Six => 6,
            Self::Twelve => 12,
        }
    }
}

#[derive(Default)]
pub(super) struct VoiceoverCandidateDraft {
    pub(super) generation_id: String,
    pub(super) source_text: String,
    pub(super) edge_rate: i32,
}

#[derive(Default)]
#[allow(dead_code)]
pub(super) struct DesignTimelineUiState {
    pub(super) project_id: String,
    pub(super) zoom: f32,
    pub(super) horizontal_scroll_offset_override: Option<f32>,
    pub(super) scrub_preview_revision_id: Option<String>,
    pub(super) reveal_revision_id: Option<String>,
    pub(super) board_selection_revision_id: Option<String>,
    pub(super) trim_drag: Option<DesignTimelineTrimDrag>,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(super) struct DesignTimelineTrimDrag {
    pub(super) clip_id: String,
    pub(super) right_edge: bool,
    pub(super) original_start_us: i64,
    pub(super) original_duration_us: i64,
    pub(super) preview_duration_us: i64,
    pub(super) pointer_origin_x: f32,
}

#[derive(Default)]
pub(super) struct EditingStudioUiState {
    pub(super) broll_assembly: super::editing_studio_broll_modal_ui::BrollAssemblyUiState,
    pub(super) context_share: super::agent_context_share::ContextShareUiState,
    pub(super) library_tab: EditingStudioLibraryTab,
    pub(super) composition_panel: EditingStudioCompositionPanel,
    pub(super) composition_compact_pane: EditingStudioCompactCompositionPane,
    pub(super) template_catalog_tab: EditingStudioTemplateCatalogTab,
    pub(super) template_overlay_transparent: bool,
    pub(super) template_search_query: String,
    pub(super) template_web_url_input: String,
    pub(super) template_custom_name_draft: String,
    pub(super) template_inspector_show_native_layer: bool,
    pub(super) recap: super::editing_studio_recap_ui::RecapUiState,
    pub(super) compact_quiz_inspector_clip_id: Option<String>,
    pub(super) timeline_composition_panel: EditingStudioCompositionPanel,
    pub(super) timeline_workspace_panel_open: bool,
    pub(super) timeline_inspector_panel_open: bool,
    pub(super) timeline_last_open_sidebar: Option<EditingStudioTimelineSidebar>,
    pub(super) timeline_workspace_width_override: Option<f32>,
    pub(super) timeline_inspector_width_override: Option<f32>,
    pub(super) frame_review_board_width_override: Option<f32>,
    pub(super) frame_review_comments_width_override: Option<f32>,
    pub(super) frame_review_timeline_height_override: Option<f32>,
    pub(super) design_timeline: DesignTimelineUiState,
    pub(super) video_review_list_width_override: Option<f32>,
    pub(super) view: EditingStudioView,
    /// Posé chaque pass par l'écran du Studio : la sidebar affiche la section « Vues du Studio »,
    /// donc l'en-tête de navigation et les duplicatas de la barre de titre peuvent s'effacer.
    pub(super) studio_views_in_sidebar: bool,
    pub(super) studio_view_visibility_overrides:
        BTreeMap<String, BTreeMap<EditingStudioView, bool>>,
    pub(super) design_board_open: bool,
    pub(super) design_board_columns: DesignBoardColumns,
    pub(super) library_search: String,
    pub(super) library_drawer_open: bool,
    pub(super) text_audio_compact_panel: Option<TextAudioCompactPanel>,
    pub(super) text_motion_skills_open: bool,
    pub(super) text_motion_skill_expanded: BTreeSet<String>,
    pub(super) text_motion_skills_deleted: BTreeSet<String>,
    pub(super) text_motion_skills_loaded: bool,
    pub(super) skill_catalogs: crate::editing_studio::SkillCatalogsState,
    pub(super) skill_catalogs_loaded: bool,
    pub(super) skill_catalogs_load_error: Option<String>,
    pub(super) skill_soft_delete_error: Option<(crate::editing_studio::SkillSection, String)>,
    pub(super) skill_manager_modal: Option<SkillManagerModal>,
    pub(super) text_motion_skill_last_deleted: Option<String>,
    pub(super) text_motion_skill_guide_open: Option<String>,
    pub(super) text_motion_skill_copied_notice: Option<String>,
    pub(super) video_montage_skill_expanded: BTreeSet<String>,
    pub(super) video_montage_skills_deleted: BTreeSet<String>,
    pub(super) video_montage_skills_loaded: bool,
    pub(super) video_montage_skill_last_deleted: Option<String>,
    pub(super) video_montage_skill_guide_open: Option<String>,
    pub(super) video_montage_skill_copied_notice: Option<String>,
    pub(super) video_montage_skill_selected_category: Option<String>,
    pub(super) audio_skills_open: bool,
    pub(super) gemini_voiceover:
        super::editing_studio_ui::gemini_voiceover_bridge::GeminiVoiceoverBridgeState,
    pub(super) gemini_voiceover_ui: super::editing_studio_audio_ui::GeminiPanelState,
    pub(super) audio_voice_generator: super::editing_studio_audio_ui::AudioVoiceGeneratorState,
    pub(super) project_audio_results: super::editing_studio_audio_ui::ProjectAudioResultsState,
    pub(super) audio_skill_expanded: BTreeSet<String>,
    pub(super) audio_skills_deleted: BTreeSet<String>,
    pub(super) audio_skills_loaded: bool,
    pub(super) audio_skill_last_deleted: Option<String>,
    pub(super) audio_skill_guide_open: Option<String>,
    pub(super) audio_skill_copied_notice: Option<String>,
    pub(super) audio_skill_selected_category: Option<String>,
    pub(super) audio_skills_width_override: Option<f32>,
    pub(super) text_audio_selected_passage: Option<String>,
    pub(super) text_audio_selected_token: Option<String>,
    pub(super) text_audio_selected_group: Option<String>,
    pub(super) text_audio_script_focus_clip_id: Option<String>,
    pub(super) text_audio_script_last_clip_id: Option<String>,
    pub(super) text_audio_timeline_reveal_clip_id: Option<String>,
    pub(super) text_audio_ui_project_id: String,
    pub(super) text_audio_timeline_zoom: Option<f32>,
    /// Aimant de la Timeline Audio. Aucune valeur enregistrée vaut aimant actif :
    /// coller les bords est le comportement attendu à la première ouverture.
    pub(super) audio_timeline_snap_enabled: Option<bool>,
    pub(super) text_audio_timeline_vertical_scroll: f32,
    pub(super) text_audio_timeline_height: Option<f32>,
    pub(super) text_audio_timeline_drag: Option<TextAudioTimelineDrag>,
    pub(super) text_audio_script_width_override: Option<f32>,
    pub(super) text_audio_skills_width_override: Option<f32>,
    pub(super) text_audio_inspector_width_override: Option<f32>,
    pub(super) text_audio_recipe: Option<crate::editing_studio::TextRecipe>,
    pub(super) text_audio_recipe_duration_frames: Option<u32>,
    pub(super) text_audio_review_note: String,
    pub(super) script_visuals: ScriptVisualsUiState,
    pub(super) script_visuals_pending_open_composition_id: Option<String>,
    pub(super) opentoonz_action_requested: Option<String>,
    pub(super) video_ab_assembly: VideoAbAssemblyUiState,
    pub(super) creative_proposal_context: Option<(String, String)>,
    pub(super) creative_proposal_set: Option<crate::editing_studio::ProposalSet>,
    pub(super) creative_proposal_loaded: bool,
    pub(super) creative_proposal_load_attempted: bool,
    pub(super) creative_proposal_loading: bool,
    pub(super) creative_proposal_error: Option<String>,
    pub(super) creative_proposal_notice: Option<String>,
    pub(super) creative_proposal_preview: Option<CreativeProposalPreviewSession>,
    pub(super) creative_proposal_selected: usize,
    pub(super) creative_proposal_discard_confirmation: Option<String>,
    pub(super) creative_proposal_retain_confirmation: Option<(String, String)>,
    pub(super) creative_proposal_load_rx: Option<Receiver<CreativeProposalLoadMessage>>,
    pub(super) audio_tts_text: String,
    pub(super) audio_tts_test_excerpt: Option<String>,
    pub(super) audio_tts_language: String,
    pub(super) audio_tts_voice: String,
    pub(super) audio_tts_voice_query: String,
    pub(super) audio_tts_profile: String,
    pub(super) audio_tts_purpose: String,
    pub(super) audio_tts_settings: BTreeMap<String, i32>,
    pub(super) audio_tts_project_id: String,
    pub(super) audio_tts_composition_id: String,
    pub(super) audio_tts_project_result: Option<crate::editing_studio::ProjectAudioResult>,
    pub(super) audio_tts_duo: AudioTtsDuoWorkflow,
    pub(super) audio_tts_request_path: Option<String>,
    pub(super) audio_tts_request_sha256: String,
    pub(super) audio_tts_request_id: Option<String>,
    pub(super) audio_tts_request_text: String,
    pub(super) audio_tts_run: Option<Value>,
    pub(super) audio_tts_status: AudioTtsStatus,
    pub(super) audio_tts_result_path: Option<String>,
    pub(super) audio_tts_result_duration_us: Option<i64>,
    pub(super) audio_tts_result_text: Option<String>,
    pub(super) audio_tts_result_request_id: Option<String>,
    pub(super) audio_tts_variants: Vec<AudioTtsVariant>,
    pub(super) audio_tts_result_purpose: String,
    pub(super) audio_tts_result_receipt: Option<serde_json::Value>,
    pub(super) audio_tts_result_approved: bool,
    pub(super) audio_tts_inserted_clip_id: Option<String>,
    pub(super) audio_tts_approved_voice: Option<AudioTtsVoiceApproval>,
    pub(super) audio_tts_approve_requested: bool,
    pub(super) audio_tts_preview_player: crate::audio_preview::AudioPlayer,
    pub(super) audio_tts_preview_receiver:
        Option<Receiver<Result<(PathBuf, crate::audio_preview::PreparedAudioPreview), String>>>,
    pub(super) audio_tts_preview_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(super) audio_tts_preview_source_path: Option<String>,
    pub(super) audio_tts_preview_autoplay: bool,
    pub(super) audio_tts_preview_loading: bool,
    pub(super) audio_tts_preview_started: bool,
    pub(super) audio_tts_preview_completed: bool,
    pub(super) audio_tts_preview_error: Option<String>,
    pub(super) audio_tts_error: Option<String>,
    pub(super) audio_tts_notice: Option<String>,
    pub(super) audio_tts_prepare_requested: bool,
    pub(super) audio_tts_insert_requested: bool,
    pub(super) audio_tts_candidate_mode: bool,
    pub(super) audio_tts_candidate_replace_clip_id: Option<String>,
    pub(super) voiceover_candidate_drafts: BTreeMap<String, VoiceoverCandidateDraft>,
    pub(super) audio_tts_workflow: AudioTtsWorkflow,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct AudioTtsVariant {
    pub(super) profile: String,
    pub(super) request_id: String,
    pub(super) path: String,
    pub(super) duration_us: Option<i64>,
    pub(super) receipt: serde_json::Value,
    pub(super) settings: BTreeMap<String, i32>,
    pub(super) listened: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AudioTtsVoiceApproval {
    pub(super) project_id: String,
    pub(super) voice: String,
    pub(super) language: String,
    pub(super) profile: String,
    pub(super) settings: BTreeMap<String, i32>,
    pub(super) audition_request_id: String,
}

impl AudioTtsVoiceApproval {
    pub(super) fn matches(
        &self,
        project_id: &str,
        voice: &str,
        language: &str,
        profile: &str,
        settings: &BTreeMap<String, i32>,
    ) -> bool {
        self.project_id == project_id
            && self.voice == voice
            && self.language == language
            && self.profile == profile
            && &self.settings == settings
    }
}

impl EditingStudioUiState {
    pub(super) fn audio_tts_all_variants_listened(&self) -> bool {
        self.audio_tts_variants.len() == 4
            && self
                .audio_tts_variants
                .iter()
                .all(|variant| variant.listened)
    }

    pub(super) fn audio_tts_can_be_approved(&self) -> bool {
        if self.audio_tts_result_purpose == "audition" && !self.audio_tts_variants.is_empty() {
            self.audio_tts_all_variants_listened()
        } else {
            self.audio_tts_preview_completed
                && self
                    .audio_tts_result_path
                    .as_deref()
                    .is_some_and(|result_path| {
                        self.audio_tts_preview_source_path.as_deref() == Some(result_path)
                    })
        }
    }

    pub(super) fn selected_audio_tts_variant(&self) -> Option<&AudioTtsVariant> {
        self.audio_tts_variants
            .iter()
            .find(|variant| variant.profile == self.audio_tts_profile)
    }

    pub(super) fn audio_tts_result_matches_request(&self) -> bool {
        if self.audio_tts_result_purpose == "audition" && !self.audio_tts_variants.is_empty() {
            return self.selected_audio_tts_variant().is_some_and(|variant| {
                self.audio_tts_result_request_id.as_deref() == Some(variant.request_id.as_str())
                    && self.audio_tts_result_path.as_deref() == Some(variant.path.as_str())
                    && self.audio_tts_request_id.is_some()
            });
        }
        self.audio_tts_result_request_id == self.audio_tts_request_id
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum AudioTtsStatus {
    #[default]
    Idle,
    Preflight,
    Generating,
    Ready,
    Error,
}

#[derive(Clone, Debug, Default)]
pub(super) struct AudioTtsWorkflow {
    pub(super) preflight_plan_sent: bool,
    pub(super) preflight_run_sent: bool,
    pub(super) generate_plan_sent: bool,
    pub(super) generate_approval_sent: bool,
    pub(super) generate_run_sent: bool,
    pub(super) receipt_wait_started_at: Option<Instant>,
}

#[derive(Default)]
pub(super) struct AudioTtsDuoWorkflow {
    pub(super) enabled: bool,
    pub(super) manifest_path: String,
    pub(super) role_summary: Vec<String>,
    pub(super) manifest_picker_rx: Option<Receiver<Option<PathBuf>>>,
    pub(super) start_requested: bool,
    pub(super) active: bool,
    pub(super) project_id: String,
    pub(super) plan_sent: bool,
    pub(super) approval_sent: bool,
    pub(super) run_sent: bool,
    pub(super) pending_result_request_id: Option<String>,
    pub(super) result_refresh_attempts: u8,
}

#[cfg(test)]
mod tts_audition_approval_tests {
    use super::{AudioTtsVariant, EditingStudioUiState};

    fn variant(profile: &str, listened: bool) -> AudioTtsVariant {
        AudioTtsVariant {
            profile: profile.to_owned(),
            request_id: format!("request-{profile}"),
            path: format!("{profile}.mp3"),
            duration_us: Some(1_000_000),
            receipt: serde_json::Value::Null,
            settings: std::collections::BTreeMap::new(),
            listened,
        }
    }

    #[test]
    fn batch_approval_requires_each_of_the_four_auditions_to_finish() {
        let mut state = EditingStudioUiState {
            audio_tts_result_purpose: "audition".to_owned(),
            audio_tts_preview_completed: true,
            audio_tts_variants: vec![
                variant("natural", true),
                variant("warm", true),
                variant("clear", true),
                variant("dynamic", false),
            ],
            ..Default::default()
        };

        assert!(!state.audio_tts_can_be_approved());
        state.audio_tts_variants[3].listened = true;
        state.audio_tts_preview_completed = false;
        assert!(state.audio_tts_all_variants_listened());
        assert!(state.audio_tts_can_be_approved());
    }

    #[test]
    fn single_legacy_audition_still_requires_a_complete_preview() {
        let mut state = EditingStudioUiState {
            audio_tts_result_purpose: "audition".to_owned(),
            audio_tts_result_path: Some("audition.mp3".to_owned()),
            ..Default::default()
        };
        assert!(!state.audio_tts_can_be_approved());
        state.audio_tts_preview_completed = true;
        assert!(!state.audio_tts_can_be_approved());
        state.audio_tts_preview_source_path = Some("stale-audition.mp3".to_owned());
        assert!(!state.audio_tts_can_be_approved());
        state.audio_tts_preview_source_path = Some("audition.mp3".to_owned());
        assert!(state.audio_tts_can_be_approved());
    }
}

#[cfg(test)]
mod composition_player_view_tests {
    use super::EditingStudioView;

    #[test]
    fn script_visuals_uses_the_shared_composition_player() {
        assert!(EditingStudioView::ScriptVisuals.uses_composition_player());
        assert!(EditingStudioView::MontageVideo.uses_composition_player());
        assert!(EditingStudioView::Timeline.uses_composition_player());
        assert!(EditingStudioView::TextAudioWorkshop.uses_composition_player());
        assert!(EditingStudioView::AudioWorkshop.uses_composition_player());
        assert!(!EditingStudioView::FrameReview.uses_composition_player());
        assert!(!EditingStudioView::VideoReview.uses_composition_player());
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextAudioTimelineDrag {
    pub(super) item_id: String,
    pub(super) row: usize,
    pub(super) mode: TextAudioTimelineDragMode,
    pub(super) clip_id: Option<String>,
    pub(super) passage_id: Option<String>,
    pub(super) initial_start_us: i64,
    pub(super) initial_end_us: i64,
    pub(super) press_origin_x: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TextAudioTimelineDragMode {
    Move,
    TrimStart,
    TrimEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VideoAbPatternUi {
    Regular,
    Asymmetric,
    Crescendo,
}

impl Default for VideoAbPatternUi {
    fn default() -> Self {
        Self::Regular
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VideoAbAudioModeUi {
    Mute,
    KeepAudioA,
    Alternate,
}

impl Default for VideoAbAudioModeUi {
    fn default() -> Self {
        Self::Mute
    }
}

pub(super) struct VideoAbAssemblyUiState {
    pub(super) active: bool,
    pub(super) project_id: Option<String>,
    pub(super) composition_id: Option<String>,
    pub(super) clip_a_id: Option<String>,
    pub(super) clip_b_id: Option<String>,
    pub(super) message: Option<String>,
    pub(super) pattern: VideoAbPatternUi,
    pub(super) duration_a_seconds: f32,
    pub(super) duration_b_seconds: f32,
    pub(super) audio_mode: VideoAbAudioModeUi,
}

impl Default for VideoAbAssemblyUiState {
    fn default() -> Self {
        Self {
            active: false,
            project_id: None,
            composition_id: None,
            clip_a_id: None,
            clip_b_id: None,
            message: None,
            pattern: VideoAbPatternUi::Regular,
            duration_a_seconds: 3.0,
            duration_b_seconds: 1.5,
            audio_mode: VideoAbAudioModeUi::Mute,
        }
    }
}

impl VideoAbAssemblyUiState {
    pub(super) fn begin(&mut self, project_id: &str, composition_id: &str) {
        *self = Self {
            active: true,
            project_id: Some(project_id.to_owned()),
            composition_id: Some(composition_id.to_owned()),
            ..Self::default()
        };
    }

    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn to_options(&self) -> crate::editing_studio::VideoAbOptions {
        let pattern = match self.pattern {
            VideoAbPatternUi::Regular => crate::editing_studio::VideoAbPattern::Regular,
            VideoAbPatternUi::Asymmetric => crate::editing_studio::VideoAbPattern::Asymmetric,
            VideoAbPatternUi::Crescendo => crate::editing_studio::VideoAbPattern::Crescendo,
        };
        let duration_a_us =
            ((self.duration_a_seconds.max(0.2) * 1_000_000.0).round() as i64).max(100_000);
        let duration_b_us =
            ((self.duration_b_seconds.max(0.2) * 1_000_000.0).round() as i64).max(100_000);
        let audio_mode = match self.audio_mode {
            VideoAbAudioModeUi::Mute => crate::editing_studio::VideoAbAudioMode::Mute,
            VideoAbAudioModeUi::KeepAudioA => crate::editing_studio::VideoAbAudioMode::KeepAudioA,
            VideoAbAudioModeUi::Alternate => crate::editing_studio::VideoAbAudioMode::Alternate,
        };
        crate::editing_studio::VideoAbOptions {
            pattern,
            duration_a_us,
            duration_b_us,
            audio_mode,
        }
    }

    pub(super) fn reset_if_context_changed(
        &mut self,
        project_id: &str,
        composition_id: &str,
    ) -> bool {
        if self.active
            && (self.project_id.as_deref() != Some(project_id)
                || self.composition_id.as_deref() != Some(composition_id))
        {
            self.reset();
            true
        } else {
            false
        }
    }
}

pub(super) struct CreativeProposalPreviewSession {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) set_id: String,
    pub(super) proposal_id: String,
    pub(super) run_id: String,
    pub(super) start_us: i64,
    pub(super) end_us: i64,
    pub(super) playback_composition: crate::editing_studio::Composition,
}

impl EditingStudioUiState {
    pub(super) fn resolved_audio_tts_test_excerpt(&self) -> String {
        self.audio_tts_test_excerpt
            .clone()
            .unwrap_or_else(|| self.audio_tts_text.chars().take(1_500).collect())
    }

    pub(super) fn studio_view_visibility_override(
        &self,
        project_id: &str,
        view: EditingStudioView,
    ) -> Option<bool> {
        self.studio_view_visibility_overrides
            .get(project_id)
            .and_then(|overrides| overrides.get(&view))
            .copied()
    }

    pub(super) fn set_studio_view_visibility_override(
        &mut self,
        project_id: &str,
        view: EditingStudioView,
        visible: bool,
    ) {
        if project_id.trim().is_empty() {
            return;
        }
        self.studio_view_visibility_overrides
            .entry(project_id.to_owned())
            .or_default()
            .insert(view, visible);
    }

    pub(super) fn clear_studio_view_visibility_overrides(&mut self, project_id: &str) {
        self.studio_view_visibility_overrides.remove(project_id);
    }
}

pub(super) struct WorkspaceUiState {
    pub(super) motion_workspace: crate::motion::Workspace,
    pub(super) motion_io: super::motion_ui::MotionUiIoState,
    pub(super) motion_template_workspace: crate::motion_templates::Workspace,
    pub(super) sites_workspace: crate::sites::Workspace,
    pub(super) webview_host: crate::webview_host::EmbeddedWebViewHost,
    pub(super) tools_web_workspace: crate::tools_web_workspace::Workspace,
    pub(super) editing_studio: crate::editing_studio::Workspace,
    pub(super) editing_studio_ui: EditingStudioUiState,
    pub(super) hyperframes_studio: crate::hyperframes_studio::Workspace,
    pub(super) pending_screen_after_tools: Option<Screen>,
    pub(super) pending_tab_after_tools: Option<usize>,
    pub(super) pending_close_tab_after_tools: Option<usize>,
    pub(super) pending_browser_surface_after_tools: Option<BrowserSurface>,
    pub(super) pending_studio_preview: Option<PendingStudioPreview>,
    pub(super) pending_broll_assembly: Option<PendingBrollAssembly>,
    pub(super) pending_canvas_renderer_command: Option<PendingCanvasRendererCommand>,
    pub(super) canvas_renderer_lease: Option<CanvasRendererLease>,
    pub(super) canvas_renderer_prepared: bool,
    pub(super) canvas_renderer_quarantined_run_id: Option<String>,
    pub(super) canvas_renderer_prepare_error: Option<String>,
    pub(super) pending_studio_return_after_render: Option<(String, String, String)>,
    pub(super) wait_for_tools_render_frame: bool,
    pub(super) proposal_preview_restore: Option<ProposalPreviewRestore>,
    pub(super) panel: crate::work_panel::Workspace,
}

pub(super) struct PendingStudioPreview {
    pub(super) request: crate::agent_runtime::contract::Request,
    pub(super) deadline: Instant,
}

pub(super) struct PendingBrollAssembly {
    pub(super) request: crate::agent_runtime::contract::Request,
    pub(super) deadline: Instant,
    pub(super) receiver: Receiver<Result<crate::editing_studio::PreparedBrollAssembly, String>>,
    pub(super) scaling_mode: crate::editing_studio::VideoScalingMode,
}

pub(super) struct PendingCanvasRendererCommand {
    pub(super) request: crate::agent_runtime::contract::Request,
    pub(super) deadline: Instant,
    pub(super) project_id: String,
    pub(super) lease_id: String,
    pub(super) owner_run_id: String,
    pub(super) kind: PendingCanvasRendererCommandKind,
}

pub(super) enum PendingCanvasRendererCommandKind {
    Authorize { url: String },
    Release,
}

pub(super) struct CanvasRendererLease {
    pub(super) project_id: String,
    pub(super) lease_id: String,
    pub(super) owner_run_id: Option<String>,
    pub(super) authorized_url: Option<String>,
    pub(super) deadline: Instant,
}

/// Composition d'origine à restaurer quand le rendu d'une variante de
/// proposition se termine, échoue ou est annulé.
#[derive(Clone)]
pub(super) struct ProposalPreviewRestore {
    pub(super) run_id: String,
    pub(super) original: crate::editing_studio::Composition,
}

impl TrackContentApp {
    pub fn new() -> Self {
        // Resolve the process-stable FFmpeg location before any frame can ask
        // for it; later failures are still returned by ffmpeg_executable().
        let _ = Self::ffmpeg_executable();
        let mut app = match catalog::load_recipes() {
            Ok(recipes) => Self {
                shell: ShellUiState {
                    recipes: recipes,
                    selected_recipe: 0,
                    production_stage: 0,
                    screen: Screen::EditingStudio,
                    browser_surface: BrowserSurface::Navigator,
                    last_native_screen: Screen::EditingStudio,
                    browser_return_tab: None,
                    ui_density: crate::ui_theme::Density::Standard,
                    ui_appearance: crate::ui_theme::Appearance::Auto,
                    browser_restore_tabs: true,
                    settings_feedback: None,
                    settings_io: super::workspace_screens_ui::SettingsIoState::default(),
                    layout_feedback: None,
                    layout_preferences: crate::layout::LayoutPreferences::default(),
                    layout_preferences_dirty: false,
                    layout_save_attempts: 0,
                    layout_save_retry_at: None,
                    layout_save_rx: None,
                    layout_save_generation: 0,
                    active_context_signature: None,
                    context_notification_started_at: None,
                    context_notification_until: None,
                    context_notification_text: String::new(),
                    context_popover_pinned: false,
                    context_hover_suppressed: false,
                    context_hover_until: None,
                    context_popup_rect: None,
                    primary_section_popup_open: false,
                    active_project_selector_popup_open: false,
                    project_panel_open: true,
                    #[cfg(windows)]
                    project_panel_interaction:
                        super::project_selector_ui::ProjectPanelInteraction::default(),
                    editing_studio_compact_layout: false,
                    editing_studio_project_dock_initialized: false,
                    project_selector_search_query: String::new(),
                    project_selector_popup_was_open: false,
                    open_tabs: vec![
                        WorkspaceTab::for_screen(Screen::EditingStudio),
                        WorkspaceTab::for_screen(Screen::Home),
                        WorkspaceTab::for_screen(Screen::Browser),
                    ],
                    active_tab_index: 0,
                    selected_tool_id: "speech".to_owned(),
                    selected_reference_id: String::new(),
                    module_search: String::new(),
                    module_action_id: String::new(),
                    project_id: String::new(),
                    draft_id: String::new(),
                    project_title: String::new(),
                    brief: String::new(),
                    input_values: BTreeMap::new(),
                    review_notes: BTreeMap::new(),
                    current_plan: None,
                    history: Vec::new(),
                    home_snapshot_project_id: "<unloaded>".to_owned(),
                    home_snapshot_refreshed_at: None,
                    home_latest_plan: None,
                    operations_search: String::new(),
                    operations_status: "Tous".to_owned(),
                    operations_source: "Tout".to_owned(),
                    operations_selection: String::new(),
                    operations: Vec::new(),
                    artifacts: Vec::new(),
                    error: None,
                    notice: None,
                    worker_rx: None,
                    worker_active: false,
                    worker_plan_context: None,
                },
                dossier: DossierUiState {
                    store: None,
                    initialized: false,
                    entries: Vec::new(),
                    selected_id: String::new(),
                    view: None,
                    active_document: "Info.md".to_owned(),
                    users_draft: String::new(),
                    users_drafts: std::collections::HashMap::new(),
                    reload_confirmation: false,
                    export_path: String::new(),
                    conflict: None,
                    search: String::new(),
                    group_by_type: false,
                    import_path: String::new(),
                    import_preview: None,
                    import_report: None,
                    import_rx: None,
                    import_control: None,
                    import_busy: false,
                    import_status: None,
                    create_preview: None,
                    reference_name: String::new(),
                    reference_content: String::new(),
                    error: None,
                    notice: None,
                },
                project_catalog: ProjectCatalogUiState {
                    projects: Vec::new(),
                    archived_projects: Vec::new(),
                    registry_projects: Vec::new(),
                    archived_registry_projects: Vec::new(),
                    creation_open: false,
                    creation_title: String::new(),
                    creation_preview: None,
                    creation_rx: None,
                    registry_sync_run_id: None,
                    registry_sync_starting: false,
                    registry_sync_state: ProjectRegistrySyncUiState::Pending,
                    registry_sync_status: "Synchronisation automatique en attente.".to_owned(),
                    next_registry_sync: Instant::now(),
                    registry_generation: 0,
                    registry_refresh_rx: None,
                    registry_refresh_requested: false,
                    registry_refresh_error: None,
                    registry_refresh_retry_at: None,
                    registry_sync_receipt: None,
                    registry_refresh_context: None,
                    active_project_save: super::project_state::ActiveProjectSaveState::default(),
                    import_io: super::project_state::ProjectImportIoState::default(),
                    d1_source_path: String::new(),
                    d1_preview: None,
                    d1_report: None,
                    browser_export_path: String::new(),
                    browser_preview: None,
                    browser_report: None,
                    gallery_project_id: String::new(),
                    gallery_operation_id: None,
                    gallery_entries: Vec::new(),
                    gallery_operations: Vec::new(),
                    gallery_rx: None,
                    gallery_action_rx: None,
                    gallery_action_error: None,
                    gallery_generation: 0,
                    gallery_active_request: None,
                    gallery_pending_request: None,
                    gallery_error: None,
                    gallery_search: String::new(),
                    gallery_type_filter: "Tout".to_owned(),
                    gallery_source_filter: "Tout".to_owned(),
                    gallery_details_entry: None,
                    gallery_textures: BTreeMap::new(),
                },
                artifacts: ArtifactUiState {
                    io: super::artifact_preview_ui::ArtifactIoState::default(),
                    player: VideoPreviewPlayer::default(),
                    video_preview_name: None,
                    video_preview_project_id: String::new(),
                    video_preview_loading: false,
                    video_preview_error: None,
                    jobs: ArtifactJobs::default(),
                    job_project: String::new(),
                    image_project: String::new(),
                    image_preview_artifact_id: String::new(),
                    image_preview_tool_id: String::new(),
                    job_status: None,
                    text: None,
                    image_preview: None,
                    audio_preview_name: None,
                    audio_preview_loading: false,
                    audio_preview_receiver: None,
                    audio_preview_wav_path: None,
                    audio_preview_error: None,
                    audio_preview_notice: None,
                    audio_player: crate::audio_preview::AudioPlayer::default(),
                },
                media_viewer: MediaViewerUiState {
                    io: super::media_viewer_ui::MediaViewerIoState::default(),
                    open: false,
                    path: None,
                    image_texture: None,
                    player: VideoPreviewPlayer::default(),
                    video_duration_ms: None,
                    video_duration_rx: None,
                    video_duration_error: None,
                    video_duration_limited: false,
                    error: None,
                },
                scripts: ScriptUiState {
                    artifact_io: super::script_ui::ScriptArtifactIoState::default(),
                    bridge: None,
                    catalog: Vec::new(),
                    history: Vec::new(),
                    stage: 0,
                    family_filter: "Tout".to_owned(),
                    search: String::new(),
                    history_search: String::new(),
                    selected_id: String::new(),
                    inputs: BTreeMap::new(),
                    plan: None,
                    plan_pending: false,
                    plan_project_id: String::new(),
                    run: None,
                    pending_approval: None,
                    approval_sequence: 0,
                    pending_approval_request_id: None,
                    write_confirmed: false,
                    catalog_requested: false,
                    next_status_poll: Instant::now(),
                },
                capture: CaptureUiState {
                    caption_conversion_generation: 0,
                    caption_conversion_context_project_id: String::new(),
                    caption_conversion_context_run_id: String::new(),
                    caption_conversion_context_run_project_id: String::new(),
                    caption_conversion_context_script_id: String::new(),
                    caption_conversion_context_draft_id: String::new(),
                    caption_conversion_loading: false,
                    caption_conversion_rx: None,
                    caption_conversion_result: None,
                    caption_conversion_report_path: None,
                    caption_conversion_backup_path: None,
                    caption_conversion_loaded_run_id: String::new(),
                    caption_conversion_result_error: None,
                    caption_conversion_retry_context: None,
                    desktop_open_rx: None,
                    desktop_open_generation: 0,
                    desktop_open_pending: false,
                    desktop_open_error: None,
                },
                capcut: CapCutUiState {
                    io: super::capcut_ui::CapCutIoState::default(),
                    audit_report: None,
                    audit_report_path: None,
                    audit_loading: false,
                    audit_started_at: None,
                    audit_requested_context: None,
                    audit_error: None,
                    audit_notice: None,
                    history_search: String::new(),
                    templates: Vec::new(),
                    templates_loaded: false,
                    template_name: String::new(),
                    template_steps: vec!["fondu-panneau".to_owned()],
                    editing_template_id: String::new(),
                    pending_template_delete: String::new(),
                    cut_selected: 1,
                    cut_note: String::new(),
                    cut_notes: BTreeMap::new(),
                    notes_scope: String::new(),
                    preview_loading: false,
                    preview_started_at: None,
                    preview_context: None,
                    preview_paths: None,
                    preview_textures: None,
                    preview_error: None,
                },
                frame_animation: FrameAnimationUiState {
                    io: None,
                    loaded_project_id: String::new(),
                    report: None,
                    preflight: None,
                    selected_ids: BTreeSet::new(),
                    session: None,
                    render: None,
                    insert_result: None,
                    templates: crate::frame_animation::FrameAnimationTemplate::builtins(),
                    template: crate::frame_animation::FrameAnimationTemplate::builtins()[0].clone(),
                    mode: "single".to_owned(),
                    capture_density: "auto".to_owned(),
                    capture_count: 30,
                    duration: 5,
                    audio: false,
                    insert_at: "end".to_owned(),
                    insert_time: 0.0,
                    output_title: String::new(),
                    selected_capture: 0,
                    capture_artifacts: Vec::new(),
                    registered_run_id: String::new(),
                    error: None,
                    notice: None,
                    import_path: String::new(),
                    export_path: String::new(),
                    save_path: String::new(),
                    preview: None,
                    preview_pending_ref: None,
                },
                hyperframes: HyperFramesUiState {
                    io: super::hyperframes_ui::HyperFramesUiIoState::default(),
                    registered_run_id: String::new(),
                    error: None,
                    notice: None,
                    progress: None,
                    progress_poll_at: Instant::now(),
                },
                voice: VoiceTtsState {
                    io: super::voice_tts::VoiceTtsIoState::default(),
                    tts_result_io: super::voice_result_io::VoiceTtsResultIoState::default(),
                    tts_text: String::new(),
                    tts_purpose: "audition".to_owned(),
                    tts_candidate_mode: false,
                    tts_approved_audition_request_id: None,
                    tts_language: "auto".to_owned(),
                    tts_voice: VOICE_TTS_DEFAULT_VOICE.to_owned(),
                    tts_profile: "natural".to_owned(),
                    tts_settings: voice_tts_default_settings(),
                    tts_loaded_project_id: String::new(),
                    tts_request_path: None,
                    tts_request_id: String::new(),
                    tts_request_sha256: String::new(),
                    tts_request_stale: false,
                    tts_preflight: None,
                    tts_audition_history: Vec::new(),
                    tts_approved_signature: None,
                    tts_error: None,
                },
                audacity: AudacityUiState {
                    io: super::audacity_ui::AudacityUiIoState::default(),
                    comparison: audacity_comparison_ui::AudacityComparisonState::default(),
                    loaded_project_id: String::new(),
                    project_path: String::new(),
                    app_version: "3.7.x".to_owned(),
                    project_info: None,
                    link_preflight: None,
                    link_status: None,
                    watch_status: None,
                    run_files_result: None,
                    capcut_preflight: None,
                    selected_track_id: String::new(),
                    selected_run_id: String::new(),
                    variant_profile: String::new(),
                    approved_variant_profile: String::new(),
                    audio_approved: false,
                    transcription_approved: false,
                    replace_existing: false,
                    last_workflow_run_signature: String::new(),
                    watch_poll_plan_pending: None,
                    next_watch_poll: Instant::now(),
                },
                speech: SpeechUiState {
                    io: super::speech_ui::SpeechUiIoState::default(),
                    review: crate::speech::ReviewRequest::empty(),
                    import_path: String::new(),
                    search: String::new(),
                    error: None,
                    notice: None,
                    sources: Vec::new(),
                    selected_media_id: String::new(),
                    preview_timestamp: 0.0,
                    preview_image: None,
                    preview_texture: None,
                    preview_error: None,
                    loaded_context: String::new(),
                    preflight: None,
                    registered_runs: BTreeSet::new(),
                    action_request_sha256: String::new(),
                },
                media: MediaUiState {
                    records: Vec::new(),
                    loaded_project_id: String::new(),
                    loaded_revision: 0,
                    load_rx: None,
                    loading_project_id: None,
                    load_failed_project_id: None,
                    dirty: false,
                    error: None,
                    notice: None,
                    origin_filter: "all".to_owned(),
                    classification_filter: "all".to_owned(),
                    detail_filter: "all".to_owned(),
                    surface_filter: "all".to_owned(),
                    treatment_filter: "all".to_owned(),
                    search_query: String::new(),
                    capcut_inspection_report: None,
                    capcut_inspection_run_id: String::new(),
                },
                vectorize: VectorizeUiState {
                    io: super::vectorize_ui::VectorizeUiIoState::default(),
                    sources_report: None,
                    loaded_project_id: String::new(),
                    selected_media_id: String::new(),
                    profile: "illustration-couleur".to_owned(),
                    prompt: String::new(),
                    preview: None,
                    error: None,
                    notice: None,
                    loading: false,
                    request_started_at: None,
                    preflight: None,
                    job_id: String::new(),
                    result: None,
                    registered_runs: BTreeSet::new(),
                    progress: None,
                    progress_poll_at: Instant::now(),
                },
                workspaces: WorkspaceUiState {
                    motion_workspace: crate::motion::Workspace::default(),
                    motion_io: super::motion_ui::MotionUiIoState::default(),
                    motion_template_workspace: crate::motion_templates::Workspace::default(),
                    sites_workspace: crate::sites::Workspace::default(),
                    webview_host: crate::webview_host::EmbeddedWebViewHost::default(),
                    tools_web_workspace: crate::tools_web_workspace::Workspace::default(),
                    editing_studio: crate::editing_studio::Workspace::default(),
                    editing_studio_ui: EditingStudioUiState::default(),
                    hyperframes_studio: crate::hyperframes_studio::Workspace::default(),
                    pending_screen_after_tools: None,
                    pending_tab_after_tools: None,
                    pending_close_tab_after_tools: None,
                    pending_browser_surface_after_tools: None,
                    pending_studio_preview: None,
                    pending_broll_assembly: None,
                    pending_canvas_renderer_command: None,
                    canvas_renderer_lease: None,
                    canvas_renderer_prepared: false,
                    canvas_renderer_quarantined_run_id: None,
                    canvas_renderer_prepare_error: None,
                    pending_studio_return_after_render: None,
                    wait_for_tools_render_frame: false,
                    proposal_preview_restore: None,
                    panel: crate::work_panel::Workspace::default(),
                },
                operations_refresh: super::run_state::OperationsRefreshState::default(),
                #[cfg(feature = "gui-diagnostics")]
                diagnostic_open_project_picker: false,
                #[cfg(feature = "gui-diagnostics")]
                diagnostic_skip_composition_player: false,
            },
            Err(error) => Self {
                shell: ShellUiState {
                    recipes: Vec::new(),
                    selected_recipe: 0,
                    production_stage: 0,
                    screen: Screen::EditingStudio,
                    browser_surface: BrowserSurface::Navigator,
                    last_native_screen: Screen::EditingStudio,
                    browser_return_tab: None,
                    ui_density: crate::ui_theme::Density::Standard,
                    ui_appearance: crate::ui_theme::Appearance::Auto,
                    browser_restore_tabs: true,
                    settings_feedback: None,
                    settings_io: super::workspace_screens_ui::SettingsIoState::default(),
                    layout_feedback: None,
                    layout_preferences: crate::layout::LayoutPreferences::default(),
                    layout_preferences_dirty: false,
                    layout_save_attempts: 0,
                    layout_save_retry_at: None,
                    layout_save_rx: None,
                    layout_save_generation: 0,
                    active_context_signature: None,
                    context_notification_started_at: None,
                    context_notification_until: None,
                    context_notification_text: String::new(),
                    context_popover_pinned: false,
                    context_hover_suppressed: false,
                    context_hover_until: None,
                    context_popup_rect: None,
                    primary_section_popup_open: false,
                    active_project_selector_popup_open: false,
                    project_panel_open: true,
                    #[cfg(windows)]
                    project_panel_interaction:
                        super::project_selector_ui::ProjectPanelInteraction::default(),
                    editing_studio_compact_layout: false,
                    editing_studio_project_dock_initialized: false,
                    project_selector_search_query: String::new(),
                    project_selector_popup_was_open: false,
                    open_tabs: vec![
                        WorkspaceTab::for_screen(Screen::EditingStudio),
                        WorkspaceTab::for_screen(Screen::Home),
                        WorkspaceTab::for_screen(Screen::Browser),
                    ],
                    active_tab_index: 0,
                    selected_tool_id: "speech".to_owned(),
                    selected_reference_id: String::new(),
                    module_search: String::new(),
                    module_action_id: String::new(),
                    project_id: String::new(),
                    draft_id: String::new(),
                    project_title: String::new(),
                    brief: String::new(),
                    input_values: BTreeMap::new(),
                    review_notes: BTreeMap::new(),
                    current_plan: None,
                    history: Vec::new(),
                    home_snapshot_project_id: "<unloaded>".to_owned(),
                    home_snapshot_refreshed_at: None,
                    home_latest_plan: None,
                    operations_search: String::new(),
                    operations_status: "Tous".to_owned(),
                    operations_source: "Tout".to_owned(),
                    operations_selection: String::new(),
                    operations: Vec::new(),
                    artifacts: Vec::new(),
                    error: Some(error),
                    notice: None,
                    worker_rx: None,
                    worker_active: false,
                    worker_plan_context: None,
                },
                dossier: DossierUiState {
                    store: None,
                    initialized: false,
                    entries: Vec::new(),
                    selected_id: String::new(),
                    view: None,
                    active_document: "Info.md".to_owned(),
                    users_draft: String::new(),
                    users_drafts: std::collections::HashMap::new(),
                    reload_confirmation: false,
                    export_path: String::new(),
                    conflict: None,
                    search: String::new(),
                    group_by_type: false,
                    import_path: String::new(),
                    import_preview: None,
                    import_report: None,
                    import_rx: None,
                    import_control: None,
                    import_busy: false,
                    import_status: None,
                    create_preview: None,
                    reference_name: String::new(),
                    reference_content: String::new(),
                    error: None,
                    notice: None,
                },
                project_catalog: ProjectCatalogUiState {
                    projects: Vec::new(),
                    archived_projects: Vec::new(),
                    registry_projects: Vec::new(),
                    archived_registry_projects: Vec::new(),
                    creation_open: false,
                    creation_title: String::new(),
                    creation_preview: None,
                    creation_rx: None,
                    registry_sync_run_id: None,
                    registry_sync_starting: false,
                    registry_sync_state: ProjectRegistrySyncUiState::Pending,
                    registry_sync_status: "Synchronisation automatique en attente.".to_owned(),
                    next_registry_sync: Instant::now(),
                    registry_generation: 0,
                    registry_refresh_rx: None,
                    registry_refresh_requested: false,
                    registry_refresh_error: None,
                    registry_refresh_retry_at: None,
                    registry_sync_receipt: None,
                    registry_refresh_context: None,
                    active_project_save: super::project_state::ActiveProjectSaveState::default(),
                    import_io: super::project_state::ProjectImportIoState::default(),
                    d1_source_path: String::new(),
                    d1_preview: None,
                    d1_report: None,
                    browser_export_path: String::new(),
                    browser_preview: None,
                    browser_report: None,
                    gallery_project_id: String::new(),
                    gallery_operation_id: None,
                    gallery_entries: Vec::new(),
                    gallery_operations: Vec::new(),
                    gallery_rx: None,
                    gallery_action_rx: None,
                    gallery_action_error: None,
                    gallery_generation: 0,
                    gallery_active_request: None,
                    gallery_pending_request: None,
                    gallery_error: None,
                    gallery_search: String::new(),
                    gallery_type_filter: "Tout".to_owned(),
                    gallery_source_filter: "Tout".to_owned(),
                    gallery_details_entry: None,
                    gallery_textures: BTreeMap::new(),
                },
                artifacts: ArtifactUiState {
                    io: super::artifact_preview_ui::ArtifactIoState::default(),
                    player: VideoPreviewPlayer::default(),
                    video_preview_name: None,
                    video_preview_project_id: String::new(),
                    video_preview_loading: false,
                    video_preview_error: None,
                    jobs: ArtifactJobs::default(),
                    job_project: String::new(),
                    image_project: String::new(),
                    image_preview_artifact_id: String::new(),
                    image_preview_tool_id: String::new(),
                    job_status: None,
                    text: None,
                    image_preview: None,
                    audio_preview_name: None,
                    audio_preview_loading: false,
                    audio_preview_receiver: None,
                    audio_preview_wav_path: None,
                    audio_preview_error: None,
                    audio_preview_notice: None,
                    audio_player: crate::audio_preview::AudioPlayer::default(),
                },
                media_viewer: MediaViewerUiState {
                    io: super::media_viewer_ui::MediaViewerIoState::default(),
                    open: false,
                    path: None,
                    image_texture: None,
                    player: VideoPreviewPlayer::default(),
                    video_duration_ms: None,
                    video_duration_rx: None,
                    video_duration_error: None,
                    video_duration_limited: false,
                    error: None,
                },
                scripts: ScriptUiState {
                    artifact_io: super::script_ui::ScriptArtifactIoState::default(),
                    bridge: None,
                    catalog: Vec::new(),
                    history: Vec::new(),
                    stage: 0,
                    family_filter: "Tout".to_owned(),
                    search: String::new(),
                    history_search: String::new(),
                    selected_id: String::new(),
                    inputs: BTreeMap::new(),
                    plan: None,
                    plan_pending: false,
                    plan_project_id: String::new(),
                    run: None,
                    pending_approval: None,
                    approval_sequence: 0,
                    pending_approval_request_id: None,
                    write_confirmed: false,
                    catalog_requested: false,
                    next_status_poll: Instant::now(),
                },
                capture: CaptureUiState {
                    caption_conversion_generation: 0,
                    caption_conversion_context_project_id: String::new(),
                    caption_conversion_context_run_id: String::new(),
                    caption_conversion_context_run_project_id: String::new(),
                    caption_conversion_context_script_id: String::new(),
                    caption_conversion_context_draft_id: String::new(),
                    caption_conversion_loading: false,
                    caption_conversion_rx: None,
                    caption_conversion_result: None,
                    caption_conversion_report_path: None,
                    caption_conversion_backup_path: None,
                    caption_conversion_loaded_run_id: String::new(),
                    caption_conversion_result_error: None,
                    caption_conversion_retry_context: None,
                    desktop_open_rx: None,
                    desktop_open_generation: 0,
                    desktop_open_pending: false,
                    desktop_open_error: None,
                },
                capcut: CapCutUiState {
                    io: super::capcut_ui::CapCutIoState::default(),
                    audit_report: None,
                    audit_report_path: None,
                    audit_loading: false,
                    audit_started_at: None,
                    audit_requested_context: None,
                    audit_error: None,
                    audit_notice: None,
                    history_search: String::new(),
                    templates: Vec::new(),
                    templates_loaded: false,
                    template_name: String::new(),
                    template_steps: vec!["fondu-panneau".to_owned()],
                    editing_template_id: String::new(),
                    pending_template_delete: String::new(),
                    cut_selected: 1,
                    cut_note: String::new(),
                    cut_notes: BTreeMap::new(),
                    notes_scope: String::new(),
                    preview_loading: false,
                    preview_started_at: None,
                    preview_context: None,
                    preview_paths: None,
                    preview_textures: None,
                    preview_error: None,
                },
                frame_animation: FrameAnimationUiState {
                    io: None,
                    loaded_project_id: String::new(),
                    report: None,
                    preflight: None,
                    selected_ids: BTreeSet::new(),
                    session: None,
                    render: None,
                    insert_result: None,
                    templates: crate::frame_animation::FrameAnimationTemplate::builtins(),
                    template: crate::frame_animation::FrameAnimationTemplate::builtins()[0].clone(),
                    mode: "single".to_owned(),
                    capture_density: "auto".to_owned(),
                    capture_count: 30,
                    duration: 5,
                    audio: false,
                    insert_at: "end".to_owned(),
                    insert_time: 0.0,
                    output_title: String::new(),
                    selected_capture: 0,
                    capture_artifacts: Vec::new(),
                    registered_run_id: String::new(),
                    error: None,
                    notice: None,
                    import_path: String::new(),
                    export_path: String::new(),
                    save_path: String::new(),
                    preview: None,
                    preview_pending_ref: None,
                },
                hyperframes: HyperFramesUiState {
                    io: super::hyperframes_ui::HyperFramesUiIoState::default(),
                    registered_run_id: String::new(),
                    error: None,
                    notice: None,
                    progress: None,
                    progress_poll_at: Instant::now(),
                },
                voice: VoiceTtsState {
                    io: super::voice_tts::VoiceTtsIoState::default(),
                    tts_result_io: super::voice_result_io::VoiceTtsResultIoState::default(),
                    tts_text: String::new(),
                    tts_purpose: "audition".to_owned(),
                    tts_candidate_mode: false,
                    tts_approved_audition_request_id: None,
                    tts_language: "auto".to_owned(),
                    tts_voice: VOICE_TTS_DEFAULT_VOICE.to_owned(),
                    tts_profile: "natural".to_owned(),
                    tts_settings: voice_tts_default_settings(),
                    tts_loaded_project_id: String::new(),
                    tts_request_path: None,
                    tts_request_id: String::new(),
                    tts_request_sha256: String::new(),
                    tts_request_stale: false,
                    tts_preflight: None,
                    tts_audition_history: Vec::new(),
                    tts_approved_signature: None,
                    tts_error: None,
                },
                audacity: AudacityUiState {
                    io: super::audacity_ui::AudacityUiIoState::default(),
                    comparison: audacity_comparison_ui::AudacityComparisonState::default(),
                    loaded_project_id: String::new(),
                    project_path: String::new(),
                    app_version: "3.7.x".to_owned(),
                    project_info: None,
                    link_preflight: None,
                    link_status: None,
                    watch_status: None,
                    run_files_result: None,
                    capcut_preflight: None,
                    selected_track_id: String::new(),
                    selected_run_id: String::new(),
                    variant_profile: String::new(),
                    approved_variant_profile: String::new(),
                    audio_approved: false,
                    transcription_approved: false,
                    replace_existing: false,
                    last_workflow_run_signature: String::new(),
                    watch_poll_plan_pending: None,
                    next_watch_poll: Instant::now(),
                },
                speech: SpeechUiState {
                    io: super::speech_ui::SpeechUiIoState::default(),
                    review: crate::speech::ReviewRequest::empty(),
                    import_path: String::new(),
                    search: String::new(),
                    error: None,
                    notice: None,
                    sources: Vec::new(),
                    selected_media_id: String::new(),
                    preview_timestamp: 0.0,
                    preview_image: None,
                    preview_texture: None,
                    preview_error: None,
                    loaded_context: String::new(),
                    preflight: None,
                    registered_runs: BTreeSet::new(),
                    action_request_sha256: String::new(),
                },
                media: MediaUiState {
                    records: Vec::new(),
                    loaded_project_id: String::new(),
                    loaded_revision: 0,
                    load_rx: None,
                    loading_project_id: None,
                    load_failed_project_id: None,
                    dirty: false,
                    error: None,
                    notice: None,
                    origin_filter: "all".to_owned(),
                    classification_filter: "all".to_owned(),
                    detail_filter: "all".to_owned(),
                    surface_filter: "all".to_owned(),
                    treatment_filter: "all".to_owned(),
                    search_query: String::new(),
                    capcut_inspection_report: None,
                    capcut_inspection_run_id: String::new(),
                },
                vectorize: VectorizeUiState {
                    io: super::vectorize_ui::VectorizeUiIoState::default(),
                    sources_report: None,
                    loaded_project_id: String::new(),
                    selected_media_id: String::new(),
                    profile: "illustration-couleur".to_owned(),
                    prompt: String::new(),
                    preview: None,
                    error: None,
                    notice: None,
                    loading: false,
                    request_started_at: None,
                    preflight: None,
                    job_id: String::new(),
                    result: None,
                    registered_runs: BTreeSet::new(),
                    progress: None,
                    progress_poll_at: Instant::now(),
                },
                workspaces: WorkspaceUiState {
                    motion_workspace: crate::motion::Workspace::default(),
                    motion_io: super::motion_ui::MotionUiIoState::default(),
                    motion_template_workspace: crate::motion_templates::Workspace::default(),
                    sites_workspace: crate::sites::Workspace::default(),
                    webview_host: crate::webview_host::EmbeddedWebViewHost::default(),
                    tools_web_workspace: crate::tools_web_workspace::Workspace::default(),
                    editing_studio: crate::editing_studio::Workspace::default(),
                    editing_studio_ui: EditingStudioUiState::default(),
                    hyperframes_studio: crate::hyperframes_studio::Workspace::default(),
                    pending_screen_after_tools: None,
                    pending_tab_after_tools: None,
                    pending_close_tab_after_tools: None,
                    pending_browser_surface_after_tools: None,
                    pending_studio_preview: None,
                    pending_broll_assembly: None,
                    pending_canvas_renderer_command: None,
                    canvas_renderer_lease: None,
                    canvas_renderer_prepared: false,
                    canvas_renderer_quarantined_run_id: None,
                    canvas_renderer_prepare_error: None,
                    pending_studio_return_after_render: None,
                    wait_for_tools_render_frame: false,
                    proposal_preview_restore: None,
                    panel: crate::work_panel::Workspace::default(),
                },
                operations_refresh: super::run_state::OperationsRefreshState::default(),
                #[cfg(feature = "gui-diagnostics")]
                diagnostic_open_project_picker: false,
                #[cfg(feature = "gui-diagnostics")]
                diagnostic_skip_composition_player: false,
            },
        };
        match Database::open().and_then(|mut database| database.recover_interrupted()) {
            Ok(0) => {}
            Ok(count) => {
                app.shell.notice = Some(format!(
                    "{count} exécution(s) interrompue(s) récupérée(s). Relance les contrôles pour les reprendre."
                ))
            }
            Err(error) if app.shell.error.is_none() => app.shell.error = Some(error),
            Err(_) => {}
        }
        if let Ok(mut database) = Database::open() {
            if let Err(error) = crate::sites::recover_interrupted(&mut database) {
                if app.shell.error.is_none() {
                    app.shell.error = Some(error);
                }
            }
        }
        app.refresh_projects();
        match Database::open() {
            Ok(database) => {
                match database.setting_text("active_project_id") {
                    Ok(Some(project_id)) => {
                        app.shell.project_id = project_id;
                    }
                    Ok(None) => {}
                    Err(error) if app.shell.error.is_none() => app.shell.error = Some(error),
                    Err(_) => {}
                }
                match database.setting_text("ui_density") {
                    Ok(density) => {
                        app.shell.ui_density =
                            crate::ui_theme::Density::from_setting(density.as_deref());
                    }
                    Err(error) => {
                        app.shell.settings_feedback = Some(format!(
                            "Impossible de lire la préférence d’affichage : {error}"
                        ));
                    }
                }
                match database.setting_text("ui_appearance") {
                    Ok(appearance) => {
                        app.shell.ui_appearance =
                            crate::ui_theme::Appearance::from_setting(appearance.as_deref());
                    }
                    Err(error) => {
                        app.shell.settings_feedback = Some(format!(
                            "Impossible de lire la préférence d’apparence : {error}"
                        ));
                    }
                }
                match database.setting_value("sites_browser_restore_tabs_v1") {
                    Ok(Some(Value::Bool(enabled))) => app.shell.browser_restore_tabs = enabled,
                    Ok(Some(_)) => {
                        app.shell.settings_feedback = Some(
                            "La préférence de restauration des onglets est illisible; la valeur activée est utilisée.".to_owned(),
                        );
                    }
                    Ok(None) => {}
                    Err(error) => {
                        app.shell.settings_feedback = Some(format!(
                            "Impossible de lire la préférence de restauration des onglets : {error}"
                        ));
                    }
                }
                match database.setting_value(crate::layout::LAYOUT_SETTING_KEY) {
                    Ok(Some(value)) => {
                        match serde_json::from_value::<crate::layout::LayoutPreferences>(value) {
                            Ok(preferences) if matches!(preferences.schema_version, 1 | 2 | 3) => {
                                let migration_required = preferences.schema_version != 3;
                                app.shell.layout_preferences = preferences.normalized();
                                app.shell.layout_preferences_dirty = migration_required;
                            }
                            Ok(_) => {
                                app.shell.layout_feedback = Some(Err(
                                    "La version des préférences de disposition n’est pas reconnue; les valeurs par défaut sont utilisées.".to_owned(),
                                ));
                            }
                            Err(error) => {
                                app.shell.layout_feedback = Some(Err(format!(
                                    "Les préférences de disposition sont illisibles; les valeurs par défaut sont utilisées : {error}"
                                )));
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        app.shell.layout_feedback = Some(Err(format!(
                            "Impossible de lire les préférences de disposition : {error}"
                        )));
                    }
                }
                match database
                    .setting_value(super::editing_studio_skills_ui::TEXT_MOTION_SKILLS_DELETED_KEY)
                {
                    Ok(Some(value)) => {
                        if let Ok(deleted) = serde_json::from_value::<BTreeSet<String>>(value) {
                            app.workspaces.editing_studio_ui.text_motion_skills_deleted = deleted;
                            app.workspaces.editing_studio_ui.text_motion_skills_loaded = true;
                        }
                    }
                    Ok(None) => {
                        app.workspaces.editing_studio_ui.text_motion_skills_loaded = true;
                    }
                    Err(error) => {
                        eprintln!("Impossible de lire les cartes motion supprimées : {error}");
                    }
                }
                match database.setting_value(
                    super::editing_studio_skills_ui::VIDEO_MONTAGE_SKILLS_DELETED_KEY,
                ) {
                    Ok(Some(value)) => {
                        if let Ok(deleted) = serde_json::from_value::<BTreeSet<String>>(value) {
                            app.workspaces
                                .editing_studio_ui
                                .video_montage_skills_deleted = deleted;
                            app.workspaces.editing_studio_ui.video_montage_skills_loaded = true;
                        }
                    }
                    Ok(None) => {
                        app.workspaces.editing_studio_ui.video_montage_skills_loaded = true;
                    }
                    Err(error) => {
                        eprintln!(
                            "Impossible de lire les cartes montage vidéo supprimées : {error}"
                        );
                    }
                }
                match database
                    .setting_value(super::editing_studio_skills_ui::AUDIO_SKILLS_DELETED_KEY)
                {
                    Ok(Some(value)) => {
                        if let Ok(deleted) = serde_json::from_value::<BTreeSet<String>>(value) {
                            app.workspaces.editing_studio_ui.audio_skills_deleted = deleted;
                            app.workspaces.editing_studio_ui.audio_skills_loaded = true;
                        }
                    }
                    Ok(None) => {
                        app.workspaces.editing_studio_ui.audio_skills_loaded = true;
                    }
                    Err(error) => {
                        eprintln!("Impossible de lire les cartes audio supprimées : {error}");
                    }
                }
            }
            Err(error) if app.shell.error.is_none() => app.shell.error = Some(error),
            Err(_) => {}
        }
        if let Err(error) = app
            .workspaces
            .sites_workspace
            .set_restore_browser_tabs_enabled(app.shell.browser_restore_tabs)
        {
            app.shell.settings_feedback = Some(error);
        }
        let startup_panel_layout_changed = app.shell.layout_preferences.panel_visible
            || app.shell.layout_preferences.panel_dock != crate::layout::DockPosition::Right;
        app.shell.layout_preferences.panel_visible = false;
        app.shell.layout_preferences.panel_dock = crate::layout::DockPosition::Right;
        app.shell.layout_preferences_dirty |= startup_panel_layout_changed;
        match crate::script_bridge::ScriptBridge::start() {
            Ok(bridge) => {
                app.scripts.bridge = Some(bridge);
            }
            Err(error) => {
                app.shell.notice = Some(format!(
                    "Le registre des scripts agents n’est pas disponible : {error}"
                ))
            }
        }
        // GUI fixtures can choose the exact startup workspace used by browser
        // visibility regressions without changing normal user defaults.
        if std::env::var("TRACK_GUI_PROJECT_STATE").as_deref() == Ok("empty") {
            match std::env::var("TRACK_GUI_INITIAL_SCREEN").as_deref() {
                Ok("home") => {
                    app.shell.screen = Screen::Home;
                    app.shell.last_native_screen = Screen::Home;
                    if let Some(index) = app
                        .shell
                        .open_tabs
                        .iter()
                        .position(|tab| tab.screen == Screen::Home)
                    {
                        app.shell.active_tab_index = index;
                    }
                }
                Ok("montage-video") => {
                    app.shell.screen = Screen::EditingStudio;
                    app.shell.last_native_screen = Screen::EditingStudio;
                    app.workspaces.editing_studio_ui.view = EditingStudioView::MontageVideo;
                    if let Some(index) = app
                        .shell
                        .open_tabs
                        .iter()
                        .position(|tab| tab.screen == Screen::EditingStudio)
                    {
                        app.shell.active_tab_index = index;
                    }
                }
                _ => {}
            }
            if std::env::var("TRACK_GUI_INITIAL_PANEL").as_deref() == Ok("agents") {
                app.workspaces.panel.select(crate::work_panel::Tab::Home);
            }
        }
        app
    }

    pub(super) fn selected_recipe(&self) -> Option<RecipeManifest> {
        self.shell.recipes.get(self.shell.selected_recipe).cloned()
    }

    #[cfg(feature = "gui-diagnostics")]
    fn diagnostic_voice_generator_provider()
    -> Option<super::editing_studio_audio_ui::AudioVoiceGeneratorProvider> {
        let configured = std::env::var("TRACK_GUI_VOICE_GENERATOR_PROVIDER")
            .ok()
            .and_then(|provider| match provider.as_str() {
                "edge_tts" => {
                    Some(super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::EdgeTts)
                }
                "gemini" => {
                    Some(super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::Gemini)
                }
                _ => None,
            });
        configured.or_else(|| {
            (std::env::var("TRACK_GUI_GEMINI_MODAL").as_deref() == Ok("1"))
                .then_some(super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::Gemini)
        })
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn diagnostic_surface(surface: &str) -> Result<Self, String> {
        let surface = surface.strip_suffix("-hover").unwrap_or(surface);
        let workspace_panel_collapsed = surface.ends_with("-panel-collapsed");
        let surface = surface.strip_suffix("-panel-collapsed").unwrap_or(surface);
        let mut app = Self::new();
        if workspace_panel_collapsed {
            app.workspaces
                .sites_workspace
                .set_browser_workspace_rail_collapsed_for_diagnostic();
        }
        let diagnostic_sites_dock_width =
            std::env::var("TRACK_CONTENT_GUI_DIAGNOSTIC_SITES_DOCK_WIDTH")
                .ok()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|width| width.is_finite() && (320.0..=720.0).contains(width))
                .unwrap_or(500.0);
        // Diagnostic pages start from fixture defaults, not the normal startup workspace.
        // Self::new starts an asynchronous project catalog refresh. Drop that result so
        // it cannot replace synthetic rows with projects from the diagnostic profile.
        app.project_catalog.registry_generation =
            app.project_catalog.registry_generation.wrapping_add(1);
        app.project_catalog.registry_refresh_rx = None;
        app.project_catalog.registry_refresh_requested = false;
        app.project_catalog.registry_refresh_error = None;
        app.project_catalog.registry_refresh_retry_at = None;
        app.shell.screen = Screen::Home;
        app.shell.last_native_screen = Screen::Home;
        app.shell.open_tabs = vec![
            WorkspaceTab::for_screen(Screen::Home),
            WorkspaceTab::for_screen(Screen::Projects),
            WorkspaceTab::for_screen(Screen::Production),
        ];
        app.shell.active_tab_index = 0;
        app.shell.layout_preferences = crate::layout::LayoutPreferences::default();
        app.shell.layout_preferences_dirty = false;
        app.workspaces.panel = crate::work_panel::Workspace::default();
        // A framebuffer fixture must not launch the normal project-registry
        // worker under the diagnostic-only resource lease.
        app.project_catalog.next_registry_sync =
            Instant::now() + std::time::Duration::from_secs(60);
        app.diagnostic_open_project_picker = surface == "editing-studio-project-picker"
            || std::env::var("TRACK_GUI_PROJECT_PANEL").as_deref() == Ok("1");
        app.diagnostic_skip_composition_player = matches!(
            surface,
            "editing-studio-timeline"
                | "editing-studio-montage-video"
                | "editing-studio-script-visuals"
                | "editing-studio-script-visuals-compact"
                | "editing-studio-script-visuals-research"
                | "editing-studio-text-audio"
                | "editing-studio-text-audio-compact"
                | "editing-studio-audio"
                | "editing-studio-audio-compact"
                | "editing-studio-frame"
        );
        if matches!(
            surface,
            "editing-studio"
                | "editing-studio-compact"
                | "editing-studio-terminal"
                | "editing-studio-home-panel"
                | "editing-studio-project-picker"
                | "editing-studio-design"
                | "editing-studio-script-visuals"
                | "editing-studio-script-visuals-compact"
                | "editing-studio-script-visuals-research"
                | "editing-studio-text-audio"
                | "editing-studio-text-audio-compact"
                | "editing-studio-audio"
                | "editing-studio-audio-compact"
                | "editing-studio-frame"
                | "editing-studio-video"
                | "editing-studio-timeline"
                | "editing-studio-montage-video"
                | "editing-studio-library"
        ) {
            let fixture_project_title = std::env::var("TRACK_GUI_SNAPSHOT_PROJECT_TITLE")
                .ok()
                .map(|title| title.trim().to_owned())
                .filter(|title| {
                    !title.is_empty()
                        && title.len() <= 200
                        && !title.chars().any(|character| character.is_control())
                })
                .unwrap_or_else(|| "Diagnostic natif — fixture synthétique".to_owned());
            app.shell.project_id = "gui-fixture".to_owned();
            app.shell.project_title = fixture_project_title.clone();
            app.shell.draft_id = "GUI-FIXTURE-DRAFT".to_owned();
            app.project_catalog.registry_projects =
                vec![crate::storage::ProjectRegistryProjection {
                    folder_id: "gui-fixture-folder".to_owned(),
                    project_id: "gui-fixture".to_owned(),
                    title: fixture_project_title,
                    draft_id: Some("GUI-FIXTURE-DRAFT".to_owned()),
                    archived: false,
                    link_status: "missing".to_owned(),
                    observed_capcut_title: None,
                    link_issue: None,
                }];
            if matches!(
                surface,
                "editing-studio-timeline"
                    | "editing-studio-montage-video"
                    | "editing-studio-script-visuals"
                    | "editing-studio-script-visuals-compact"
                    | "editing-studio-script-visuals-research"
                    | "editing-studio-text-audio"
                    | "editing-studio-text-audio-compact"
                    | "editing-studio-audio"
                    | "editing-studio-audio-compact"
            ) {
                let project = &app.project_catalog.registry_projects[0];
                let database = Database::open()?;
                database.connection.execute(
                    "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
                     VALUES(?1,?2,?3,?4,0,'missing',NULL,NULL,?5,1)
                     ON CONFLICT(project_id) DO UPDATE SET folder_id=excluded.folder_id,title=excluded.title,draft_id=excluded.draft_id,archived=0,link_status='missing',observed_capcut_title=NULL,link_issue=NULL,source_fingerprint=excluded.source_fingerprint,updated_at_ms=excluded.updated_at_ms",
                    rusqlite::params![
                        project.folder_id,
                        project.project_id,
                        project.title,
                        project.draft_id,
                        "0".repeat(64),
                    ],
                ).map_err(|error| {
                    format!("Impossible de préparer le registre isolé de la fixture Studio : {error}")
                })?;
            }
            if surface == "editing-studio-project-picker" {
                app.project_catalog.registry_projects.extend([
                    crate::storage::ProjectRegistryProjection {
                        folder_id: "gui-fixture-folder-a".to_owned(),
                        project_id: "gui-fixture-project-a".to_owned(),
                        title: "Projet synthétique — option A".to_owned(),
                        draft_id: None,
                        archived: false,
                        link_status: "missing".to_owned(),
                        observed_capcut_title: None,
                        link_issue: None,
                    },
                    crate::storage::ProjectRegistryProjection {
                        folder_id: "gui-fixture-folder-b".to_owned(),
                        project_id: "gui-fixture-project-b".to_owned(),
                        title: "Projet synthétique — option B".to_owned(),
                        draft_id: None,
                        archived: false,
                        link_status: "missing".to_owned(),
                        observed_capcut_title: None,
                        link_issue: None,
                    },
                ]);
                app.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
            }
        }
        if matches!(
            surface,
            "editing-studio-design"
                | "editing-studio-script-visuals"
                | "editing-studio-script-visuals-compact"
                | "editing-studio-script-visuals-research"
                | "editing-studio-text-audio"
                | "editing-studio-text-audio-compact"
                | "editing-studio-audio"
                | "editing-studio-audio-compact"
                | "editing-studio-frame"
                | "editing-studio-video"
                | "editing-studio-timeline"
                | "editing-studio-montage-video"
                | "editing-studio-library"
        ) {
            let workspace = &mut app.workspaces.editing_studio;
            workspace.project_id = "gui-fixture".to_owned();
            let editor_ui = &mut app.workspaces.editing_studio_ui;
            match surface {
                "editing-studio-frame" => {
                    editor_ui.view = EditingStudioView::FrameReview;
                    editor_ui.design_board_open = false;
                    editor_ui.set_studio_view_visibility_override(
                        "gui-fixture",
                        EditingStudioView::FrameReview,
                        true,
                    );
                    workspace.design.center_mode = true;
                }
                "editing-studio-video" => {
                    editor_ui.view = EditingStudioView::VideoReview;
                    editor_ui.design_board_open = false;
                }
                "editing-studio-timeline" => {
                    editor_ui.view = EditingStudioView::Timeline;
                    editor_ui.design_board_open = false;
                    editor_ui.timeline_composition_panel = EditingStudioCompositionPanel::Media;
                    editor_ui.timeline_workspace_panel_open = true;
                    editor_ui.timeline_inspector_panel_open = true;
                }
                "editing-studio-montage-video" => {
                    editor_ui.view = EditingStudioView::MontageVideo;
                    editor_ui.design_board_open = false;
                }
                "editing-studio-library" => {
                    editor_ui.view = EditingStudioView::FrameReview;
                    editor_ui.design_board_open = false;
                    editor_ui.library_drawer_open = true;
                }
                "editing-studio-design" => {
                    editor_ui.view = EditingStudioView::FrameReview;
                    editor_ui.design_board_open = true;
                    workspace.design.board_mode = true;
                    workspace.design.center_mode = true;
                }
                "editing-studio-text-audio" => {
                    editor_ui.view = EditingStudioView::TextAudioWorkshop;
                    editor_ui.design_board_open = false;
                }
                "editing-studio-text-audio-compact" => {
                    editor_ui.view = EditingStudioView::TextAudioWorkshop;
                    editor_ui.design_board_open = false;
                }
                "editing-studio-audio" => {
                    editor_ui.view = EditingStudioView::AudioWorkshop;
                    editor_ui.design_board_open = false;
                    if let Some(provider) = Self::diagnostic_voice_generator_provider() {
                        editor_ui.audio_voice_generator.open = true;
                        editor_ui.audio_voice_generator.provider = provider;
                    }
                }
                "editing-studio-audio-compact" => {
                    editor_ui.view = EditingStudioView::AudioWorkshop;
                    editor_ui.design_board_open = false;
                    editor_ui.text_audio_ui_project_id = workspace.project_id.clone();
                    editor_ui.text_audio_compact_panel = Some(TextAudioCompactPanel::Script);
                    if let Some(provider) = Self::diagnostic_voice_generator_provider() {
                        editor_ui.audio_voice_generator.open = true;
                        editor_ui.audio_voice_generator.provider = provider;
                    }
                }
                "editing-studio-script-visuals" => {
                    editor_ui.view = EditingStudioView::ScriptVisuals;
                    editor_ui.design_board_open = false;
                }
                "editing-studio-script-visuals-compact" => {
                    editor_ui.view = EditingStudioView::ScriptVisuals;
                    editor_ui.design_board_open = false;
                }
                "editing-studio-script-visuals-research" => {
                    editor_ui.view = EditingStudioView::ScriptVisuals;
                    editor_ui.design_board_open = false;
                }
                _ => {
                    editor_ui.view = EditingStudioView::FrameReview;
                    editor_ui.design_board_open = false;
                    workspace.design.center_mode = true;
                }
            }
            if matches!(
                surface,
                "editing-studio-timeline" | "editing-studio-montage-video"
            ) {
                let share_selection_fixture_state =
                    std::env::var("TRACK_GUI_SHARE_SELECTION_FIXTURE").unwrap_or_default();
                let share_selection_fixture =
                    matches!(share_selection_fixture_state.as_str(), "1" | "inactive");
                let share_selection_fixture_inactive = share_selection_fixture_state == "inactive";
                let mut composition = crate::editing_studio::Composition::blank(
                    "gui-fixture",
                    "Montage multi-assets",
                );
                composition.tracks = if share_selection_fixture {
                    vec![
                        crate::editing_studio::CompositionTrack {
                            track_id: "track-1".into(),
                            name: "Médias".into(),
                            locked: false,
                            visible: true,
                            muted: false,
                        },
                        crate::editing_studio::CompositionTrack {
                            track_id: "track-2".into(),
                            name: "Texte".into(),
                            locked: false,
                            visible: true,
                            muted: false,
                        },
                    ]
                } else {
                    vec![
                        crate::editing_studio::CompositionTrack {
                            track_id: "track-1".into(),
                            name: "Plans".into(),
                            locked: false,
                            visible: true,
                            muted: false,
                        },
                        crate::editing_studio::CompositionTrack {
                            track_id: "track-2".into(),
                            name: "Habillage".into(),
                            locked: false,
                            visible: true,
                            muted: false,
                        },
                        crate::editing_studio::CompositionTrack {
                            track_id: "track-3".into(),
                            name: "Audio".into(),
                            locked: false,
                            visible: true,
                            muted: false,
                        },
                    ]
                };
                composition.assets = vec![
                    crate::editing_studio::CompositionAsset {
                        asset_id: "mixed-video".into(),
                        kind: crate::editing_studio::CompositionAssetKind::Video,
                        name: "Plan vidéo.mp4".into(),
                        path: "C:/gui-fixture/Plan vidéo.mp4".into(),
                        sha256: "0".repeat(64),
                        duration_us: 4_000_000,
                        width: 1280,
                        height: 720,
                        fps_num: 30,
                        fps_den: 1,
                        waveform_path: None,
                    },
                    crate::editing_studio::CompositionAsset {
                        asset_id: "mixed-image".into(),
                        kind: crate::editing_studio::CompositionAssetKind::Image,
                        name: "Visuel photo.png".into(),
                        path: "C:/gui-fixture/Visuel photo.png".into(),
                        sha256: "1".repeat(64),
                        duration_us: 4_000_000,
                        width: 1280,
                        height: 720,
                        fps_num: 0,
                        fps_den: 1,
                        waveform_path: None,
                    },
                    crate::editing_studio::CompositionAsset {
                        asset_id: "mixed-audio".into(),
                        kind: crate::editing_studio::CompositionAssetKind::Audio,
                        name: "Ambiance.wav".into(),
                        path: "C:/gui-fixture/Ambiance.wav".into(),
                        sha256: "2".repeat(64),
                        duration_us: 4_000_000,
                        width: 0,
                        height: 0,
                        fps_num: 0,
                        fps_den: 1,
                        waveform_path: None,
                    },
                ];
                if surface == "editing-studio-montage-video"
                    && std::env::var("TRACK_GUI_MISSING_MEDIA_FIXTURE").as_deref() == Ok("1")
                {
                    editor_ui.composition_panel = EditingStudioCompositionPanel::Media;
                    let fixture_root = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(std::env::temp_dir)
                        .join("missing-gui-fixture");
                    for asset in &mut composition.assets {
                        asset.path = fixture_root.join(&asset.name).display().to_string();
                    }
                }
                composition
                    .video_clips
                    .push(crate::editing_studio::VideoClip {
                        clip_id: "mixed-video-clip".into(),
                        asset_id: "mixed-video".into(),
                        track_id: "track-1".into(),
                        start_us: 0,
                        source_in_us: 0,
                        duration_us: 4_000_000,
                    });
                composition
                    .image_clips
                    .push(crate::editing_studio::ImageClip {
                        clip_id: "mixed-image-clip".into(),
                        asset_id: "mixed-image".into(),
                        track_id: "track-1".into(),
                        start_us: 4_000_000,
                        duration_us: 4_000_000,
                        design_frame_id: None,
                        scene_id: None,
                        auto_timing: false,
                    });
                composition
                    .text_clips
                    .push(crate::editing_studio::TextClip {
                        clip_id: "mixed-text".into(),
                        track_id: "track-2".into(),
                        start_us: if share_selection_fixture {
                            8_000_000
                        } else {
                            0
                        },
                        duration_us: 4_000_000,
                        text: "Titre de la séquence".into(),
                        font_size_px: 48.0,
                        color_hex: "#FFFFFF".into(),
                        x_percent: 50.0,
                        y_percent: 50.0,
                        alignment: crate::editing_studio::TextAlignment::Center,
                        bold: true,
                        box_style: None,
                    });
                composition
                    .audio_clips
                    .push(crate::editing_studio::AudioClip {
                        clip_id: "mixed-audio-clip".into(),
                        asset_id: "mixed-audio".into(),
                        track_id: if share_selection_fixture {
                            "track-1".into()
                        } else {
                            "track-3".into()
                        },
                        kind: crate::editing_studio::AudioClipKind::Music,
                        start_us: 12_000_000,
                        source_in_us: 0,
                        duration_us: 4_000_000,
                        gain: 0.8,
                        fade_in_us: 0,
                        fade_out_us: 0,
                        narration_text: String::new(),
                        voiceover_generation: None,
                    });
                composition
                    .sequences
                    .push(crate::editing_studio::CompositionSequence {
                        sequence_id: "gui-fixture-sequence".into(),
                        name: "Ordre narratif".into(),
                        clip_ids: if share_selection_fixture {
                            vec![
                                "mixed-video-clip".to_owned(),
                                "mixed-image-clip".to_owned(),
                                "mixed-text".to_owned(),
                            ]
                        } else {
                            vec!["mixed-video-clip".to_owned(), "mixed-image-clip".to_owned()]
                        },
                    });
                if !share_selection_fixture {
                    composition.link_clips("mixed-video-clip", "mixed-text")?;
                }
                workspace
                    .composition
                    .set_diagnostic_composition(composition)?;
                #[cfg(feature = "gui-diagnostics")]
                if std::env::var("TRACK_GUI_WORK_AREA_FIXTURE").as_deref() == Ok("1") {
                    workspace.composition.work_area = Some(
                        crate::editing_studio::WorkAreaRange {
                            in_us: Some(2_000_000),
                            out_us: Some(14_120_000),
                            track_ids: None,
                        },
                    );
                }
                if share_selection_fixture {
                    let (context, duration_us) = {
                        let active =
                            workspace.composition.active.as_ref().ok_or_else(|| {
                                "La composition de la fixture a disparu.".to_owned()
                            })?;
                        (
                            crate::editing_studio::TimelineShareContext {
                                project_id: active.project_id.clone(),
                                composition_id: active.composition_id.clone(),
                                composition_revision: active.revision,
                                edit_revision: workspace.composition.edit_revision(),
                                fps_num: active.fps_num,
                                fps_den: active.fps_den,
                            },
                            active.duration_us(),
                        )
                    };
                    editor_ui.timeline_inspector_panel_open = true;
                    workspace
                        .composition
                        .select_clip(Some("mixed-text".to_owned()));
                    workspace.composition.playhead_us = 9_000_000;
                    workspace.current_time_seconds = 9.0;
                    let all_tracks = vec!["track-1".to_owned(), "track-2".to_owned()];
                    let selection = workspace.composition.timeline_share_selection_mut();
                    selection.set_context(context);
                    selection.set_enabled(true);
                    selection.begin_range(2_000_000);
                    selection.update_range(4_800_000);
                    if !selection.finish_range(duration_us) {
                        return Err("La plage A de la fixture de partage est invalide.".into());
                    }
                    selection.begin_range(8_200_000);
                    selection.update_range(10_000_000);
                    if !selection.finish_range(duration_us) {
                        return Err("La plage B de la fixture de partage est invalide.".into());
                    }
                    if !selection.set_range_track_scope(
                        1,
                        Some(vec!["track-2".to_owned()]),
                        &all_tracks,
                    ) {
                        return Err("Le filtre de piste de la fixture est invalide.".into());
                    }
                    selection.toggle_clip("mixed-text");
                    if share_selection_fixture_inactive {
                        selection.set_enabled(false);
                    }
                }
                #[cfg(feature = "gui-diagnostics")]
                if let Ok(kind) = std::env::var("TRACK_GUI_STUDIO_SELECTED_KIND") {
                    let clip_id = match kind.as_str() {
                        "video" => Some("mixed-video-clip"),
                        "audio" => Some("mixed-audio-clip"),
                        "image" => Some("mixed-image-clip"),
                        "text" => Some("mixed-text"),
                        _ => None,
                    };
                    if let Some(clip_id) = clip_id {
                        workspace.composition.select_clip(Some(clip_id.to_owned()));
                    }
                }
                #[cfg(feature = "gui-diagnostics")]
                if surface == "editing-studio-montage-video"
                    && std::env::var("TRACK_GUI_STUDIO_SKILLS_FIXTURE").as_deref() == Ok("1")
                {
                    editor_ui.composition_panel = EditingStudioCompositionPanel::Skills;
                    editor_ui.composition_compact_pane =
                        EditingStudioCompactCompositionPane::Skills;
                }
                #[cfg(feature = "gui-diagnostics")]
                if surface == "editing-studio-montage-video"
                    && std::env::var("TRACK_GUI_STUDIO_MOTION_FIXTURE").as_deref() == Ok("1")
                {
                    editor_ui.composition_panel = EditingStudioCompositionPanel::Template;
                    editor_ui.composition_compact_pane =
                        EditingStudioCompactCompositionPane::Template;
                }
                #[cfg(feature = "gui-diagnostics")]
                if surface == "editing-studio-montage-video"
                    && std::env::var("TRACK_GUI_STUDIO_EFFECTS_FIXTURE").as_deref() == Ok("1")
                {
                    editor_ui.composition_panel = EditingStudioCompositionPanel::Effects;
                    editor_ui.composition_compact_pane =
                        EditingStudioCompactCompositionPane::Effects;
                    if let Some(composition) = workspace.composition.active.as_mut() {
                        let video_path = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
                            .map(std::path::PathBuf::from)
                            .map(|data| {
                                data.join(
                                    "editing-studio/gui-fixture/compositions/c0000000-0000-4000-8000-000000000001/assets/video-synthetique.mp4",
                                )
                            });
                        if let Some(path) = video_path.filter(|path| path.is_file())
                            && let Ok(sha256) = crate::editing_studio::hash_file(&path)
                        {
                            if let Some(asset) = composition
                                .assets
                                .iter_mut()
                                .find(|asset| asset.asset_id == "mixed-video")
                            {
                                asset.path = path.display().to_string();
                                asset.sha256 = sha256;
                            }
                        }
                        composition.image_clips.clear();
                        composition.audio_clips.clear();
                        for sequence in &mut composition.sequences {
                            sequence
                                .clip_ids
                                .retain(|clip_id| clip_id != "mixed-image-clip");
                        }
                        composition
                            .assets
                            .retain(|asset| asset.asset_id == "mixed-video");
                        composition.clip_effects.insert(
                            "mixed-video-clip".to_owned(),
                            vec![crate::editing_studio::CompositionClipEffect {
                                effect_id: "diagnostic-grayscale".to_owned(),
                                kind: crate::editing_studio::CompositionClipEffectKind::Grayscale,
                                intensity: 0.85,
                                enabled: true,
                            }],
                        );
                    }
                    workspace.composition.mark_changed();
                    workspace
                        .composition
                        .select_clip(Some("mixed-video-clip".to_owned()));
                    workspace.composition.playhead_us = 1_000_000;
                    workspace.current_time_seconds = 1.0;
                }
                #[cfg(feature = "gui-diagnostics")]
                if surface == "editing-studio-montage-video"
                    && std::env::var("TRACK_GUI_STUDIO_QUIZ_FIXTURE").as_deref() == Ok("1")
                {
                    editor_ui.composition_panel = EditingStudioCompositionPanel::Quiz;
                    editor_ui.composition_compact_pane =
                        if std::env::var("TRACK_GUI_STUDIO_QUIZ_INSPECTOR_FIXTURE").as_deref()
                            == Ok("1")
                        {
                            EditingStudioCompactCompositionPane::Inspector
                        } else {
                            EditingStudioCompactCompositionPane::Quiz
                        };
                    let quiz_id = "diagnostic-quiz-clip";
                    editor_ui.compact_quiz_inspector_clip_id = Some(quiz_id.to_owned());
                    if let Some(composition) = workspace.composition.active.as_mut()
                        && composition
                            .quiz_clips
                            .iter()
                            .all(|clip| clip.clip_id != quiz_id)
                    {
                        composition.set_aspect_ratio(
                            crate::editing_studio::CompositionAspectRatio::Portrait9x16,
                        );
                        let mut draft = crate::quiz_video::Draft::for_country("ghana");
                        draft.set_template("africa-flags-scanner");
                        composition
                            .quiz_clips
                            .push(crate::editing_studio::QuizClip::from_draft(
                                quiz_id.to_owned(),
                                "track-1".to_owned(),
                                8_000_000,
                                draft,
                            ));
                    }
                    workspace.composition.select_clip(Some(quiz_id.to_owned()));
                    // Sample the quiz after its intro fade so diagnostic captures
                    // show the editable content instead of an intentionally blank frame.
                    workspace.composition.playhead_us = 10_500_000;
                    workspace.current_time_seconds = 10.5;
                }
            }
            if matches!(
                surface,
                "editing-studio-text-audio"
                    | "editing-studio-text-audio-compact"
                    | "editing-studio-audio"
                    | "editing-studio-audio-compact"
            ) || (surface == "editing-studio-montage-video"
                && std::env::var("TRACK_GUI_AUDIO_CANDIDATE_FIXTURE").as_deref() == Ok("1"))
            {
                let mut composition = crate::editing_studio::Composition::blank(
                    "gui-fixture",
                    "Texte et audio — fixture",
                );
                composition.composition_id = "c0000000-0000-4000-8000-000000000001".to_owned();
                composition.revision = 1;
                let audio_empty_fixture = std::env::var("TRACK_GUI_AUDIO_EMPTY_FIXTURE").as_deref()
                    == Ok("1")
                    && matches!(
                        surface,
                        "editing-studio-audio" | "editing-studio-audio-compact"
                    );
                let audio_candidate_fixture =
                    std::env::var("TRACK_GUI_AUDIO_CANDIDATE_FIXTURE").as_deref() == Ok("1")
                        && matches!(
                            surface,
                            "editing-studio-audio"
                                | "editing-studio-audio-compact"
                                | "editing-studio-montage-video"
                        );
                const AUDIO_CANDIDATE_SOURCE_TEXT: &str = "Un détail change tout. Prenez le temps de l’écouter dans le montage, puis validez ou retouchez le texte avant de refaire la prise.";
                let audio_sources_fixture =
                    std::env::var("TRACK_GUI_AUDIO_SOURCES_FIXTURE").as_deref() == Ok("1")
                        && matches!(
                            surface,
                            "editing-studio-audio" | "editing-studio-audio-compact"
                        );
                // Se greffe sur la fixture voix : la même timeline, plus une
                // musique et un effet qui subissent l'atténuation, pour que les
                // captures montrent aussi les cuvettes, le ducking et le recadrage
                // d'une source dont le début n'est pas à zéro.
                let audio_mix_fixture = audio_sources_fixture
                    && std::env::var("TRACK_GUI_AUDIO_MIX_FIXTURE").as_deref() == Ok("1");
                let candidate_voice_track_id = if audio_candidate_fixture {
                    let track_id = composition
                        .add_track()
                        .ok_or("La fixture candidate ne peut pas créer la piste Voix.")?;
                    let Some(track) = composition
                        .tracks
                        .iter_mut()
                        .find(|track| track.track_id == track_id)
                    else {
                        return Err("La piste Voix de la fixture est introuvable.".to_owned());
                    };
                    track.name = "Voix".to_owned();
                    track_id
                } else {
                    "track-1".to_owned()
                };
                composition.text_clips = vec![
                    crate::editing_studio::TextClip {
                        clip_id: "fixture-narration".into(),
                        track_id: "track-1".into(),
                        start_us: 0,
                        duration_us: 5_000_000,
                        text: "La bouteille semble ordinaire.".into(),
                        font_size_px: 40.0,
                        color_hex: "#FFFFFF".into(),
                        x_percent: 50.0,
                        y_percent: 72.0,
                        alignment: crate::editing_studio::TextAlignment::Center,
                        bold: false,
                        box_style: None,
                    },
                    crate::editing_studio::TextClip {
                        clip_id: "fixture-subtitle".into(),
                        track_id: "track-1".into(),
                        start_us: 1_500_000,
                        duration_us: 3_500_000,
                        text: "Regardez bien.".into(),
                        font_size_px: 34.0,
                        color_hex: "#FFFFFF".into(),
                        x_percent: 50.0,
                        y_percent: 86.0,
                        alignment: crate::editing_studio::TextAlignment::Center,
                        bold: false,
                        box_style: None,
                    },
                    crate::editing_studio::TextClip {
                        clip_id: "fixture-graphic".into(),
                        track_id: "track-1".into(),
                        start_us: 2_500_000,
                        duration_us: 1_500_000,
                        text: "Un détail change tout.".into(),
                        font_size_px: 48.0,
                        color_hex: "#FFFFFF".into(),
                        x_percent: 50.0,
                        y_percent: 42.0,
                        alignment: crate::editing_studio::TextAlignment::Center,
                        bold: true,
                        box_style: None,
                    },
                ];
                for (clip_id, role) in [
                    (
                        "fixture-narration",
                        crate::editing_studio::TextRole::Narration,
                    ),
                    (
                        "fixture-subtitle",
                        crate::editing_studio::TextRole::Subtitle,
                    ),
                    ("fixture-graphic", crate::editing_studio::TextRole::Graphic),
                ] {
                    let mut treatment =
                        crate::editing_studio::TextTreatment::neutral_for_clip(clip_id);
                    treatment.role = role;
                    composition.text_audio.treatments.push(treatment);
                }
                composition.text_audio.script =
                    "La bouteille semble ordinaire. Un détail change tout. Regardez bien.".into();
                composition
                    .text_audio
                    .passages
                    .push(crate::editing_studio::TextPassage {
                        passage_id: "fixture-passage".into(),
                        text: "Un détail change tout.".into(),
                        script_start_char: Some(31),
                        script_end_char: Some(53),
                        start_us: 2_500_000,
                        end_us: 4_000_000,
                        timing_source: crate::editing_studio::TimingSource::Imported,
                        intent: "Retarder l’idée clé puis la rendre lisible.".into(),
                        accents: Vec::new(),
                        placement_notes: "Zone centrale; garder le produit dégagé.".into(),
                        review_state: crate::editing_studio::PassageReviewState::NeedsReview,
                        linked_clip_ids: vec!["fixture-graphic".into()],
                        source_clip_ids: Vec::new(),
                        tokens: vec![crate::editing_studio::TextToken {
                            token_id: "fixture-token-detail".into(),
                            text: "détail".into(),
                            start_us: 2_800_000,
                            end_us: 3_150_000,
                            timing_source: crate::editing_studio::TimingSource::Imported,
                            group_id: Some("fixture-group".into()),
                        }],
                        source_outdated: false,
                        timeline_outdated: false,
                        timeline_changed_clip_ids: Vec::new(),
                    });
                if std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_SNAPSHOT").is_some() {
                    let script = "La sphère rouge est posée sur le bouchon. Le panache blanc s’épaissit autour du goulot. La mousse orange déborde sur la bouteille.";
                    if let Some(narration) = composition
                        .text_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == "fixture-narration")
                    {
                        narration.text = script.to_owned();
                        narration.duration_us = 30_000_000;
                    }
                    let make_tokens = |prefix: &str, words: &[(&str, i64, i64)], grouped: bool| {
                        words
                            .iter()
                            .enumerate()
                            .map(|(index, (text, start_us, end_us))| {
                                crate::editing_studio::TextToken {
                                    token_id: format!("{prefix}-{}", index + 1),
                                    text: (*text).to_owned(),
                                    start_us: *start_us,
                                    end_us: *end_us,
                                    timing_source: crate::editing_studio::TimingSource::Estimated,
                                    group_id: (grouped && matches!(index, 1 | 2))
                                        .then(|| "groupe-panache".to_owned()),
                                }
                            })
                            .collect::<Vec<_>>()
                    };
                    let make_passage =
                        |id: &str,
                         text: &str,
                         start_us: i64,
                         end_us: i64,
                         review_state: crate::editing_studio::PassageReviewState,
                         tokens: Vec<crate::editing_studio::TextToken>| {
                            crate::editing_studio::TextPassage {
                                passage_id: id.to_owned(),
                                text: text.to_owned(),
                                script_start_char: None,
                                script_end_char: None,
                                start_us,
                                end_us,
                                timing_source: crate::editing_studio::TimingSource::Estimated,
                                intent: String::new(),
                                accents: Vec::new(),
                                placement_notes: String::new(),
                                review_state,
                                linked_clip_ids: vec!["fixture-graphic".to_owned()],
                                source_clip_ids: Vec::new(),
                                tokens,
                                source_outdated: false,
                                timeline_outdated: false,
                                timeline_changed_clip_ids: Vec::new(),
                            }
                        };
                    composition.text_audio.script = script.to_owned();
                    composition.text_audio.passages = vec![
                        make_passage(
                            "fixture-passage-1",
                            "La sphère rouge est posée sur le bouchon.",
                            0,
                            10_000_000,
                            crate::editing_studio::PassageReviewState::NeedsReview,
                            make_tokens(
                                "fixture-1",
                                &[
                                    ("La", 0, 1_250_000),
                                    ("sphère", 1_250_000, 2_500_000),
                                    ("rouge", 2_500_000, 3_750_000),
                                    ("est", 3_750_000, 5_000_000),
                                    ("posée", 5_000_000, 6_250_000),
                                    ("sur", 6_250_000, 7_500_000),
                                    ("le", 7_500_000, 8_750_000),
                                    ("bouchon.", 8_750_000, 10_000_000),
                                ],
                                false,
                            ),
                        ),
                        make_passage(
                            "fixture-passage-2",
                            "Le panache blanc s’épaissit autour du goulot.",
                            10_000_000,
                            20_000_000,
                            crate::editing_studio::PassageReviewState::NeedsReview,
                            make_tokens(
                                "fixture-2",
                                &[
                                    ("Le", 10_000_000, 11_428_571),
                                    ("panache", 11_428_571, 12_857_142),
                                    ("blanc", 12_857_142, 14_285_714),
                                    ("s’épaissit", 14_285_714, 15_714_285),
                                    ("autour", 15_714_285, 17_142_857),
                                    ("du", 17_142_857, 18_571_428),
                                    ("goulot.", 18_571_428, 20_000_000),
                                ],
                                true,
                            ),
                        ),
                        make_passage(
                            "fixture-passage-3",
                            "La mousse orange déborde sur la bouteille.",
                            20_000_000,
                            30_000_000,
                            crate::editing_studio::PassageReviewState::NeedsReview,
                            make_tokens(
                                "fixture-3",
                                &[
                                    ("La", 20_000_000, 21_428_571),
                                    ("mousse", 21_428_571, 22_857_142),
                                    ("orange", 22_857_142, 24_285_714),
                                    ("déborde", 24_285_714, 25_714_285),
                                    ("sur", 25_714_285, 27_142_857),
                                    ("la", 27_142_857, 28_571_428),
                                    ("bouteille.", 28_571_428, 30_000_000),
                                ],
                                false,
                            ),
                        ),
                    ];
                    match std::env::var("TRACK_GUI_SCRIPT_SOURCE_SCENARIO").as_deref() {
                        Ok("empty") => {
                            composition.text_audio.script.clear();
                            composition.text_audio.passages.clear();
                            if let Some(narration) = composition
                                .text_clips
                                .iter_mut()
                                .find(|clip| clip.clip_id == "fixture-narration")
                            {
                                narration.text.clear();
                            }
                        }
                        Ok("states") => {
                            let script = "Passage sans mot minuté. Un passage estimé. Une source modifiée. Une timeline modifiée. Un passage revu.";
                            composition.text_audio.script = script.to_owned();
                            if let Some(narration) = composition
                                .text_clips
                                .iter_mut()
                                .find(|clip| clip.clip_id == "fixture-narration")
                            {
                                narration.text = script.to_owned();
                            }
                            let mut preparing = make_passage(
                                "state-prepare",
                                "Passage sans mot minuté.",
                                0,
                                5_000_000,
                                crate::editing_studio::PassageReviewState::ToPrepare,
                                Vec::new(),
                            );
                            preparing.timing_source = crate::editing_studio::TimingSource::Imported;
                            preparing.linked_clip_ids.clear();
                            let mut in_progress = make_passage(
                                "state-in-progress",
                                "Un passage estimé.",
                                5_000_000,
                                10_000_000,
                                crate::editing_studio::PassageReviewState::InProgress,
                                make_tokens(
                                    "state-token",
                                    &[
                                        ("Un", 5_000_000, 7_000_000),
                                        ("passage", 7_000_000, 10_000_000),
                                    ],
                                    false,
                                ),
                            );
                            in_progress.timing_source =
                                crate::editing_studio::TimingSource::Estimated;
                            let mut source_changed = make_passage(
                                "state-source-changed",
                                "Une source modifiée.",
                                10_000_000,
                                15_000_000,
                                crate::editing_studio::PassageReviewState::NeedsReview,
                                make_tokens(
                                    "source-token",
                                    &[("source", 10_000_000, 12_500_000)],
                                    false,
                                ),
                            );
                            source_changed.source_outdated = true;
                            source_changed.linked_clip_ids = vec!["missing-clip".to_owned()];
                            let mut timeline_changed = make_passage(
                                "state-timeline-changed",
                                "Une timeline modifiée.",
                                15_000_000,
                                20_000_000,
                                crate::editing_studio::PassageReviewState::NeedsReview,
                                make_tokens(
                                    "timeline-token",
                                    &[("timeline", 15_000_000, 18_000_000)],
                                    false,
                                ),
                            );
                            timeline_changed.timeline_outdated = true;
                            timeline_changed.timeline_changed_clip_ids =
                                vec!["fixture-graphic".to_owned()];
                            let mut reviewed = make_passage(
                                "state-reviewed",
                                "Un passage revu.",
                                20_000_000,
                                25_000_000,
                                crate::editing_studio::PassageReviewState::Reviewed,
                                make_tokens(
                                    "reviewed-token",
                                    &[("revu", 20_000_000, 23_000_000)],
                                    false,
                                ),
                            );
                            reviewed.timing_source = crate::editing_studio::TimingSource::Imported;
                            composition.text_audio.passages = vec![
                                preparing,
                                in_progress,
                                source_changed,
                                timeline_changed,
                                reviewed,
                            ];
                        }
                        Ok("tiny") => {
                            let script = "Mot bref.";
                            composition.text_audio.script = script.to_owned();
                            if let Some(narration) = composition
                                .text_clips
                                .iter_mut()
                                .find(|clip| clip.clip_id == "fixture-narration")
                            {
                                narration.text = script.to_owned();
                            }
                            composition.text_audio.passages = vec![make_passage(
                                "tiny-range",
                                script,
                                1_000,
                                2_000,
                                crate::editing_studio::PassageReviewState::InProgress,
                                vec![crate::editing_studio::TextToken {
                                    token_id: "tiny-token".to_owned(),
                                    text: "bref".to_owned(),
                                    start_us: 1_000,
                                    end_us: 2_000,
                                    timing_source: crate::editing_studio::TimingSource::Estimated,
                                    group_id: None,
                                }],
                            )];
                        }
                        Ok("stress") => {
                            let long_word =
                                "anticonstitutionnellementextraordinairementproportionnellement";
                            let repeated = "Une phrase française suffisamment longue pour vérifier le retour à la ligne et la hauteur des passages. ";
                            let script = repeated.repeat(8);
                            composition.text_audio.script = script.clone();
                            if let Some(narration) = composition
                                .text_clips
                                .iter_mut()
                                .find(|clip| clip.clip_id == "fixture-narration")
                            {
                                narration.text = script.clone();
                            }
                            let tokens = (0..24)
                                .map(|index| crate::editing_studio::TextToken {
                                    token_id: format!("stress-token-{index}"),
                                    text: if index == 0 {
                                        long_word.to_owned()
                                    } else {
                                        format!("mot-{index}")
                                    },
                                    start_us: index * 1_200_000,
                                    end_us: (index + 1) * 1_200_000,
                                    timing_source: crate::editing_studio::TimingSource::Estimated,
                                    group_id: Some(
                                        "groupe-long-identifiant-de-diagnostic".to_owned(),
                                    ),
                                })
                                .collect();
                            let mut passage = make_passage(
                                "stress-passage",
                                &script,
                                0,
                                30_000_000,
                                crate::editing_studio::PassageReviewState::NeedsReview,
                                tokens,
                            );
                            passage.linked_clip_ids.clear();
                            composition.text_audio.passages = vec![passage];
                        }
                        _ => {}
                    }
                }
                if audio_sources_fixture || audio_candidate_fixture {
                    for (asset_id, name, duration_us) in [
                        ("fixture-voice-1", "narration.mp3", 6_200_000),
                        ("fixture-voice-2", "narration-partition-1.wav", 29_400_000),
                        ("fixture-voice-3", "narration-partition-2.wav", 29_400_000),
                    ] {
                        composition
                            .assets
                            .push(crate::editing_studio::CompositionAsset {
                                asset_id: asset_id.to_owned(),
                                kind: crate::editing_studio::CompositionAssetKind::Audio,
                                name: name.to_owned(),
                                path: format!("C:/gui-fixture/{name}"),
                                sha256: "a".repeat(64),
                                duration_us,
                                width: 0,
                                height: 0,
                                fps_num: 0,
                                fps_den: 1,
                                waveform_path: if audio_candidate_fixture
                                    && asset_id == "fixture-voice-2"
                                {
                                    std::env::var("TRACK_GUI_AUDIO_CANDIDATE_WAVEFORM_PATH").ok()
                                } else {
                                    None
                                },
                            });
                        composition
                            .audio_clips
                            .push(crate::editing_studio::AudioClip {
                                clip_id: format!("{asset_id}-clip"),
                                asset_id: asset_id.to_owned(),
                                track_id: if audio_candidate_fixture
                                    && asset_id == "fixture-voice-2"
                                {
                                    candidate_voice_track_id.clone()
                                } else {
                                    "track-1".to_owned()
                                },
                                kind: crate::editing_studio::AudioClipKind::Voiceover,
                                start_us: if audio_candidate_fixture
                                    && asset_id == "fixture-voice-2"
                                {
                                    3_000_000
                                } else {
                                    0
                                },
                                source_in_us: 0,
                                duration_us: if audio_candidate_fixture
                                    && asset_id == "fixture-voice-1"
                                {
                                    2_500_000
                                } else if audio_candidate_fixture
                                    && asset_id == "fixture-voice-2"
                                {
                                    6_200_000
                                } else {
                                    duration_us
                                },
                                gain: 1.0,
                                fade_in_us: 0,
                                fade_out_us: 0,
                                narration_text: if audio_candidate_fixture
                                    && asset_id == "fixture-voice-2"
                                {
                                    AUDIO_CANDIDATE_SOURCE_TEXT.to_owned()
                                } else {
                                    String::new()
                                },
                                voiceover_generation: if audio_candidate_fixture
                                    && asset_id == "fixture-voice-2"
                                {
                                    Some(crate::editing_studio::VoiceoverGenerationMetadata {
                                        status: crate::editing_studio::VoiceoverCandidateStatus::Candidate,
                                        provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
                                        source_text: AUDIO_CANDIDATE_SOURCE_TEXT.to_owned(),
                                        voice: "fr-FR-DeniseNeural".to_owned(),
                                        language: "fr".to_owned(),
                                        take: 2,
                                        generation_id: "fixture-edge-take-002".to_owned(),
                                        settings: serde_json::json!({
                                            "profile": "standard",
                                            "values": { "rate": 0, "pitch": 0, "volume": 0 }
                                        }),
                                    })
                                } else {
                                    None
                                },
                            });
                    }
                    if audio_candidate_fixture {
                        composition
                            .audio_clips
                            .retain(|clip| clip.clip_id != "fixture-voice-3-clip");
                    }
                    if audio_mix_fixture {
                        // Les trois voix restent telles quelles ; s'y ajoutent une
                        // musique qui fonde et s'efface, et un effet dont la lecture
                        // commence en plein milieu de la source. Avec un dossier de
                        // vraies sources, l'onde dessinée sort du fichier ; sinon le
                        // clip reste nu.
                        let mix_assets_dir = std::env::var("TRACK_GUI_AUDIO_MIX_ASSETS_DIR")
                            .unwrap_or_else(|_| "C:/gui-fixture".to_owned());
                        // Une seule phrase commande le canard : la musique garde
                        // après 6,2 s une portion à plateau plein. Cuvette, rampe
                        // de descente et retour se lisent ainsi sur la même
                        // capture ; les deux autres voix couvriraient tout le clip.
                        let voice_clip_ids: Vec<String> = composition
                            .audio_clips
                            .iter()
                            .filter(|clip| clip.clip_id == "fixture-voice-1-clip")
                            .map(|clip| clip.clip_id.clone())
                            .collect();
                        for (asset_id, file, duration_us) in [
                            ("fixture-mix-music", "nappe.wav", 12_000_000),
                            ("fixture-mix-effect", "impact.wav", 2_000_000),
                        ] {
                            composition
                                .assets
                                .push(crate::editing_studio::CompositionAsset {
                                    asset_id: asset_id.into(),
                                    kind: crate::editing_studio::CompositionAssetKind::Audio,
                                    name: file.into(),
                                    path: format!("{mix_assets_dir}/{file}"),
                                    sha256: "2".repeat(64),
                                    duration_us,
                                    width: 0,
                                    height: 0,
                                    fps_num: 0,
                                    fps_den: 1,
                                    waveform_path: None,
                                });
                        }
                        composition
                            .audio_clips
                            .push(crate::editing_studio::AudioClip {
                                clip_id: "fixture-music-1-clip".into(),
                                asset_id: "fixture-mix-music".into(),
                                // La fixture ne déclare qu'une piste : la rangée
                                // de la timeline se choisit par `kind`, pas par
                                // `track_id`, et le modèle refuse un clip pointé
                                // sur une piste absente de la composition.
                                track_id: "track-1".into(),
                                kind: crate::editing_studio::AudioClipKind::Music,
                                start_us: 0,
                                source_in_us: 0,
                                duration_us: 12_000_000,
                                gain: 0.9,
                                fade_in_us: 400_000,
                                fade_out_us: 600_000,
                                narration_text: String::new(),
                                voiceover_generation: None,
                            });
                        composition
                            .audio_clips
                            .push(crate::editing_studio::AudioClip {
                                clip_id: "fixture-effect-1-clip".into(),
                                asset_id: "fixture-mix-effect".into(),
                                track_id: "track-1".into(),
                                kind: crate::editing_studio::AudioClipKind::Effect,
                                start_us: 2_500_000,
                                // Lecture commencée en plein milieu de la source :
                                // l'onde doit montrer le centre d'`impact.wav`, et non
                                // son début.
                                source_in_us: 800_000,
                                duration_us: 1_200_000,
                                gain: 1.0,
                                fade_in_us: 0,
                                fade_out_us: 0,
                                narration_text: String::new(),
                                voiceover_generation: None,
                            });
                        // Palier standard sous les phrases pour la musique,
                        // atténuation forte pour l'effet : deux cuvettes de
                        // profondeurs différentes sur la même fenêtre.
                        for (clip_id, target_gain) in [
                            ("fixture-music-1-clip", 0.28_f32),
                            ("fixture-effect-1-clip", 0.158_f32),
                        ] {
                            composition.text_audio.audio.push(
                                crate::editing_studio::AudioTreatment {
                                    clip_id: clip_id.into(),
                                    envelope: Vec::new(),
                                    anchor: None,
                                    // Attaque et relâche identiques au canard
                                    // automatique de l'inspecteur ; seule la
                                    // profondeur change d'un clip à l'autre.
                                    ducking: Some(crate::editing_studio::DuckingSettings {
                                        voice_clip_ids: voice_clip_ids.clone(),
                                        target_gain,
                                        attack_us: 120_000,
                                        release_us: 350_000,
                                    }),
                                    muted: false,
                                    solo: false,
                                    locked: false,
                                },
                            );
                        }
                    }
                }
                if audio_empty_fixture {
                    composition = crate::editing_studio::Composition::blank(
                        "gui-fixture",
                        "Audio — composition vide",
                    );
                    composition.composition_id = "c0000000-0000-4000-8000-000000000001".to_owned();
                    composition.revision = 1;
                }
                workspace
                    .composition
                    .set_diagnostic_composition(composition)?;
                let script_source_snapshot =
                    std::env::var_os("TRACK_GUI_SCRIPT_SOURCE_SNAPSHOT").is_some();
                let script_source_scenario = if script_source_snapshot {
                    std::env::var("TRACK_GUI_SCRIPT_SOURCE_SCENARIO").unwrap_or_default()
                } else {
                    String::new()
                };
                let fixture_clip_id = if audio_mix_fixture {
                    Some("fixture-music-1-clip".into())
                } else if audio_candidate_fixture {
                    Some("fixture-voice-2-clip".into())
                } else if audio_empty_fixture
                    || matches!(
                        script_source_scenario.as_str(),
                        "empty" | "states" | "stress"
                    )
                {
                    None
                } else {
                    Some("fixture-graphic".into())
                };
                workspace.composition.select_clip(fixture_clip_id);
                workspace
                    .composition
                    .set_playhead_us(if audio_empty_fixture {
                        0
                    } else if audio_mix_fixture {
                        // Au milieu de la phrase tenue : le bas de la cuvette,
                        // la tête de lecture et le timecode se lisent ensemble.
                        2_000_000
                    } else {
                        match script_source_scenario.as_str() {
                            "tiny" => 1_000,
                            "endpoint" => 30_000_000,
                            _ => 3_000_000,
                        }
                    });
                editor_ui.text_audio_selected_passage = if audio_empty_fixture {
                    None
                } else {
                    match script_source_scenario.as_str() {
                        "empty" => None,
                        "states" => Some("state-prepare".to_owned()),
                        "tiny" => Some("tiny-range".to_owned()),
                        "stress" => Some("stress-passage".to_owned()),
                        _ => Some(
                            if script_source_snapshot {
                                "fixture-passage-1"
                            } else {
                                "fixture-passage"
                            }
                            .to_owned(),
                        ),
                    }
                };
                editor_ui.text_audio_selected_token =
                    if audio_empty_fixture || script_source_snapshot {
                        None
                    } else {
                        Some("fixture-token-detail".into())
                    };
                if surface == "editing-studio-text-audio-compact" {
                    editor_ui.text_audio_ui_project_id = workspace.project_id.clone();
                    editor_ui.text_audio_compact_panel = Some(if script_source_snapshot {
                        TextAudioCompactPanel::Script
                    } else {
                        TextAudioCompactPanel::Inspector
                    });
                }
            }
            if matches!(
                surface,
                "editing-studio-script-visuals"
                    | "editing-studio-script-visuals-compact"
                    | "editing-studio-script-visuals-research"
            ) {
                let script = "Au lever du jour, la lumière traverse la vieille ville.";
                let passage_text = "la lumière traverse la vieille ville";
                let passage_start = script
                    .find(passage_text)
                    .map(|byte| script[..byte].chars().count())
                    .ok_or("Le passage de la fixture Visuels du script est invalide.")?;
                let passage_end = passage_start + passage_text.chars().count();
                let tokens = crate::editing_studio::tokenize_script(script);
                let passage_id = "c0000000-0000-4000-8000-000000000003";
                let candidate_id = "c0000000-0000-4000-8000-000000000002";
                let placement_id = "c0000000-0000-4000-8000-000000000004";
                let media_path = std::env::var("TRACK_GUI_SCRIPT_VISUAL_MEDIA_PATH")
                    .ok()
                    .filter(|path| !path.trim().is_empty())
                    .unwrap_or_default();
                let has_media = !media_path.is_empty();
                let media_sha256 = if has_media {
                    crate::editing_studio::hash_file(&PathBuf::from(&media_path))?
                } else {
                    String::new()
                };
                let word_cues = tokens
                    .iter()
                    .filter(|token| {
                        token.start_char < passage_end && token.end_char > passage_start
                    })
                    .map(|token| crate::editing_studio::ScriptVisualWordCue {
                        start_char: token.start_char,
                        end_char: token.end_char,
                        text: token.text.clone(),
                        start_us: None,
                        end_us: None,
                        key: matches!(token.text.as_str(), "lumière" | "ville"),
                    })
                    .collect();
                let mut document = crate::editing_studio::ScriptVisualDocument::new("gui-fixture");
                document.draft_text = Some(script.to_owned());
                document
                    .passages
                    .push(crate::editing_studio::ScriptVisualPassage {
                        passage_id: passage_id.into(),
                        start_char: passage_start,
                        end_char: passage_end,
                        text: passage_text.into(),
                        meaning: "Une ville familière révélée par la lumière du matin.".into(),
                        intent: "Plan d’ensemble calme; donner un repère de lieu.".into(),
                        script_sha256: crate::editing_studio::script_sha256(script),
                        word_cues,
                        start_us: Some(1_000_000),
                        end_us: Some(4_200_000),
                        timing_basis: Some(crate::editing_studio::VisualTimingBasis::Manual),
                        decision: crate::editing_studio::VisualDecision::Unresolved,
                        needs_review: false,
                        timing_needs_review: false,
                        linked_text_passage_id: None,
                    });
                document
                    .candidates
                    .push(crate::editing_studio::ScriptVisualCandidate {
                        candidate_id: candidate_id.into(),
                        kind: if has_media {
                            crate::editing_studio::VisualCandidateKind::Image
                        } else {
                            crate::editing_studio::VisualCandidateKind::Reference
                        },
                        title: "Rue ancienne au lever du jour".into(),
                        description: "Référence à comparer avant de choisir un média local.".into(),
                        rationale: None,
                        origin: crate::editing_studio::ScriptVisualOrigin::default(),
                        recommendation_role:
                            crate::editing_studio::ScriptVisualRecommendationRole::default(),
                        display_duration_us: None,
                        query: "rue ancienne ville lumière aube".into(),
                        source_url: String::new(),
                        provider: if has_media {
                            "Image locale · fixture synthétique".into()
                        } else {
                            "Sites · requête à préparer".into()
                        },
                        creator: String::new(),
                        license: String::new(),
                        credit: String::new(),
                        declared_use: String::new(),
                        media_path,
                        media_sha256,
                        media_duration_us: 0,
                        media_width: if has_media { 640 } else { 0 },
                        media_height: if has_media { 360 } else { 0 },
                        media_fps_num: 0,
                        media_fps_den: 1,
                        passage_ids: vec![passage_id.into()],
                    });
                document
                    .placements
                    .push(crate::editing_studio::ScriptVisualPlacement {
                        placement_id: placement_id.into(),
                        candidate_id: candidate_id.into(),
                        review_state:
                            crate::editing_studio::ScriptVisualPlacementReviewState::default(),
                        passage_ids: vec![passage_id.into()],
                        start_us: 1_000_000,
                        end_us: 4_200_000,
                        timing_basis: crate::editing_studio::VisualTimingBasis::Manual,
                        source_in_us: 0,
                        timing_needs_review: false,
                    });
                let composition = crate::editing_studio::Composition::blank(
                    "gui-fixture",
                    "Montage de démonstration",
                );
                let visuals = &mut editor_ui.script_visuals;
                visuals.project_id = "gui-fixture".into();
                visuals.loaded = true;
                visuals.document = Some(document);
                visuals.compositions = vec![composition.clone()];
                visuals.destination_composition_id = composition.composition_id.clone();
                visuals.destination_track_id = composition.tracks[0].track_id.clone();
                visuals.selected_passage_id = Some(passage_id.into());
                visuals.selected_candidate_id = Some(candidate_id.into());
                visuals.selected_placement_id = Some(placement_id.into());
                visuals.script_tokens = tokens;
                visuals.cached_script_sha256 = crate::editing_studio::script_sha256(script);
                visuals.word_range_start = 1;
                visuals.word_range_end = visuals.script_tokens.len().min(7) as u32;
            }
        }
        app.shell.screen = match surface {
            "home"
            | "primary-section-open"
            | "work-panel-bottom"
            | "work-panel-right"
            | "work-panel-home-bottom"
            | "work-panel-home-right"
            | "work-panel-agents-right"
            | "work-panel-agents-bottom"
            | "work-panel-home-compact-right"
            | "work-panel-tabs-bottom"
            | "work-panel-tabs-right"
            | "work-panel-tabs-compact-right"
            | "context-popover"
            | "context-notification" => Screen::Home,
            "projects" | "project-media-gallery" => Screen::Projects,
            "history" => Screen::History,
            "production" | "production-brief" => Screen::Production,
            "import" => Screen::Import,
            "sites"
            | "sites-media-search"
            | "sites-browser-dock"
            | "sites-browser-tabs-wide-dock"
            | "sites-browser-tabs-wide-dock-overlay"
            | "sites-bookmarks-dock"
            | "sites-flow-dock"
            | "sites-flow" => Screen::Sites,
            "browser-workspace-navigator"
            | "browser-workspace-tools"
            | "browser-workspace-hyperframes-studio"
            | "browser-workspace-hyperframes-studio-primary-section-open" => Screen::Browser,
            "tools" | "tools-recovery" | "tools-terminal" | "tools-panel-bottom"
            | "tools-panel-right" => Screen::Tools,
            "hyperframes-studio" => Screen::HyperframesStudio,
            "editing-studio"
            | "editing-studio-compact"
            | "editing-studio-terminal"
            | "editing-studio-home-panel"
            | "editing-studio-project-picker"
            | "editing-studio-design"
            | "editing-studio-text-audio"
            | "editing-studio-text-audio-compact"
            | "editing-studio-audio"
            | "editing-studio-audio-compact"
            | "editing-studio-script-visuals"
            | "editing-studio-script-visuals-compact"
            | "editing-studio-script-visuals-research"
            | "editing-studio-frame"
            | "editing-studio-video"
            | "editing-studio-timeline"
            | "editing-studio-montage-video"
            | "editing-studio-library"
            | "editing-studio-empty" => Screen::EditingStudio,
            "settings" => Screen::Settings,
            "motion-templates" => {
                app.shell.selected_tool_id = "motion".to_owned();
                app.workspaces.motion_template_workspace.active = true;
                Screen::Module
            }
            module if crate::tool_catalog::find_module(module).is_some() => {
                app.shell.selected_tool_id = module.to_owned();
                Screen::Module
            }
            _ => return Err("Surface de diagnostic inconnue.".to_owned()),
        };
        if let Some(browser_surface) = match surface {
            "browser-workspace-navigator" => Some(BrowserSurface::Navigator),
            "browser-workspace-tools" => Some(BrowserSurface::Tools),
            "browser-workspace-hyperframes-studio"
            | "browser-workspace-hyperframes-studio-primary-section-open" => {
                Some(BrowserSurface::HyperframesStudio)
            }
            _ => None,
        } {
            app.shell.browser_surface = browser_surface;
            app.shell.open_tabs = vec![WorkspaceTab::browser(browser_surface)];
            app.shell.active_tab_index = 0;
            if browser_surface == BrowserSurface::Tools {
                app.workspaces
                    .tools_web_workspace
                    .prepare_diagnostic_log(false)?;
            }
        }
        if surface == "production-brief" {
            app.shell.production_stage = 1;
        }
        if surface == "primary-section-open" {
            app.shell.layout_preferences.navigation_visible = false;
        }
        if surface == "context-popover" {
            app.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
            app.shell.context_popover_pinned = true;
        }
        if matches!(
            surface,
            "work-panel-bottom"
                | "work-panel-right"
                | "work-panel-home-bottom"
                | "work-panel-home-right"
                | "work-panel-home-compact-right"
                | "work-panel-tabs-bottom"
                | "work-panel-tabs-right"
                | "work-panel-tabs-compact-right"
        ) {
            let dock = if surface.ends_with("right") {
                crate::layout::DockPosition::Right
            } else {
                crate::layout::DockPosition::Bottom
            };
            app.shell.layout_preferences.navigation_visible = false;
            app.shell.layout_preferences.panel_visible = true;
            app.shell.layout_preferences.panel_dock = dock;
            app.shell.layout_preferences.panel_width = if surface.contains("compact") {
                crate::layout::MIN_PANEL_WIDTH
            } else {
                500.0
            };
            app.shell.layout_preferences.panel_height = 300.0;
            app.workspaces.panel.set_visible(true);
            if surface.starts_with("work-panel-home-") {
                app.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
            } else if surface.starts_with("work-panel-tabs-") {
                app.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
                app.workspaces.panel.browser_open = true;
                for tab in [
                    crate::work_panel::Tab::Browser,
                    crate::work_panel::Tab::Journal,
                    crate::work_panel::Tab::Ports,
                    crate::work_panel::Tab::Output,
                    crate::work_panel::Tab::Terminal,
                ] {
                    app.workspaces.panel.activate(tab);
                }
                app.workspaces
                    .panel
                    .activate(crate::work_panel::Tab::Browser);
            } else {
                app.workspaces
                    .panel
                    .activate(crate::work_panel::Tab::Terminal);
            }
        }
        if surface == "editing-studio-terminal" {
            app.shell.layout_preferences.panel_visible = true;
            app.shell.layout_preferences.panel_dock = crate::layout::DockPosition::Bottom;
            app.shell.layout_preferences.panel_height = 240.0;
            app.workspaces.panel.set_visible(true);
            app.workspaces
                .panel
                .activate(crate::work_panel::Tab::Terminal);
        }
        if matches!(
            surface,
            "work-panel-agents-right" | "work-panel-agents-bottom"
        ) {
            app.shell.layout_preferences.navigation_visible = false;
            app.shell.layout_preferences.panel_visible = true;
            app.shell.layout_preferences.panel_dock = if surface.ends_with("right") {
                crate::layout::DockPosition::Right
            } else {
                crate::layout::DockPosition::Bottom
            };
            app.shell.layout_preferences.panel_width = 500.0;
            app.shell.layout_preferences.panel_height = 400.0;
            app.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
            app.workspaces.panel.activate(crate::work_panel::Tab::Home);
        }
        if surface == "editing-studio-home-panel" {
            app.shell.layout_preferences.panel_visible = true;
            app.shell.layout_preferences.panel_dock = crate::layout::DockPosition::Bottom;
            app.shell.layout_preferences.panel_height = 600.0;
            app.workspaces.panel.set_visible(true);
            app.workspaces.panel.activate(crate::work_panel::Tab::Home);
        }
        if surface == "context-notification" {
            app.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
            app.shell.context_notification_text = "Accueil agents · Projet de démonstration avec un intitulé volontairement long pour vérifier la troncature".to_owned();
            app.shell.context_notification_started_at = Some(Instant::now());
            app.shell.context_notification_until =
                Some(Instant::now() + std::time::Duration::from_secs(15));
        }
        if surface == "project-media-gallery" {
            let project_id = std::env::var("TRACK_CONTENT_GUI_DIAGNOSTIC_PROJECT_ID")
                .map_err(|_| "La capture galerie exige TRACK_CONTENT_GUI_DIAGNOSTIC_PROJECT_ID.")?;
            if project_id.trim().is_empty() || project_id.len() > 160 {
                return Err("Identifiant projet de diagnostic invalide.".to_owned());
            }
            app.prepare_diagnostic_project_media_gallery(&project_id);
        }
        if matches!(
            surface,
            "tools"
                | "tools-recovery"
                | "tools-terminal"
                | "tools-panel-bottom"
                | "tools-panel-right"
        ) {
            app.workspaces
                .tools_web_workspace
                .prepare_diagnostic_log(surface == "tools-recovery")?;
            app.shell.layout_preferences.panel_visible = true;
            if surface == "tools-panel-right" {
                app.shell.layout_preferences.panel_dock = crate::layout::DockPosition::Right;
            } else {
                app.shell.layout_preferences.panel_dock = crate::layout::DockPosition::Bottom;
            }
            app.shell.layout_preferences.panel_width = 500.0;
            app.shell.layout_preferences.panel_height = 300.0;
            app.workspaces.panel.set_visible(true);
            if matches!(
                surface,
                "tools-terminal" | "tools-panel-bottom" | "tools-panel-right"
            ) {
                app.workspaces
                    .panel
                    .activate(crate::work_panel::Tab::Terminal);
            } else {
                app.workspaces
                    .panel
                    .activate(crate::work_panel::Tab::Journal);
            }
        }
        if surface == "sites-flow" {
            #[cfg(windows)]
            app.workspaces
                .sites_workspace
                .prepare_diagnostic_flow_toolbar();
            #[cfg(not(windows))]
            return Err("La barre Flow n’est disponible que dans la cible Windows.".to_owned());
        }
        if matches!(
            surface,
            "sites-media-search"
                | "sites-browser-dock"
                | "sites-browser-tabs-wide-dock"
                | "sites-browser-tabs-wide-dock-overlay"
                | "sites-bookmarks-dock"
                | "sites-flow-dock"
        ) {
            app.shell.layout_preferences.navigation_visible = false;
            app.workspaces.sites_workspace.selected_provider = "pexels".to_owned();
            if matches!(
                surface,
                "sites-browser-dock"
                    | "sites-bookmarks-dock"
                    | "sites-flow-dock"
                    | "sites-browser-tabs-wide-dock"
                    | "sites-browser-tabs-wide-dock-overlay"
            ) {
                app.shell.layout_preferences.panel_visible = true;
                app.shell.layout_preferences.panel_dock = crate::layout::DockPosition::Right;
                app.shell.layout_preferences.set_sites_panel_width(
                    if matches!(
                        surface,
                        "sites-browser-tabs-wide-dock" | "sites-browser-tabs-wide-dock-overlay"
                    ) {
                        720.0
                    } else if surface == "sites-flow-dock" {
                        diagnostic_sites_dock_width
                    } else {
                        500.0
                    },
                );
                app.workspaces.panel.set_visible(true);
                app.workspaces
                    .panel
                    .activate(crate::work_panel::Tab::Browser);
                app.workspaces.panel.browser_open = true;
            }
            if surface == "sites-flow-dock" {
                #[cfg(windows)]
                {
                    let project_id = "gui-flow-toolbar-fixture".to_owned();
                    let title = "Une minute pour commencer".to_owned();
                    app.shell.project_id = project_id.clone();
                    app.shell.project_title = title.clone();
                    app.project_catalog.registry_projects =
                        vec![crate::storage::ProjectRegistryProjection {
                            folder_id: "gui-flow-toolbar-folder".to_owned(),
                            project_id,
                            title,
                            draft_id: None,
                            archived: false,
                            link_status: "verified".to_owned(),
                            observed_capcut_title: None,
                            link_issue: None,
                        }];
                    app.workspaces
                        .sites_workspace
                        .prepare_diagnostic_flow_toolbar();
                }
                #[cfg(not(windows))]
                return Err("La barre Flow n’est disponible que dans la cible Windows.".to_owned());
            }
            if matches!(
                surface,
                "sites-bookmarks-dock"
                    | "sites-browser-tabs-wide-dock"
                    | "sites-browser-tabs-wide-dock-overlay"
            ) {
                #[cfg(windows)]
                app.workspaces
                    .sites_workspace
                    .prepare_diagnostic_browser("chrome://bookmarks/");
                #[cfg(not(windows))]
                return Err("Le gestionnaire CEF est disponible dans la cible Windows.".to_owned());
            }
            if surface == "sites-browser-tabs-wide-dock-overlay" {
                #[cfg(windows)]
                app.workspaces
                    .sites_workspace
                    .prepare_diagnostic_dock_overlay();
                #[cfg(not(windows))]
                return Err(
                    "La modal du Navigateur docké est disponible dans la cible Windows.".to_owned(),
                );
            }
        }
        Ok(app)
    }

    #[cfg(feature = "gui-diagnostics")]
    pub(crate) fn prepare_diagnostic_project_media_gallery(&mut self, project_id: &str) {
        self.project_catalog.gallery_source_filter = "Flow".to_owned();
        self.open_project_media_gallery(project_id, None);
    }

    #[cfg(feature = "gui-diagnostics")]
    pub(crate) fn diagnostic_project_media_gallery_ready(&self) -> bool {
        self.project_catalog.gallery_rx.is_none()
            && self.project_catalog.gallery_error.is_none()
            && !self.project_catalog.gallery_entries.is_empty()
    }

    #[cfg(feature = "gui-diagnostics")]
    pub(crate) fn diagnostic_editing_studio_ready(&self) -> bool {
        let workspace = &self.workspaces.editing_studio;
        workspace.frame_index.is_some()
            || workspace.refresh_error.is_some()
            || workspace.reader_error().is_some()
            || (!workspace.project_id.is_empty() && workspace.renders.is_empty())
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_browser_dock_diagnostic(
        &mut self,
        url: &str,
        dock: crate::layout::DockPosition,
    ) {
        self.shell.layout_preferences.panel_width = 800.0;
        self.shell.layout_preferences.panel_height = 600.0;
        self.shell.layout_preferences.panel_dock = dock;
        self.workspaces.panel.terminal.set_visible(false);
        self.shell.layout_preferences.legacy_context_visible = false;
        self.shell.layout_preferences.panel_visible = true;
        self.workspaces
            .panel
            .activate(crate::work_panel::Tab::Browser);
        self.workspaces.panel.browser_open = true;
        self.workspaces
            .sites_workspace
            .prepare_diagnostic_browser(url);
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_close_browser_tab(&mut self) {
        self.workspaces.panel.close_browser();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_reopen_browser_tab(&mut self) {
        self.workspaces
            .panel
            .activate(crate::work_panel::Tab::Browser);
        self.workspaces.panel.browser_open = true;
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_set_panel_visible(&mut self, visible: bool, ctx: &egui::Context) {
        self.set_work_panel_visible(visible, ctx);
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_work_panel_resize_diagnostic(
        &mut self,
        tab: crate::work_panel::Tab,
        dock: crate::layout::DockPosition,
    ) {
        self.shell.screen = Screen::Home;
        self.shell.ui_appearance = crate::ui_theme::Appearance::Dark;
        self.shell.layout_preferences.navigation_visible = false;
        self.shell.layout_preferences.panel_visible = true;
        self.shell.layout_preferences.panel_dock = dock;
        self.shell.layout_preferences.panel_width = 800.0;
        self.shell.layout_preferences.panel_height = 600.0;
        self.workspaces.panel.set_visible(true);
        self.workspaces.panel.select(tab);
        self.workspaces.panel.browser_open = tab == crate::work_panel::Tab::Browser;
        if tab == crate::work_panel::Tab::ArtifactPreview {
            self.artifacts.video_preview_name = Some("Diagnostic de redimensionnement".into());
            self.artifacts.video_preview_error =
                Some("État synthétique : aucune vidéo réelle n’est chargée.".into());
        }
        if tab == crate::work_panel::Tab::MediaViewer {
            self.media_viewer.open = true;
        }
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn work_panel_resize_diagnostic_state(&self, ctx: &egui::Context) -> Result<Value, String> {
        let rect =
            egui::containers::panel::PanelState::load(ctx, egui::Id::new("workbench-shared-panel"))
                .map(|state| state.rect);
        let saved_width = if self.shell.screen == Screen::Sites {
            self.shell.layout_preferences.sites_panel_width
        } else {
            self.shell.layout_preferences.panel_width
        };
        let terminal_layout = self.workspaces.panel.terminal.diagnostic_layout_json()?;
        Ok(serde_json::json!({
            "panel":rect.map(|rect| serde_json::json!({"x":rect.min.x,"y":rect.min.y,"width":rect.width(),"height":rect.height()})),
            "saved_width":saved_width,
            "saved_height":self.shell.layout_preferences.panel_height,
            "content_min_size":self.workspaces.panel.diagnostic_content_min_size,
            "content_max_size":self.workspaces.panel.diagnostic_content_max_size,
            "terminal_layout":terminal_layout,
            "resize":ctx.read_response(egui::Id::new("workbench-shared-panel").with("__resize")).map(|response|serde_json::json!({"hovered":response.hovered(),"dragged":response.dragged(),"rect":[response.rect.min.x,response.rect.min.y,response.rect.max.x,response.rect.max.y]})),
        }))
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn browser_dock_diagnostic_state(&self, ctx: &egui::Context) -> Result<Value, String> {
        let mut state = self.work_panel_resize_diagnostic_state(ctx)?;
        let object = state
            .as_object_mut()
            .ok_or("État de redimensionnement invalide.")?;
        object.insert(
            "browser".into(),
            self.workspaces
                .sites_workspace
                .diagnostic_browser_placement()?
                .unwrap_or(Value::Null),
        );
        object.insert(
            "flow_browser".into(),
            self.workspaces
                .sites_workspace
                .diagnostic_flow_browser_state(),
        );
        object.insert(
            "panel_visible".into(),
            Value::Bool(self.shell.layout_preferences.panel_visible),
        );
        object.insert(
            "browser_tab_open".into(),
            Value::Bool(
                self.workspaces
                    .panel
                    .is_tab_open(crate::work_panel::Tab::Browser),
            ),
        );
        object.insert(
            "browser_open".into(),
            Value::Bool(self.workspaces.panel.browser_open),
        );
        object.insert(
            "pointer".into(),
            ctx.input(|input| {
                serde_json::json!({
                    "down": input.pointer.primary_down(),
                    "pos": input.pointer.interact_pos().map(|pos| [pos.x, pos.y]),
                })
            }),
        );
        Ok(state)
    }
}
