//! Application construction, project selection, and durable workspace state.

use super::{
    ArtifactJobs, ArtifactRecord, BTreeMap, BTreeSet, BrowserSurface, Database, Instant,
    NativeProjectSummary, OperationRecord, PathBuf, ProjectCreationStep,
    ProjectRegistrySyncUiState, Receiver, RecipeManifest, RunPlan, RunSummary, Screen,
    TrackContentApp, VOICE_TTS_DEFAULT_VOICE, Value, VideoPreviewPlayer, WorkspaceTab, catalog,
    egui, voice_tts_default_settings,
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
    pub(super) google_drive: super::google_drive_ui::GoogleDriveUiState,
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
    pub(super) conflict: Option<(String, String)>,
    pub(super) search: String,
    pub(super) create_preview: Option<crate::dossiers::DossierCreatePreview>,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
}

pub(super) struct ProjectCatalogUiState {
    pub(super) projects: Vec<NativeProjectSummary>,
    pub(super) archived_projects: Vec<NativeProjectSummary>,
    pub(super) registry_projects: Vec<crate::storage::ProjectRegistryProjection>,
    pub(super) archived_registry_projects: Vec<crate::storage::ProjectRegistryProjection>,
    pub(super) creation_open: bool,
    pub(super) creation_step: ProjectCreationStep,
    pub(super) creation_format: crate::editing_studio::CompositionAspectRatio,
    pub(super) creation_recipe: Option<usize>,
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
    pub(super) desktop_open_rx:
        Option<Receiver<super::editing_studio_capcut_conversion::DesktopExplorerOpenMessage>>,
    pub(super) desktop_open_generation: u64,
    pub(super) desktop_open_pending: bool,
    pub(super) desktop_open_error: Option<String>,
}

pub(super) struct CapCutUiState {
    pub(super) io: super::capcut_support::CapCutIoState,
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

pub(super) struct HyperFramesUiState {
    pub(super) io: super::hyperframes_support::HyperFramesUiIoState,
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

#[derive(Default, Clone, Copy)]
pub(super) struct AudacityReviewState {
    pub(super) variant_ready: bool,
    pub(super) awaits_validation: bool,
    pub(super) run_approved: bool,
    pub(super) audio_approval_matches: bool,
    pub(super) transcription_complete: bool,
    pub(super) capcut_preflight_matches: bool,
}

pub(super) struct AudacityUiState {
    pub(super) io: super::audacity_sources_support::AudacityUiIoState,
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
    pub(super) review: AudacityReviewState,
    pub(super) replace_existing: bool,
    pub(super) last_workflow_run_signature: String,
    pub(super) watch_poll_plan_pending: Option<Value>,
    pub(super) next_watch_poll: Instant,
}

pub(super) struct VectorizeUiState {
    pub(super) io: super::vectorize_support::VectorizeUiIoState,
    pub(super) sources_report: Option<Value>,
    pub(super) selected_media_id: String,
    pub(super) profile: String,
    pub(super) prompt: String,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
    pub(super) loading: bool,
    pub(super) request_started_at: Option<Instant>,
    pub(super) preflight: Option<Value>,
    pub(super) job_id: String,
    pub(super) registered_runs: BTreeSet<String>,
    pub(super) progress: Option<Value>,
    pub(super) progress_poll_at: Instant,
    pub(super) pending_studio_target: Option<VectorizeStudioTarget>,
}

#[derive(Clone, Debug)]
pub(super) struct VectorizeStudioTarget {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) source_path: String,
}

#[derive(Clone, Debug)]
pub(super) struct VectorizeStudioAction {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) asset_id: String,
    pub(super) source_path: String,
    pub(super) sha256: String,
}

#[derive(Clone, Debug)]
pub(super) struct VectorizeSvgOffer {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) path: String,
    pub(super) sha256: String,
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
    Text,
    Skills,
    Effects,
    Template,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EditingStudioCompactCompositionPane {
    Media,
    Text,
    Skills,
    Effects,
    Template,
    Rhythm,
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
    ReferenceComparison,
    #[default]
    FrameReview,
    VideoReview,
    Timeline,
    TextAudioWorkshop,
    AudioWorkshop,
    ScriptVisuals,
    Rhythm,
    CodeArtefacts,
}

impl EditingStudioView {
    pub(super) fn uses_composition_player(self) -> bool {
        matches!(
            self,
            Self::MontageVideo
                | Self::ReferenceComparison
                | Self::Timeline
                | Self::TextAudioWorkshop
                | Self::AudioWorkshop
                | Self::ScriptVisuals
                | Self::Rhythm
                | Self::CodeArtefacts
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum RhythmToolChoice {
    #[default]
    Broll,
    Recap,
    Sequencer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextAudioCompactPanel {
    Script,
    Preview,
    Inspector,
}

/// Onglet exclusif de la colonne gauche de l'atelier Texte & audio.
/// `Bibliothèque` est un tiroir superposé, piloté par `library_drawer_open`, hors de cet enum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TextAudioLeftTab {
    #[default]
    Script,
    Text,
    Captions,
    Skills,
}

pub(super) struct ScriptVisualsLoadMessage {
    pub(super) project_id: String,
    pub(super) composition_id: Option<String>,
    #[allow(clippy::type_complexity)]
    pub(super) result: Result<
        (
            Option<crate::editing_studio::ScriptVisualDocument>,
            Vec<crate::editing_studio::Composition>,
            Vec<crate::editing_studio::ScriptVisualTransferReceipt>,
            Vec<crate::editing_studio::ScriptVisualTransferOperation>,
            std::collections::HashSet<String>,
            Vec<crate::editing_studio::ScriptVisualCandidate>,
        ),
        String,
    >,
}

/// One message of the background local-media discovery for the Visuels
/// workspace. Candidates are delivered incrementally so the view never waits
/// for FFprobe or file hashing before it becomes usable.
pub(super) struct ScriptVisualLocalScanMessage {
    pub(super) project_id: String,
    pub(super) generation: u64,
    pub(super) event: ScriptVisualLocalScanEvent,
}

#[allow(clippy::large_enum_variant)]
pub(super) enum ScriptVisualLocalScanEvent {
    Candidate(crate::editing_studio::ScriptVisualCandidate),
    Finished,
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

pub(super) struct ReferenceComparisonUiState {
    pub(super) split_ratio: f32,
    pub(super) mute_montage_on_example_audio: bool,
    pub(super) slot_rects: [Option<eframe::egui::Rect>; 4],
    pub(super) pending_frame_capture: Option<PendingReferenceComparisonCapture>,
}

pub(super) struct PendingReferenceComparisonCapture {
    pub(super) request_id: String,
    pub(super) montage_rect: eframe::egui::Rect,
    pub(super) screen_rect: eframe::egui::Rect,
    pub(super) requested_at: std::time::Instant,
    pub(super) sender: std::sync::mpsc::Sender<Result<Vec<u8>, String>>,
}

impl Default for ReferenceComparisonUiState {
    fn default() -> Self {
        Self {
            split_ratio: 0.45,
            mute_montage_on_example_audio: false,
            slot_rects: [None; 4],
            pending_frame_capture: None,
        }
    }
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
    pub(super) composition_id: Option<String>,
    pub(super) generation: u64,
    pub(super) identity: Result<Option<(String, u64)>, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum ScriptVisualsSection {
    #[default]
    Visuals,
    ScriptPassages,
    Skills,
}

/// Sous-vue affichée lorsque la vue **Visuels** est trop étroite pour les trois colonnes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum ScriptVisualsCompactPanel {
    #[default]
    Gallery,
    Preview,
    Inspector,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScriptPassageTimelineDragState {
    pub(super) passage_id: String,
    pub(super) original_start_us: i64,
    pub(super) original_end_us: i64,
    pub(super) mode: ScriptVisualTimelineDragMode,
}

pub(super) struct ScriptVisualsUiState {
    pub(super) project_id: String,
    pub(super) loaded_composition_id: Option<String>,
    pub(super) loaded: bool,
    pub(super) loading: bool,
    pub(super) load_rx: Option<Receiver<ScriptVisualsLoadMessage>>,
    pub(super) local_scan_rx: Option<Receiver<ScriptVisualLocalScanMessage>>,
    pub(super) local_scan_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub(super) local_scan_generation: u64,
    pub(super) local_scan_running: bool,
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
    pub(super) gallery_width_override: Option<f32>,
    pub(super) inspector_width_override: Option<f32>,
    pub(super) inspector_metadata_expanded: bool,
    pub(super) inspector_rights_auto_expanded_candidate_id: Option<String>,
    pub(super) compact_panel: ScriptVisualsCompactPanel,
    pub(super) timeline_drag: Option<ScriptVisualTimelineDragState>,
    pub(super) script_drag: Option<ScriptPassageTimelineDragState>,
    pub(super) script_track_locked: bool,
    pub(super) script_track_visible: bool,
    pub(super) voice_track_locked: bool,
    pub(super) voice_track_muted: bool,
    pub(super) research_track_locked: bool,
    pub(super) research_track_visible: bool,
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
    pub(super) project_candidates: Vec<crate::editing_studio::ScriptVisualCandidate>,
    pub(super) preparation_drawer_override: Option<bool>,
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
    pub(super) pending_source_import: Option<crate::editing_studio::Composition>,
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
    pub(super) synced_active_composition_id: String,
    pub(super) destination_composition_id: String,
    pub(super) destination_track_id: String,
    pub(super) timeline_pixels_per_second: f32,
    pub(super) timeline_height: f32,
    #[allow(dead_code)]
    pub(super) timeline_pip_open: bool,
    pub(super) timeline_snapping: bool,
    pub(super) timeline_scroll_offset_override: Option<f32>,
    pub(super) timeline_last_scroll_x: f32,
    pub(super) undo_stack: Vec<crate::editing_studio::ScriptVisualDocument>,
    pub(super) redo_stack: Vec<crate::editing_studio::ScriptVisualDocument>,
    pub(super) timeline_drag_snapshot_pushed: bool,
    pub(super) timeline_vertical_scroll: f32,
    pub(super) research_clipboard: Option<crate::editing_studio::ScriptVisualDocument>,
    pub(super) research_transfer_rx:
        Option<Receiver<Result<(String, Option<crate::editing_studio::Composition>), String>>>,
}

impl Default for ScriptVisualsUiState {
    fn default() -> Self {
        Self {
            project_id: String::new(),
            loaded_composition_id: None,
            loaded: false,
            loading: false,
            load_rx: None,
            local_scan_rx: None,
            local_scan_cancel: None,
            local_scan_generation: 0,
            local_scan_running: false,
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
            gallery_width_override: None,
            inspector_width_override: None,
            inspector_metadata_expanded: false,
            inspector_rights_auto_expanded_candidate_id: None,
            compact_panel: ScriptVisualsCompactPanel::Gallery,
            timeline_drag: None,
            script_drag: None,
            script_track_locked: false,
            script_track_visible: true,
            voice_track_locked: false,
            voice_track_muted: false,
            research_track_locked: false,
            research_track_visible: true,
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
            project_candidates: Vec::new(),
            preparation_drawer_override: None,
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
            pending_source_import: None,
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
            synced_active_composition_id: String::new(),
            destination_composition_id: String::new(),
            destination_track_id: String::new(),
            timeline_pixels_per_second: 72.0,
            timeline_height: 280.0,
            timeline_pip_open: true,
            timeline_snapping: true,
            timeline_scroll_offset_override: None,
            timeline_last_scroll_x: 0.0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            timeline_drag_snapshot_pushed: false,
            timeline_vertical_scroll: 0.0,
            research_clipboard: None,
            research_transfer_rx: None,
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
    Two,
    Three,
    Four,
    Five,
    #[default]
    Six,
    Twelve,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FrameReviewRightTab {
    #[default]
    TimelineImages,
    DesignBoard,
    VideoCaptures,
}

pub(super) struct TimelineImagesUiState {
    pub(super) project_id: String,
    pub(super) composition_id: String,
    pub(super) selected_track_id: Option<String>,
    pub(super) visible_tracks_only: bool,
    pub(super) search_query: String,
    pub(super) sort: crate::editing_studio::TimelineImageSort,
    pub(super) selected_item_key: Option<String>,
    pub(super) grid_zoom: f32,
    pub(super) wheel_zoom_mode: bool,
    pub(super) grid_scroll_offset_y: f32,
    pub(super) grid_content_height: f32,
    pub(super) marker_draft: String,
    pub(super) show_send_to_board_confirm: bool,
    pub(super) send_to_board_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    pub(super) send_to_board_notice: Option<String>,
    pub(super) send_to_board_error: Option<String>,
    pub(super) preview_key: Option<(String, String)>,
    pub(super) preview_texture: Option<egui::TextureHandle>,
    pub(super) preview_loading_key: Option<(String, String)>,
    pub(super) preview_error: Option<String>,
    pub(super) preview_rx:
        Option<std::sync::mpsc::Receiver<((String, String), Result<egui::ColorImage, String>)>>,
}

impl Default for TimelineImagesUiState {
    fn default() -> Self {
        Self {
            project_id: String::new(),
            composition_id: String::new(),
            selected_track_id: None,
            visible_tracks_only: false,
            search_query: String::new(),
            sort: crate::editing_studio::TimelineImageSort::default(),
            selected_item_key: None,
            grid_zoom: 1.0,
            wheel_zoom_mode: false,
            grid_scroll_offset_y: 0.0,
            grid_content_height: 0.0,
            marker_draft: String::new(),
            show_send_to_board_confirm: false,
            send_to_board_rx: None,
            send_to_board_notice: None,
            send_to_board_error: None,
            preview_key: None,
            preview_texture: None,
            preview_loading_key: None,
            preview_error: None,
            preview_rx: None,
        }
    }
}

impl DesignBoardColumns {
    pub(super) fn count(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Five => 5,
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
    pub(super) broll_assembly: super::editing_studio_broll_ui::BrollAssemblyUiState,
    pub(super) code_artefacts: CodeArtefactsUiState,
    pub(super) reference_comparison: ReferenceComparisonUiState,
    pub(super) media_sourcing: super::editing_studio_media_sourcing::MediaSourcingState,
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
    pub(super) capcut_caption: super::editing_studio_capcut_ui::CapcutCaptionUiState,
    pub(super) timeline_composition_panel: EditingStudioCompositionPanel,
    pub(super) timeline_workspace_panel_open: bool,
    pub(super) timeline_inspector_panel_open: bool,
    pub(super) timeline_last_open_sidebar: Option<EditingStudioTimelineSidebar>,
    pub(super) timeline_workspace_width_override: Option<f32>,
    pub(super) timeline_inspector_width_override: Option<f32>,
    pub(super) frame_review_left_column_width_override: Option<f32>,
    pub(super) frame_review_timeline_height_override: Option<f32>,
    pub(super) design_timeline: DesignTimelineUiState,
    pub(super) video_review_list_width_override: Option<f32>,
    pub(super) view: EditingStudioView,
    pub(super) rhythm_tool: RhythmToolChoice,
    pub(super) rhythm_sequencer_layout: crate::editing_studio::image_sequencer::SequencerLayout,
    pub(super) rhythm_sequencer_cadence_us: Option<i64>,
    pub(super) rhythm_sequencer_new_open: bool,
    /// Posé chaque pass par l'écran du Studio : la sidebar affiche la section « Vues du Studio »,
    /// donc l'en-tête de navigation et les duplicatas de la barre de titre peuvent s'effacer.
    pub(super) studio_views_in_sidebar: bool,
    pub(super) studio_view_visibility_overrides:
        BTreeMap<String, BTreeMap<EditingStudioView, bool>>,
    pub(super) design_board_open: bool,
    pub(super) design_board_columns: DesignBoardColumns,
    pub(super) frame_review_right_tab: FrameReviewRightTab,
    pub(super) frame_review_tab_project_id: String,
    pub(super) timeline_images: TimelineImagesUiState,
    pub(super) library_search: String,
    pub(super) library_drawer_open: bool,
    pub(super) text_audio_compact_panel: Option<TextAudioCompactPanel>,
    pub(super) text_audio_left_tab: TextAudioLeftTab,
    pub(super) text_audio_text_search: String,
    pub(super) text_audio_open_text_inspector: bool,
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
    pub(super) visual_research_skill_expanded: BTreeSet<String>,
    pub(super) visual_research_skills_deleted: BTreeSet<String>,
    pub(super) visual_research_skills_loaded: bool,
    pub(super) visual_research_skill_last_deleted: Option<String>,
    pub(super) visual_research_skill_guide_open: Option<String>,
    pub(super) visual_research_skill_copied_notice: Option<String>,
    pub(super) visual_research_skill_selected_category: Option<String>,
    pub(super) text_audio_selected_passage: Option<String>,
    pub(super) text_audio_selected_token: Option<String>,
    pub(super) text_audio_selected_group: Option<String>,
    pub(super) text_audio_script_focus_clip_id: Option<String>,
    pub(super) text_audio_script_last_clip_id: Option<String>,
    pub(super) text_audio_timeline_reveal_clip_id: Option<String>,
    pub(super) text_audio_ui_project_id: String,
    pub(super) text_audio_last_composition_id: String,
    pub(super) text_audio_timeline_zoom: Option<f32>,
    pub(super) audio_timeline_zoom: Option<f32>,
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
    pub(super) vectorize_action_requested: Option<VectorizeStudioAction>,
    pub(super) vectorize_svg_offer: Option<VectorizeSvgOffer>,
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

#[derive(Default)]
pub(super) struct CodeArtefactsUiState {
    pub(super) filter_category: crate::editing_studio::CodeArtifactCategoryFilter,
    pub(super) filter_role: Option<crate::editing_studio::ArtifactCreativeRole>,
    pub(super) search_query: String,
    pub(super) selected_artifact_id: Option<String>,
    pub(super) scan_snapshot: Option<crate::editing_studio::ProjectCodeArtifactsSnapshot>,
    pub(super) scan_receiver: Option<
        std::sync::mpsc::Receiver<
            Result<crate::editing_studio::ProjectCodeArtifactsSnapshot, String>,
        >,
    >,
    pub(super) classification_receiver: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    pub(super) purge_receiver: Option<
        std::sync::mpsc::Receiver<Result<Vec<crate::editing_studio::ArtifactPurgeOutcome>, String>>,
    >,
    pub(super) last_scan_instant: Option<std::time::Instant>,
    pub(super) scan_project_id: String,
    pub(super) is_scanning: bool,
    pub(super) pending_delete_paths: Vec<String>,
    pub(super) preview_path: Option<std::path::PathBuf>,
    pub(super) preview_contents: Option<String>,
    pub(super) error: Option<String>,
    pub(super) notice: Option<String>,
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
    /// Sélectionne l'onglet exclusif de la colonne gauche ; `Bibliothèque` est un tiroir indépendant.
    pub(super) fn select_text_audio_left_tab(&mut self, tab: TextAudioLeftTab) {
        self.text_audio_left_tab = tab;
        self.text_motion_skill_guide_open = None;
        self.library_drawer_open = false;
    }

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
mod text_audio_left_tab_tests {
    use super::{EditingStudioUiState, TextAudioLeftTab};

    #[test]
    fn left_tabs_are_exclusive_and_close_the_library_drawer() {
        let mut state = EditingStudioUiState::default();
        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Script);

        state.library_drawer_open = true;
        state.text_motion_skill_guide_open = Some("kinetic_word_2d".into());
        state.select_text_audio_left_tab(TextAudioLeftTab::Text);

        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Text);
        assert!(!state.library_drawer_open);
        assert!(state.text_motion_skill_guide_open.is_none());

        state.select_text_audio_left_tab(TextAudioLeftTab::Captions);
        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Captions);
    }

    #[test]
    fn library_drawer_toggles_without_changing_the_left_tab() {
        let mut state = EditingStudioUiState::default();
        state.select_text_audio_left_tab(TextAudioLeftTab::Skills);

        state.library_drawer_open = true;
        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Skills);

        state.library_drawer_open = false;
        assert_eq!(state.text_audio_left_tab, TextAudioLeftTab::Skills);
    }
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
        assert!(EditingStudioView::ReferenceComparison.uses_composition_player());
        assert!(EditingStudioView::Timeline.uses_composition_player());
        assert!(EditingStudioView::TextAudioWorkshop.uses_composition_player());
        assert!(EditingStudioView::AudioWorkshop.uses_composition_player());
        assert!(EditingStudioView::Rhythm.uses_composition_player());
        assert!(EditingStudioView::CodeArtefacts.uses_composition_player());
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


include!("app_state/studio_ui_states.rs");
