//! Provider-independent commands delivered to the running GUI.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use crate::editing_studio::{BrollPacingStrategy, BrollUnderSupply, VideoScalingMode};
pub use tc_core::agent_runtime_contract::{
    PROTOCOL, SESSION_TTL_MS, STUDIO_PREVIEW_RANGE_UNSPECIFIED_US, validate_id,
};

pub const MAX_REQUEST_BYTES: u64 = 128 * 1024;
pub const STUDIO_PREVIEW_MAX_RANGE_US: i64 = 180_000_000;
pub const STUDIO_PREVIEW_AUTO_THRESHOLD_US: i64 = 600_000_000;
pub const STUDIO_PREVIEW_AUTO_DURATION_US: i64 = 180_000_000;

const fn unspecified_preview_boundary_us() -> i64 {
    STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
}

const fn is_unspecified_preview_boundary_us(value: &i64) -> bool {
    *value == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub schema_version: u32,
    pub request_id: String,
    pub session_id: String,
    pub agent_id: String,
    #[serde(default)]
    pub expected_project_id: Option<String>,
    #[serde(default = "default_timeout")]
    pub timeout_ms: i64,
    pub command: Command,
}

fn default_timeout() -> i64 {
    15_000
}
fn reveal_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkAreaCommand {
    Clear,
    MarkSelectedClip,
    SetIn { time_us: i64 },
    SetOut { time_us: i64 },
    Set {
        in_us: i64,
        out_us: i64,
        track_ids: Vec<String>,
    },
    SetTracks { track_ids: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TimelineLiveAction {
    Undo,
    Redo,
    Play,
    Pause,
    TogglePlay,
    CopySelected,
    CutSelected,
    PasteAtPlayhead,
    DuplicateSelected,
    CopyAttributes,
    PasteAttributes,
    GroupSelected,
    UngroupSelected,
    CreateCompoundSequence,
    DeleteSelected { ripple: bool },
    ValidateVoiceoverCandidate,
    DeleteLeftOfPlayhead,
    DeleteRightOfPlayhead,
    StepFrames { frames: i64 },
    StepSeconds { seconds: f64 },
    SeekStart,
    SeekEnd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioChronologyOperation {
    Select { composition_id: String },
    Create {},
    Rename { composition_id: String, name: String },
    Duplicate { composition_id: String },
    SetPrimary { composition_id: String },
    Reorder { composition_ids: Vec<String> },
    Delete {
        composition_id: String,
        expected_revision: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioViewVisibility {
    pub view: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioRenderOperation {
    /// Publishes the active composition as a new version in Bibliothèque → Rendus.
    StartFullExport {
        composition_id: String,
        expected_revision: u64,
    },
    /// Requests cancellation of the running full export.
    CancelExport {},
    /// Renders the current work area (optionally re-anchored first) for review.
    StartWorkAreaSubrender {
        composition_id: String,
        expected_revision: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        in_us: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        out_us: Option<i64>,
    },
    /// Stops the work-area sub-render playback and its pending job.
    StopSubrender {},
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioSilenceOperation {
    Analyze {
        composition_id: String,
        clip_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        threshold_db: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        minimum_silence_seconds: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge_padding_seconds: Option<f32>,
    },
    SetRangeIncluded { index: usize, included: bool },
    SetAllRangesIncluded { included: bool },
    Apply {
        composition_id: String,
        expected_revision: u64,
        #[serde(default)]
        confirm_full_clip_removal: bool,
    },
    Cancel {},
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioSpeechSensitivity {
    Prudent,
    Normal,
    Agressif,
}

impl StudioSpeechSensitivity {
    // key() removed (unused)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioSpeechCategory {
    SpokenVisible,
    SpokenHidden,
    NonSpoken,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioSpeechOperation {
    Analyze {
        composition_id: String,
        clip_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sensitivity: Option<StudioSpeechSensitivity>,
    },
    SetCategory {
        segment_index: usize,
        category: StudioSpeechCategory,
    },
    Apply {
        composition_id: String,
        expected_revision: u64,
    },
    Cancel {},
    Reset {},
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioTtsPurpose {
    Audition,
    Narration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioAudioTtsOperation {
    Open {
        text: String,
        purpose: StudioTtsPurpose,
        voice: String,
        language: String,
        profile: String,
    },
    Generate {
        text: String,
        purpose: StudioTtsPurpose,
        voice: String,
        language: String,
        profile: String,
    },
    Approve {},
    Insert {},
    Close {},
    /// Ouvre le panneau Google Gemini natif sans lancer de requête.
    OpenGemini {
        text: String,
        voice: String,
        #[serde(default)]
        style: String,
        #[serde(default)]
        model: String,
        #[serde(default)]
        max_chars_per_chunk: Option<usize>,
    },
    /// Lance une synthèse Gemini; `authorization` doit valoir `demande-explicite`.
    GenerateGemini {
        text: String,
        purpose: StudioTtsPurpose,
        voice: String,
        #[serde(default)]
        style: String,
        #[serde(default)]
        model: String,
        #[serde(default)]
        max_chars_per_chunk: Option<usize>,
        #[serde(default)]
        authorization: String,
    },
    ApproveGemini {
        purpose: StudioTtsPurpose,
    },
    InsertGemini {},
    ResetGemini {},
    /// Relance la génération d'une prise candidate de voiceover déjà sur la timeline.
    RegenerateCandidate {
        clip_id: String,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        edge_rate: Option<i32>,
    },
    RefreshProjectResults {},
    ReviewProjectResult {
        request_id: String,
        composition_id: String,
        review_status: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioSkillInput {
    pub name_fr: String,
    pub category_fr: String,
    pub summary_fr: String,
    pub intent_fr: String,
    pub use_when_fr: String,
    pub prompt_template_fr: String,
    #[serde(default)]
    pub markdown_guide: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioSkillsOperation {
    OpenGuide {
        section: crate::editing_studio::SkillSection,
        skill_id: String,
    },
    CloseGuide {},
    SetSoftDeleted {
        section: crate::editing_studio::SkillSection,
        skill_id: String,
        deleted: bool,
    },
    RestoreAll {
        section: crate::editing_studio::SkillSection,
    },
    Create {
        section: crate::editing_studio::SkillSection,
        skill: StudioSkillInput,
    },
    Update {
        section: crate::editing_studio::SkillSection,
        id: String,
        skill: StudioSkillInput,
    },
    /// Suppression définitive du profil local; exige `confirm: true`.
    HardDelete {
        section: crate::editing_studio::SkillSection,
        id: String,
        #[serde(default)]
        confirm: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioCapcutOperation {
    RunPreflight {},
    ImportCaptions {},
    RetryConversion {},
    SetTransitionWorkspace { open: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum BrowserNavDirection {
    Back,
    Forward,
    Reload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum BrowserControlOperation {
    NewTab {},
    ActivateTab { page_id: String },
    CloseTab { page_id: String },
    Navigation { direction: BrowserNavDirection },
    FocusAddress {},
    CreateSession { name: String },
    RenameSession { session_id: String, name: String },
    SwitchSession { session_id: String },
    EnsureBookmarkFolder { request_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioComparisonTransport {
    PlayPause,
    Pause,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioVideoTransport {
    PlayPause,
    Pause,
    Step,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioVideoCaptureMode {
    Intelligent,
    EverySecond,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioVideoCaptureOperation {
    SelectVideo { video_path: String },
    SetMode { mode: StudioVideoCaptureMode },
    Extract {},
    SelectFrame { index: usize },
    StepFrame { delta: i32 },
    Purge { confirm: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioScriptVisualsOperation {
    Select {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placement_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        candidate_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        passage_id: Option<String>,
    },
    ReloadDocument {
        confirm_discard_dirty: bool,
    },
    SaveDraft {},
    SelectShot {
        shot_id: String,
    },
    SelectScene {
        scene_id: String,
    },
    Seek {
        playhead_us: i64,
    },
    Refresh {},
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioComparisonReview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<StudioComparisonTransport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_frames: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub montage_linked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_count: Option<u8>,
    #[serde(
        default,
        deserialize_with = "deserialize_present_nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub focused_slot: Option<Option<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_catalog: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_slot: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solo_audio: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute_montage_on_example_audio: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seek_us: Option<i64>,
    #[serde(
        default,
        deserialize_with = "deserialize_present_nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub loop_in_us: Option<Option<i64>>,
    #[serde(
        default,
        deserialize_with = "deserialize_present_nullable",
        skip_serializing_if = "Option::is_none"
    )]
    pub loop_out_us: Option<Option<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_enabled: Option<bool>,
}

/// Distinguishes a missing field (`None`) from an explicit `null` (`Some(None)`).
fn deserialize_present_nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioVideoReview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport: Option<StudioVideoTransport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_frames: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioDesignReview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_composition: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "review", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioReviewOperation {
    Comparison(StudioComparisonReview),
    Video(StudioVideoReview),
    Design(StudioDesignReview),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ShellAppearance {
    Light,
    Dark,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ShellDensity {
    Standard,
    Compact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ShellPanelDock {
    Right,
    Bottom,
}

/// Bounded shell preferences: each field is optional and at most one of the
/// three profile settings (`ui_appearance`, `ui_density`,
/// `browser_restore_tabs`) is accepted per request because the settings worker
/// serializes its writes. The compact Studio layout uses an explicit persisted
/// override; older profiles without one keep the responsive default.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShellPreferences {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_appearance: Option<ShellAppearance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_density: Option<ShellDensity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser_restore_tabs: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_dock: Option<ShellPanelDock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_expanded: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editing_studio_compact_layout: Option<bool>,
    #[serde(default)]
    pub reset_layout: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkPanelOperation {
    /// Closes one open panel view; background work owned by that view keeps running.
    CloseTab { tab: String },
    /// Opens one canonical project dossier in the Dossier tab, optionally selecting a document.
    OpenDossier {
        folder_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active_document: Option<String>,
    },
    /// Selects the active document of the dossier already open in the dock.
    SelectDocument { active_document: String },
    /// Opens one media file that belongs to the active project in the Media viewer.
    OpenMedia { path: String },
    /// Opens the registered artifact of the active project in its integrated
    /// video, image, audio or text preview. Never writes the artifact.
    OpenArtifactPreview { artifact_id: String },
    CloseMedia {},
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Navigate {
        destination: String,
    },
    SelectProject {
        project_id: String,
    },
    StudioReveal {
        project_id: String,
        #[serde(default = "default_studio_view")]
        view: String,
    },
    StudioAudioTts {
        project_id: String,
        operation: StudioAudioTtsOperation,
    },
    StudioReviewControl {
        project_id: String,
        review: StudioReviewOperation,
    },
    /// Starts, cancels or stops the full export and the work-area sub-render.
    StudioRenderControl {
        project_id: String,
        operation: StudioRenderOperation,
    },
    /// Drives the pause analysis and applies the selected silence cuts.
    StudioSilenceControl {
        project_id: String,
        operation: StudioSilenceOperation,
    },
    /// Drives the local speech classification of one video clip.
    StudioSpeechControl {
        project_id: String,
        operation: StudioSpeechOperation,
    },
    /// Drives the ephemeral video-capture panel of the Studio.
    StudioVideoCaptureControl {
        project_id: String,
        operation: StudioVideoCaptureOperation,
    },
    /// Drives the open `Visuels du script` panel: selection, reload and save.
    StudioScriptVisualsControl {
        project_id: String,
        operation: StudioScriptVisualsOperation,
    },
    /// Catalogue, CRUD, corbeille et guide des skills du Studio.
    StudioSkillsControl {
        project_id: String,
        operation: StudioSkillsOperation,
    },
    /// Précontrôle et import des sous-titres CapCut; l'écriture réelle reste
    /// une décision humaine dans l'interface Desktop.
    StudioCapcutControl {
        project_id: String,
        operation: StudioCapcutOperation,
    },
    /// Onglets, navigation et sessions du navigateur CEF intégré.
    BrowserControl {
        operation: BrowserControlOperation,
    },
    /// Bounded, persisted shell preferences applied through the same helpers as
    /// the Settings screen.
    ShellPreferences { preferences: ShellPreferences },
    /// Targeted control of the shared work panel: close one view, drive the
    /// project Dossier, or open/close one project media in the viewer.
    WorkPanelControl { operation: WorkPanelOperation },
    StudioPanels {
        project_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        composition_panel: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rhythm_tool: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace_panel_open: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        inspector_panel_open: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        view_visibility: Option<Vec<StudioViewVisibility>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        design_board_columns: Option<u8>,
    },
    StudioTimeline {
        project_id: String,
        composition_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clip_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        playhead_us: Option<i64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zoom: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_seconds: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selected_clip_ids: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selected_track_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snap_enabled: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main_track_magnet_enabled: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        work_area: Option<WorkAreaCommand>,
    },
    /// `live_action` keeps the `action` discriminant free; see
    /// `TimelineLiveAction` for the accepted values.
    StudioTimelineAction {
        project_id: String,
        composition_id: String,
        live_action: TimelineLiveAction,
    },
    StudioChronology {
        project_id: String,
        operation: StudioChronologyOperation,
    },
    StudioPreview {
        project_id: String,
        composition_id: String,
        expected_revision: u64,
        #[serde(
            default = "unspecified_preview_boundary_us",
            skip_serializing_if = "is_unspecified_preview_boundary_us"
        )]
        start_us: i64,
        #[serde(
            default = "unspecified_preview_boundary_us",
            skip_serializing_if = "is_unspecified_preview_boundary_us"
        )]
        end_us: i64,
        #[serde(default)]
        frame_times_us: Vec<i64>,
    },
    StudioProposalPreview {
        project_id: String,
        composition_id: String,
        set_id: String,
        proposal_id: String,
        expected_revision: u64,
        start_us: i64,
        end_us: i64,
        #[serde(default)]
        frame_times_us: Vec<i64>,
    },
    StudioAssembleBroll {
        project_id: String,
        composition_id: String,
        target_track_id: String,
        #[serde(default)]
        source_media_paths: Vec<String>,
        #[serde(default = "broll_start_unspecified_us")]
        start_us: i64,
        duration_us: i64,
        strategy: BrollPacingStrategy,
        scaling_mode: VideoScalingMode,
        #[serde(default)]
        under_supply: BrollUnderSupply,
    },
    /// Acquire or renew the native CanvasRenderer surface for a bounded render
    /// lease. Repeating the same lease id is idempotent.
    CanvasRendererAcquire {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
    },
    /// Release the matching native CanvasRenderer render lease; the hidden CEF
    /// worker remains warm for the next render.
    CanvasRendererRelease {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
    },
    /// Authorize the single exact loopback page owned by a CanvasRenderer lease.
    CanvasRendererAuthorize {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
        url: String,
    },
    /// Close and quarantine a renderer whose page could not be reset safely.
    CanvasRendererQuarantine {
        project_id: String,
        lease_id: String,
        owner_run_id: String,
    },
    Panel {
        tab: String,
    },
    BrowserNavigate {
        url: String,
    },
    BrowserNavigateInSession {
        url: String,
        browser_session_id: String,
        /// Onglet de sonde : ne prend jamais l’affichage et refuse de relancer un
        /// navigateur utilisé à la main (`MANUAL_SESSION_ACTIVE`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        background: bool,
    },
    BrowserMode {
        controlled: bool,
    },
    Refresh,
    Snapshot,
    Input {
        expected_destination: String,
        event: InputEvent,
    },
    Message {
        text: String,
        #[serde(default)]
        project_id: Option<String>,
        #[serde(default)]
        links: Vec<Link>,
        #[serde(default = "reveal_default")]
        reveal: bool,
    },
}

fn default_studio_view() -> String {
    "design".into()
}

fn broll_start_unspecified_us() -> i64 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Modifiers {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum InputEvent {
    Click {
        x: f32,
        y: f32,
    },
    Pointer {
        x: f32,
        y: f32,
        phase: String,
    },
    Text {
        text: String,
    },
    Key {
        key: String,
        #[serde(default)]
        modifiers: Modifiers,
    },
    Scroll {
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
    },
}
impl InputEvent {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Text { text } => {
                if text.is_empty() || text.len() > 32768 {
                    return Err("Texte vide ou supérieur à 32 Kio.".into());
                }
            }
            Self::Key { key, .. } => {
                validate_id(key, "key")?;
            }
            Self::Click { x, y } | Self::Pointer { x, y, .. } | Self::Scroll { x, y, .. } => {
                if !x.is_finite()
                    || !y.is_finite()
                    || !(0.0..=20000.0).contains(x)
                    || !(0.0..=20000.0).contains(y)
                {
                    return Err("Coordonnées en points logiques UI v2 hors limites.".into());
                }
            }
        }
        if let Self::Pointer { phase, .. } = self
            && !matches!(phase.as_str(), "move" | "down" | "up") {
                return Err("phase doit être move, down ou up.".into());
            }
        if let Self::Scroll {
            delta_x, delta_y, ..
        } = self
            && (!delta_x.is_finite()
                || !delta_y.is_finite()
                || delta_x.abs() > 10000.0
                || delta_y.abs() > 10000.0)
            {
                return Err("Défilement hors limites.".into());
            }
        Ok(())
    }
}

fn validate_timeline_time(time_us: i64, name: &str) -> Result<(), String> {
    if !(0..=21_600_000_000).contains(&time_us) {
        return Err(format!("{name} doit rester entre 0 et 21 600 secondes."));
    }
    Ok(())
}

fn validate_work_area(work_area: &WorkAreaCommand) -> Result<(), String> {
    match work_area {
        WorkAreaCommand::Clear | WorkAreaCommand::MarkSelectedClip => Ok(()),
        WorkAreaCommand::SetIn { time_us } => validate_timeline_time(*time_us, "time_us"),
        WorkAreaCommand::SetOut { time_us } => validate_timeline_time(*time_us, "time_us"),
        WorkAreaCommand::Set {
            in_us,
            out_us,
            track_ids,
        } => {
            validate_timeline_time(*in_us, "in_us")?;
            validate_timeline_time(*out_us, "out_us")?;
            if out_us <= in_us {
                return Err("work_area set exige out_us supérieur à in_us.".into());
            }
            for track_id in track_ids {
                validate_id(track_id, "track_id")?;
            }
            Ok(())
        }
        WorkAreaCommand::SetTracks { track_ids } => {
            for track_id in track_ids {
                validate_id(track_id, "track_id")?;
            }
            Ok(())
        }
    }
}

pub fn validate_text(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 32_768 {
        return Err("Message vide ou supérieur à 32 Kio.".into());
    }
    Ok(())
}

fn validate_audio_tts_operation(operation: &StudioAudioTtsOperation) -> Result<(), String> {
    let (StudioAudioTtsOperation::Open {
        text,
        purpose,
        voice,
        language,
        profile,
    }
    | StudioAudioTtsOperation::Generate {
        text,
        purpose,
        voice,
        language,
        profile,
    }) = operation
    else {
        return Ok(());
    };
    let max_chars = match purpose {
        StudioTtsPurpose::Audition => 1_500,
        StudioTtsPurpose::Narration => 20_000,
    };
    if text.trim().is_empty() || text.chars().count() > max_chars {
        return Err(format!(
            "Le texte TTS doit contenir de 1 à {max_chars} caractères."
        ));
    }
    validate_id(voice, "voice")?;
    if crate::editing_studio::is_forbidden_voice(voice, voice) {
        return Err("Cette voix est interdite dans Track Content.".into());
    }
    if !matches!(language.as_str(), "auto" | "fr" | "en" | "es" | "it" | "de" | "pt") {
        return Err("language doit être auto, fr, en, es, it, de ou pt.".into());
    }
    if !matches!(profile.as_str(), "natural" | "warm" | "clear" | "dynamic") {
        return Err("profile doit être natural, warm, clear ou dynamic.".into());
    }
    let voice_entry = crate::editing_studio::resolve_voice_by_key_and_language(voice, language)
        .ok_or("voice doit être une clé exacte du catalogue TTS compatible avec language.")?;
    if voice != voice_entry.key.as_str() {
        return Err("voice doit utiliser la clé exacte en minuscules du catalogue TTS.".into());
    }
    Ok(())
}

fn validate_gemini_text(text: &str, purpose: Option<StudioTtsPurpose>) -> Result<(), String> {
    let max_chars = match purpose {
        Some(StudioTtsPurpose::Audition) => 1_500,
        Some(StudioTtsPurpose::Narration) | None => 20_000,
    };
    if text.trim().is_empty() || text.chars().count() > max_chars {
        return Err(format!(
            "Le texte Gemini doit contenir de 1 à {max_chars} caractères."
        ));
    }
    Ok(())
}

fn validate_gemini_options(
    voice: &str,
    style: &str,
    model: &str,
    max_chars_per_chunk: Option<usize>,
) -> Result<(), String> {
    validate_id(voice, "voice")?;
    if style.chars().count() > 500 {
        return Err("style Gemini est limité à 500 caractères.".into());
    }
    if model.chars().count() > 80 {
        return Err("model Gemini est limité à 80 caractères.".into());
    }
    if let Some(max_chars) = max_chars_per_chunk
        && !(500..=12_000).contains(&max_chars)
    {
        return Err("max_chars_per_chunk doit être compris entre 500 et 12 000.".into());
    }
    Ok(())
}

fn validate_audio_tts_extended_operation(
    operation: &StudioAudioTtsOperation,
) -> Result<(), String> {
    match operation {
        StudioAudioTtsOperation::OpenGemini {
            text,
            voice,
            style,
            model,
            max_chars_per_chunk,
        } => {
            validate_gemini_text(text, None)?;
            validate_gemini_options(voice, style, model, *max_chars_per_chunk)?;
        }
        StudioAudioTtsOperation::GenerateGemini {
            text,
            purpose,
            voice,
            style,
            model,
            max_chars_per_chunk,
            authorization,
        } => {
            if authorization.trim() != "demande-explicite" {
                return Err(
                    "La génération Google Gemini exige authorization=\"demande-explicite\"."
                        .into(),
                );
            }
            validate_gemini_text(text, Some(*purpose))?;
            validate_gemini_options(voice, style, model, *max_chars_per_chunk)?;
        }
        StudioAudioTtsOperation::ApproveGemini { .. }
        | StudioAudioTtsOperation::InsertGemini {}
        | StudioAudioTtsOperation::ResetGemini {}
        | StudioAudioTtsOperation::RefreshProjectResults {} => {}
        StudioAudioTtsOperation::RegenerateCandidate {
            clip_id,
            text,
            edge_rate,
        } => {
            validate_id(clip_id, "clip_id")?;
            if let Some(text) = text
                && (text.trim().is_empty() || text.chars().count() > 20_000)
            {
                return Err("Le texte de régénération doit contenir de 1 à 20 000 caractères.".into());
            }
            if edge_rate.is_some_and(|rate| !(-50..=100).contains(&rate)) {
                return Err("edge_rate doit être compris entre -50 et 100.".into());
            }
        }
        StudioAudioTtsOperation::ReviewProjectResult {
            request_id,
            composition_id,
            review_status,
        } => {
            validate_id(request_id, "request_id")?;
            validate_id(composition_id, "composition_id")?;
            if !matches!(review_status.as_str(), "pending" | "approved" | "rejected") {
                return Err("review_status doit être pending, approved ou rejected.".into());
            }
        }
        StudioAudioTtsOperation::Open { .. }
        | StudioAudioTtsOperation::Generate { .. }
        | StudioAudioTtsOperation::Approve {}
        | StudioAudioTtsOperation::Insert {}
        | StudioAudioTtsOperation::Close {} => {}
    }
    Ok(())
}

fn validate_skill_input(skill: &StudioSkillInput) -> Result<(), String> {
    for (field, value) in [
        ("name_fr", &skill.name_fr),
        ("category_fr", &skill.category_fr),
        ("summary_fr", &skill.summary_fr),
        ("intent_fr", &skill.intent_fr),
        ("use_when_fr", &skill.use_when_fr),
        ("prompt_template_fr", &skill.prompt_template_fr),
    ] {
        if value.trim().is_empty() {
            return Err(format!("Le champ {field} du skill est obligatoire."));
        }
        if value.chars().count() > 20_000 {
            return Err(format!("Le champ {field} du skill est limité à 20 000 caractères."));
        }
    }
    if skill.markdown_guide.chars().count() > 60_000 {
        return Err("Le guide Markdown du skill est limité à 60 000 caractères.".into());
    }
    Ok(())
}

fn validate_skills_operation(operation: &StudioSkillsOperation) -> Result<(), String> {
    match operation {
        StudioSkillsOperation::OpenGuide { skill_id, .. }
        | StudioSkillsOperation::SetSoftDeleted { skill_id, .. } => {
            validate_id(skill_id, "skill_id")?;
        }
        StudioSkillsOperation::Update { id, skill, .. } => {
            validate_id(id, "id")?;
            validate_skill_input(skill)?;
        }
        StudioSkillsOperation::HardDelete { id, .. } => validate_id(id, "id")?,
        StudioSkillsOperation::Create { skill, .. } => validate_skill_input(skill)?,
        StudioSkillsOperation::CloseGuide {} | StudioSkillsOperation::RestoreAll { .. } => {}
    }
    Ok(())
}

fn validate_browser_control_operation(
    operation: &BrowserControlOperation,
) -> Result<(), String> {
    let validate_session_name = |name: &str| -> Result<(), String> {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 48 {
            return Err("Le nom de session doit contenir de 1 à 48 caractères.".into());
        }
        Ok(())
    };
    match operation {
        BrowserControlOperation::NewTab {}
        | BrowserControlOperation::FocusAddress {}
        | BrowserControlOperation::Navigation { .. } => {}
        BrowserControlOperation::ActivateTab { page_id }
        | BrowserControlOperation::CloseTab { page_id } => validate_id(page_id, "page_id")?,
        BrowserControlOperation::CreateSession { name } => validate_session_name(name)?,
        BrowserControlOperation::RenameSession { session_id, name } => {
            validate_id(session_id, "session_id")?;
            validate_session_name(name)?;
        }
        BrowserControlOperation::SwitchSession { session_id } => {
            validate_id(session_id, "session_id")?
        }
        BrowserControlOperation::EnsureBookmarkFolder { request_id } => {
            validate_id(request_id, "request_id")?
        }
    }
    Ok(())
}

fn validate_video_capture_operation(
    operation: &StudioVideoCaptureOperation,
) -> Result<(), String> {
    match operation {
        StudioVideoCaptureOperation::SelectVideo { video_path } => {
            if video_path.trim().is_empty() || video_path.len() > 4096 {
                return Err("video_path doit désigner un fichier vidéo du projet.".into());
            }
        }
        StudioVideoCaptureOperation::SetMode { .. }
        | StudioVideoCaptureOperation::Extract {}
        | StudioVideoCaptureOperation::Purge { .. } => {}
        StudioVideoCaptureOperation::SelectFrame { index } => {
            if *index > 100_000 {
                return Err("index de frame hors limites.".into());
            }
        }
        StudioVideoCaptureOperation::StepFrame { delta } => {
            if !(-1_000..=1_000).contains(delta) {
                return Err("delta doit être compris entre -1000 et 1000.".into());
            }
        }
    }
    Ok(())
}

fn validate_script_visuals_operation(
    operation: &StudioScriptVisualsOperation,
) -> Result<(), String> {
    match operation {
        StudioScriptVisualsOperation::Select {
            placement_id,
            candidate_id,
            passage_id,
        } => {
            if placement_id.is_none() && candidate_id.is_none() && passage_id.is_none() {
                return Err("La sélection Visuels du script doit fournir au moins un identifiant.".into());
            }
            for id in [placement_id, candidate_id, passage_id].into_iter().flatten() {
                validate_id(id, "id")?;
            }
        }
        StudioScriptVisualsOperation::SelectShot { shot_id } => validate_id(shot_id, "shot_id")?,
        StudioScriptVisualsOperation::SelectScene { scene_id } => {
            validate_id(scene_id, "scene_id")?;
        }
        StudioScriptVisualsOperation::Seek { playhead_us } => {
            if *playhead_us < 0 {
                return Err("playhead_us doit être positif ou nul.".into());
            }
        }
        StudioScriptVisualsOperation::ReloadDocument { .. }
        | StudioScriptVisualsOperation::SaveDraft {}
        | StudioScriptVisualsOperation::Refresh {} => {}
    }
    Ok(())
}

fn validate_review_operation(review: &StudioReviewOperation) -> Result<(), String> {
    match review {
        StudioReviewOperation::Comparison(control) => {
            if control.transport.is_none()
                && control.step_frames.is_none()
                && control.slot.is_none()
                && control.linked.is_none()
                && control.montage_linked.is_none()
                && control.visible_count.is_none()
                && control.focused_slot.is_none()
                && control.refresh_catalog.is_none()
                && control.source_id.is_none()
                && control.clear_slot.is_none()
                && control.solo_audio.is_none()
                && control.mute_montage_on_example_audio.is_none()
                && control.seek_us.is_none()
                && control.loop_in_us.is_none()
                && control.loop_out_us.is_none()
                && control.loop_enabled.is_none()
            {
                return Err("La révision de comparaison doit fournir au moins un réglage.".into());
            }
            if control.step_frames.is_some_and(|frames| {
                control.transport != Some(StudioComparisonTransport::Step)
                    || frames == 0
                    || !(-1_000..=1_000).contains(&frames)
            }) {
                return Err("step_frames exige transport=step et une valeur de -1000 à 1000.".into());
            }
            if control.linked.is_some() && control.slot.is_none() {
                return Err("linked exige slot entre 1 et 4.".into());
            }
            if control.slot.is_some_and(|slot| !(1..=4).contains(&slot)) {
                return Err("slot doit être compris entre 1 et 4.".into());
            }
            if let Some(count) = control.visible_count
                && !(1..=4).contains(&count)
            {
                return Err("visible_count doit être compris entre 1 et 4.".into());
            }
            if let Some(Some(focused)) = control.focused_slot
                && !(1..=4).contains(&focused)
            {
                return Err("focused_slot doit être compris entre 1 et 4.".into());
            }
            if let (Some(Some(focused)), Some(count)) =
                (control.focused_slot, control.visible_count)
                && focused > count
            {
                return Err("focused_slot doit viser un slot visible.".into());
            }
            let slot_scoped = control.source_id.is_some()
                || control.clear_slot.is_some()
                || control.solo_audio.is_some()
                || control.seek_us.is_some()
                || control.loop_in_us.is_some()
                || control.loop_out_us.is_some()
                || control.loop_enabled.is_some();
            if slot_scoped && control.slot.is_none() {
                return Err(
                    "source_id, clear_slot, solo_audio, seek_us et les boucles exigent slot entre 1 et 4."
                        .into(),
                );
            }
            if control.source_id.is_some() && control.clear_slot == Some(true) {
                return Err("source_id et clear_slot ne peuvent pas être combinés.".into());
            }
            if control.clear_slot == Some(true)
                && (control.linked.is_some()
                    || control.solo_audio.is_some()
                    || control.seek_us.is_some()
                    || control.loop_in_us.is_some()
                    || control.loop_out_us.is_some()
                    || control.loop_enabled.is_some())
            {
                return Err(
                    "clear_slot=true ne peut pas être combiné avec linked, solo_audio, seek_us ou les boucles."
                        .into(),
                );
            }
            if control.seek_us.is_some_and(|seek| seek < 0) {
                return Err("seek_us doit être positif ou nul.".into());
            }
            if control.transport == Some(StudioComparisonTransport::Step)
                && control.step_frames.is_none()
            {
                return Err("Le pas de comparaison exige step_frames.".into());
            }
        }
        StudioReviewOperation::Video(control) => {
            if control.transport.is_none()
                && control.step_frames.is_none()
                && control.render_id.is_none()
                && control.version_id.is_none()
            {
                return Err("La révision vidéo doit fournir au moins un réglage.".into());
            }
            if control.render_id.is_some() && control.version_id.is_some() {
                return Err("Sélectionne un render ou une version, pas les deux.".into());
            }
            if control.render_id.is_some() && control.transport.is_some() {
                return Err(
                    "Sélectionne le rendu dans une commande, puis le transport après le rafraîchissement des versions."
                        .into(),
                );
            }
            if control.step_frames.is_some_and(|frames| {
                control.transport != Some(StudioVideoTransport::Step)
                    || frames == 0
                    || !(-1_000..=1_000).contains(&frames)
            }) {
                return Err("step_frames exige transport=step et une valeur de -1000 à 1000.".into());
            }
            if control.transport == Some(StudioVideoTransport::Step)
                && control.step_frames.is_none()
            {
                return Err("Le pas vidéo exige step_frames.".into());
            }
            if let Some(id) = control.render_id.as_deref().or(control.version_id.as_deref()) {
                validate_id(id, "render_id/version_id")?;
            }
        }
        StudioReviewOperation::Design(control) => {
            if control.revision_id.is_none()
                && control.anchor_mode.is_none()
                && control.zoom.is_none()
                && control.fit.is_none()
                && control.compare.is_none()
                && control.pan.is_none()
                && control.sync_composition.is_none()
            {
                return Err("La révision design doit fournir au moins un réglage.".into());
            }
            if let Some(pan) = control.pan
                && (pan.iter().any(|value| !value.is_finite())
                    || pan.iter().any(|value| !(-10_000.0..=10_000.0).contains(value)))
            {
                return Err("pan doit rester dans -10000..=10000 points.".into());
            }
            if let Some(id) = &control.revision_id {
                validate_id(id, "revision_id")?;
            }
            if let Some(mode) = &control.anchor_mode
                && !matches!(mode.as_str(), "none" | "general" | "point" | "region")
            {
                return Err("anchor_mode doit être none, general, point ou region.".into());
            }
            if control.zoom.is_some_and(|zoom| !zoom.is_finite() || !(0.4..=5.0).contains(&zoom)) {
                return Err("zoom doit être compris entre 0,4 et 5.".into());
            }
            if control.fit == Some(true) && control.zoom.is_some() {
                return Err("fit et zoom ne peuvent pas être combinés.".into());
            }
            if control.fit == Some(true) && control.pan.is_some() {
                return Err("fit et pan ne peuvent pas être combinés.".into());
            }
        }
    }
    Ok(())
}

fn validate_render_operation(operation: &StudioRenderOperation) -> Result<(), String> {
    match operation {
        StudioRenderOperation::StartFullExport { composition_id, .. } => {
            validate_id(composition_id, "composition_id")?;
        }
        StudioRenderOperation::CancelExport {} | StudioRenderOperation::StopSubrender {} => {}
        StudioRenderOperation::StartWorkAreaSubrender {
            composition_id,
            in_us,
            out_us,
            ..
        } => {
            validate_id(composition_id, "composition_id")?;
            match (in_us, out_us) {
                (None, None) => {}
                (Some(in_us), Some(out_us)) => {
                    validate_timeline_time(*in_us, "in_us")?;
                    validate_timeline_time(*out_us, "out_us")?;
                    if out_us <= in_us {
                        return Err("start_work_area_subrender exige out_us supérieur à in_us.".into());
                    }
                    if !(1_000_000..=30_000_000).contains(&out_us.saturating_sub(*in_us)) {
                        return Err(
                            "Le rendu test exige une plage de 1 à 30 secondes.".into(),
                        );
                    }
                }
                _ => {
                    return Err(
                        "in_us et out_us doivent être fournis ensemble ou omis ensemble."
                            .into(),
                    );
                }
            }
        }
    }
    Ok(())
}

fn validate_silence_operation(operation: &StudioSilenceOperation) -> Result<(), String> {
    match operation {
        StudioSilenceOperation::Analyze {
            composition_id,
            clip_id,
            threshold_db,
            minimum_silence_seconds,
            edge_padding_seconds,
        } => {
            validate_id(composition_id, "composition_id")?;
            validate_id(clip_id, "clip_id")?;
            if threshold_db.is_some_and(|value| !value.is_finite() || !(-60.0..=-6.0).contains(&value))
            {
                return Err("threshold_db doit être compris entre -60 et -6 dB.".into());
            }
            if minimum_silence_seconds
                .is_some_and(|value| !value.is_finite() || !(0.20..=5.0).contains(&value))
            {
                return Err("minimum_silence_seconds doit être compris entre 0,20 et 5 s.".into());
            }
            if edge_padding_seconds
                .is_some_and(|value| !value.is_finite() || !(0.0..=0.5).contains(&value))
            {
                return Err("edge_padding_seconds doit être compris entre 0 et 0,50 s.".into());
            }
        }
        StudioSilenceOperation::SetRangeIncluded { index, .. } => {
            if *index > 100_000 {
                return Err("index de plage hors limites.".into());
            }
        }
        StudioSilenceOperation::SetAllRangesIncluded { .. } => {}
        StudioSilenceOperation::Apply {
            composition_id, ..
        } => {
            validate_id(composition_id, "composition_id")?;
        }
        StudioSilenceOperation::Cancel {} => {}
    }
    Ok(())
}

fn validate_speech_operation(operation: &StudioSpeechOperation) -> Result<(), String> {
    match operation {
        StudioSpeechOperation::Analyze {
            composition_id,
            clip_id,
            ..
        } => {
            validate_id(composition_id, "composition_id")?;
            validate_id(clip_id, "clip_id")?;
        }
        StudioSpeechOperation::SetCategory { segment_index, .. } => {
            if *segment_index > 100_000 {
                return Err("segment_index hors limites.".into());
            }
        }
        StudioSpeechOperation::Apply {
            composition_id, ..
        } => {
            validate_id(composition_id, "composition_id")?;
        }
        StudioSpeechOperation::Cancel {} | StudioSpeechOperation::Reset {} => {}
    }
    Ok(())
}

fn validate_shell_preferences(preferences: &ShellPreferences) -> Result<(), String> {
    let profile_settings = usize::from(preferences.ui_appearance.is_some())
        + usize::from(preferences.ui_density.is_some())
        + usize::from(preferences.browser_restore_tabs.is_some());
    if profile_settings > 1 {
        return Err(
            "shell_preferences n’enregistre qu’un réglage de profil à la fois : ui_appearance, ui_density ou browser_restore_tabs."
                .into(),
        );
    }
    let has_layout_setting = preferences.panel_visible.is_some()
        || preferences.panel_dock.is_some()
        || preferences.panel_expanded.is_some()
        || preferences.editing_studio_compact_layout.is_some();
    if preferences.reset_layout && (profile_settings > 0 || has_layout_setting) {
        return Err("reset_layout doit être utilisé seul dans shell_preferences.".into());
    }
    if profile_settings == 0 && !has_layout_setting && !preferences.reset_layout {
        return Err("shell_preferences doit fournir au moins un réglage.".into());
    }
    if preferences.panel_expanded == Some(true) && preferences.panel_visible == Some(false) {
        return Err("panel_expanded=true exige un panneau visible.".into());
    }
    Ok(())
}

pub fn validate_dossier_document(document: &str) -> Result<(), String> {
    if matches!(document, "Info.md" | "plan.md" | "Prompts.md" | "users.md") {
        return Ok(());
    }
    let Some(name) = document.strip_prefix("prompt:") else {
        return Err(
            "document doit être Info.md, plan.md, Prompts.md, users.md ou prompt:<fichier>.".into(),
        );
    };
    let components = name.split('/').collect::<Vec<_>>();
    let valid_shape = match components.as_slice() {
        [file] => !file.is_empty(),
        ["Scenes", file] => !file.is_empty(),
        _ => false,
    };
    if name.len() > 160
        || !valid_shape
        || components.iter().any(|component| {
            component.is_empty()
                || *component == "."
                || *component == ".."
                || component
                    .chars()
                    .any(|character| matches!(character, '\\' | ':' | '\0'))
        })
    {
        return Err("Le nom du fichier prompt du dossier est invalide.".into());
    }
    Ok(())
}

fn validate_work_panel_operation(operation: &WorkPanelOperation) -> Result<(), String> {
    match operation {
        WorkPanelOperation::CloseTab { tab } => {
            if matches!(tab.as_str(), "home" | "agents") {
                return Err("L’onglet Accueil ne peut pas être fermé.".into());
            }
            if tab == "output" {
                return Err(
                    "La vue Output a été retirée; ouvre la destination agent-scripts.".into(),
                );
            }
            if !matches!(
                tab.as_str(),
                "terminal"
                    | "journal"
                    | "ports"
                    | "browser"
                    | "artifact-preview"
                    | "media-viewer"
                    | "dossier"
            ) {
                return Err(
                    "Vue du panneau inconnue : terminal, journal, ports, browser, artifact-preview, media-viewer ou dossier."
                        .into(),
                );
            }
        }
        WorkPanelOperation::OpenDossier {
            folder_id,
            active_document,
        } => {
            validate_id(folder_id, "folder_id")?;
            if let Some(document) = active_document {
                validate_dossier_document(document)?;
            }
        }
        WorkPanelOperation::SelectDocument { active_document } => {
            validate_dossier_document(active_document)?;
        }
        WorkPanelOperation::OpenMedia { path } => {
            if path.trim().is_empty()
                || path.len() > 4096
                || !std::path::Path::new(path).is_absolute()
            {
                return Err(
                    "path doit désigner un fichier par un chemin absolu de 1 à 4096 caractères."
                        .into(),
                );
            }
        }
        WorkPanelOperation::OpenArtifactPreview { artifact_id } => {
            validate_id(artifact_id, "artifact_id")?;
        }
        WorkPanelOperation::CloseMedia {} => {}
    }
    Ok(())
}

fn validate_timeline_live_action(action: &TimelineLiveAction) -> Result<(), String> {
    match action {
        TimelineLiveAction::StepFrames { frames } => {
            if *frames == 0 || !(-10_000..=10_000).contains(frames) {
                return Err("step_frames exige un nombre de frames non nul compris entre -10000 et 10000.".into());
            }
        }
        TimelineLiveAction::StepSeconds { seconds } => {
            if !seconds.is_finite() || *seconds == 0.0 || !(-3600.0..=3600.0).contains(seconds) {
                return Err("step_seconds exige une durée finie et non nulle comprise entre -3600 et 3600 secondes.".into());
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_studio_chronology_operation(
    operation: &StudioChronologyOperation,
) -> Result<(), String> {
    match operation {
        StudioChronologyOperation::Select { composition_id }
        | StudioChronologyOperation::Duplicate { composition_id }
        | StudioChronologyOperation::SetPrimary { composition_id } => {
            validate_id(composition_id, "composition_id")?;
        }
        StudioChronologyOperation::Reorder { composition_ids } => {
            if composition_ids.is_empty() {
                return Err("composition_ids doit contenir au moins une chronologie.".into());
            }
            let mut seen = std::collections::HashSet::with_capacity(composition_ids.len());
            for composition_id in composition_ids {
                validate_id(composition_id, "composition_id")?;
                if !seen.insert(composition_id.as_str()) {
                    return Err("composition_ids contient un identifiant en double.".into());
                }
            }
        }
        StudioChronologyOperation::Delete { composition_id, .. } => {
            validate_id(composition_id, "composition_id")?;
        }
        StudioChronologyOperation::Rename { composition_id, name } => {
            validate_id(composition_id, "composition_id")?;
            let trimmed = name.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 80 {
                return Err(
                    "Le nom de la chronologie doit contenir de 1 à 80 caractères.".into(),
                );
            }
        }
        StudioChronologyOperation::Create {} => {}
    }
    Ok(())
}

impl Request {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("Version de commande Desktop inconnue.".into());
        }
        validate_id(&self.request_id, "request_id")?;
        validate_id(&self.session_id, "session_id")?;
        validate_id(&self.agent_id, "agent_id")?;
        let max_timeout_ms = if matches!(
            &self.command,
            Command::StudioPreview { .. }
                | Command::StudioProposalPreview { .. }
                | Command::StudioAssembleBroll { .. }
        ) {
            180_000
        } else {
            60_000
        };
        if !(1_000..=max_timeout_ms).contains(&self.timeout_ms) {
            return Err(format!(
                "timeout_ms doit être compris entre 1000 et {max_timeout_ms}."
            ));
        }
        if let Some(project) = &self.expected_project_id
            && !project.is_empty() {
                validate_id(project, "expected_project_id")?;
            }
        match &self.command {
            Command::Navigate { destination } => validate_id(destination, "destination")?,
            Command::SelectProject { project_id } => validate_id(project_id, "project_id")?,
            Command::StudioReveal { project_id, view } => {
                validate_id(project_id, "project_id")?;
                if !matches!(
                    view.as_str(),
                    "design"
                        | "frame"
                        | "video"
                        | "montage_video"
                        | "comparison"
                        | "comparaison"
                        | "references"
                        | "timeline"
                        | "text"
                        | "text_audio"
                        | "text_audio_workbench"
                        | "audio"
                        | "audio_workbench"
                        | "audio_workshop"
                        | "script_visuals"
                        | "rhythm"
                        | "code_artefacts"
                ) {
                    return Err("Vue Studio inconnue : design, frame, video, montage_video, comparison, timeline, text_audio_workbench, audio_workbench, script_visuals, rhythm ou code_artefacts.".into());
                }
            }
            Command::StudioAudioTts { project_id, operation } => {
                validate_id(project_id, "project_id")?;
                validate_audio_tts_operation(operation)?;
                validate_audio_tts_extended_operation(operation)?;
            }
            Command::StudioReviewControl { project_id, review } => {
                validate_id(project_id, "project_id")?;
                validate_review_operation(review)?;
            }
            Command::StudioRenderControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                validate_render_operation(operation)?;
            }
            Command::StudioSilenceControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                validate_silence_operation(operation)?;
            }
            Command::StudioSpeechControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                validate_speech_operation(operation)?;
            }
            Command::StudioVideoCaptureControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                validate_video_capture_operation(operation)?;
            }
            Command::StudioScriptVisualsControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                validate_script_visuals_operation(operation)?;
            }
            Command::StudioSkillsControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                validate_skills_operation(operation)?;
            }
            Command::StudioCapcutControl {
                project_id,
                operation,
            } => {
                validate_id(project_id, "project_id")?;
                let _ = operation;
            }
            Command::BrowserControl { operation } => {
                validate_browser_control_operation(operation)?;
            }
            Command::ShellPreferences { preferences } => {
                validate_shell_preferences(preferences)?;
            }
            Command::WorkPanelControl { operation } => {
                validate_work_panel_operation(operation)?;
            }
            Command::StudioPanels {
                project_id,
                composition_panel,
                rhythm_tool,
                workspace_panel_open,
                inspector_panel_open,
                view_visibility,
                design_board_columns,
            } => {
                validate_id(project_id, "project_id")?;
                if composition_panel.is_none()
                    && rhythm_tool.is_none()
                    && workspace_panel_open.is_none()
                    && inspector_panel_open.is_none()
                    && view_visibility.is_none()
                    && design_board_columns.is_none()
                {
                    return Err("studio_panels doit fournir au moins un réglage.".into());
                }
                if let Some(panel) = composition_panel
                    && !matches!(
                        panel.as_str(),
                        "sequences"
                            | "media"
                            | "audio"
                            | "text"
                            | "texte"
                            | "captions"
                            | "transitions"
                            | "effects"
                            | "filters"
                            | "adjustment"
                            | "template"
                            | "templates"
                            | "quiz"
                            | "skills"
                            | "library"
                    )
                {
                    return Err("composition_panel doit être sequences, media, audio, text/texte, captions, transitions, effects, filters, adjustment, template(s), quiz, skills ou library.".into());
                }
                if let Some(tool) = rhythm_tool
                    && !matches!(tool.as_str(), "broll" | "recap" | "sequencer")
                {
                    return Err("rhythm_tool doit être broll, recap ou sequencer.".into());
                }
                if let Some(columns) = design_board_columns
                    && !(1..=6).contains(columns)
                {
                    return Err("design_board_columns doit être compris entre 1 et 6.".into());
                }
                if let Some(overrides) = view_visibility {
                    if overrides.is_empty() || overrides.len() > 10 {
                        return Err("view_visibility doit contenir de 1 à 10 vues.".into());
                    }
                    let mut seen = std::collections::HashSet::with_capacity(overrides.len());
                    for item in overrides {
                        if !matches!(item.view.as_str(), "montage_video" | "comparison" | "design" | "frame" | "video" | "timeline" | "text_audio_workbench" | "audio_workbench" | "script_visuals" | "rhythm" | "code_artefacts") {
                            return Err(format!("Vue Studio inconnue dans view_visibility : {}.", item.view));
                        }
                        let canonical_view = if item.view == "design" {
                            "frame"
                        } else {
                            item.view.as_str()
                        };
                        if !seen.insert(canonical_view) {
                            return Err("view_visibility ne peut pas répéter une vue.".into());
                        }
                    }
                }
            }
            Command::StudioTimeline {
                project_id,
                composition_id,
                clip_id,
                playhead_us,
                zoom,
                start_seconds,
                selected_clip_ids,
                selected_track_id,
                snap_enabled,
                main_track_magnet_enabled,
                work_area,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                if let Some(id) = clip_id {
                    validate_id(id, "clip_id")?;
                }
                if let Some(track_id) = selected_track_id
                    && !track_id.is_empty() {
                        validate_id(track_id, "selected_track_id")?;
                    }
                if let Some(ids) = selected_clip_ids {
                    if ids.len() > 256 {
                        return Err("selected_clip_ids ne peut pas dépasser 256 éléments.".into());
                    }
                    for id in ids {
                        validate_id(id, "clip_id")?;
                    }
                    if let Some(primary_id) = clip_id
                        && !ids.iter().any(|id| id == primary_id)
                    {
                        return Err(
                            "clip_id doit figurer dans selected_clip_ids quand les deux sont fournis."
                                .into(),
                        );
                    }
                }
                if playhead_us.is_some_and(|v| !(0..=21_600_000_000).contains(&v))
                    || zoom.is_some_and(|v| !v.is_finite() || !(0.1..=1_000_000.0).contains(&v))
                    || start_seconds
                        .is_some_and(|v| !v.is_finite() || !(0.0..=21_600.0).contains(&v))
                {
                    return Err("Paramètres de vue timeline hors limites.".into());
                }
                if let Some(work_area) = work_area {
                    validate_work_area(work_area)?;
                }
                let _ = (snap_enabled, main_track_magnet_enabled);
            }
            Command::StudioTimelineAction {
                project_id,
                composition_id,
                live_action,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                validate_timeline_live_action(live_action)?;
            }
            Command::StudioChronology { project_id, operation } => {
                validate_id(project_id, "project_id")?;
                validate_studio_chronology_operation(operation)?;
            }
            Command::StudioPreview {
                project_id,
                composition_id,
                start_us,
                end_us,
                frame_times_us,
                ..
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                let range_unspecified = *start_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US
                    && *end_us == STUDIO_PREVIEW_RANGE_UNSPECIFIED_US;
                if (range_unspecified && !frame_times_us.is_empty())
                    || (!range_unspecified
                        && (*start_us < 0
                            || *end_us <= *start_us
                            || end_us.saturating_sub(*start_us) > STUDIO_PREVIEW_MAX_RANGE_US
                            || frame_times_us
                                .iter()
                                .any(|time| *time < *start_us || *time >= *end_us)))
                    || frame_times_us.len() > 120
                {
                    return Err("Plage du preview ou images ciblées hors limites.".into());
                }
            }
            Command::StudioProposalPreview {
                project_id,
                composition_id,
                set_id,
                proposal_id,
                start_us,
                end_us,
                frame_times_us,
                ..
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                validate_id(set_id, "set_id")?;
                validate_id(proposal_id, "proposal_id")?;
                if *start_us < 0
                    || *end_us <= *start_us
                    || end_us.saturating_sub(*start_us) > 8_000_000
                    || frame_times_us.len() > 120
                    || frame_times_us
                        .iter()
                        .any(|time| *time < *start_us || *time >= *end_us)
                {
                    return Err(
                        "Plage du preview de proposition ou images ciblées hors limites (8 secondes maximum)."
                            .into(),
                    );
                }
            }
            Command::StudioAssembleBroll {
                project_id,
                composition_id,
                target_track_id,
                source_media_paths,
                start_us,
                duration_us,
                strategy,
                ..
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(composition_id, "composition_id")?;
                validate_id(target_track_id, "target_track_id")?;
                if source_media_paths.len() > 200
                    || source_media_paths.iter().any(|path| {
                        path.trim().is_empty()
                            || path.len() > 4096
                            || !std::path::Path::new(path).is_absolute()
                    })
                {
                    return Err("Les chemins source doivent être absolus, non vides et limités à 200 fichiers.".into());
                }
                if (*start_us < -1 || *start_us > 21_600_000_000)
                    || !((100_000..=21_600_000_000).contains(duration_us))
                {
                    return Err("La plage B-roll doit commencer au curseur (-1) ou après zéro, et durer de 0,1 s à 6 h.".into());
                }
                if let BrollPacingStrategy::CadenceUs { cadence_us } = strategy
                    && !(600_000..=5_000_000).contains(cadence_us)
                {
                    return Err("La cadence B-roll doit être comprise entre 0,6 et 5 secondes.".into());
                }
            }
            Command::CanvasRendererAcquire {
                project_id,
                lease_id,
                owner_run_id,
            }
            | Command::CanvasRendererRelease {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(lease_id, "lease_id")?;
                validate_id(owner_run_id, "owner_run_id")?;
            }
            Command::CanvasRendererAuthorize {
                project_id,
                lease_id,
                owner_run_id,
                url,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(lease_id, "lease_id")?;
                validate_id(owner_run_id, "owner_run_id")?;
                validate_url(url)?;
            }
            Command::CanvasRendererQuarantine {
                project_id,
                lease_id,
                owner_run_id,
            } => {
                validate_id(project_id, "project_id")?;
                validate_id(lease_id, "lease_id")?;
                validate_id(owner_run_id, "owner_run_id")?;
            }
            Command::Panel { tab } => {
                validate_id(tab, "tab")?;
                if tab == "output" {
                    return Err(
                        "La vue Output a été retirée; ouvre la destination agent-scripts.".into(),
                    );
                }
                if !matches!(
                    tab.as_str(),
                    "home"
                        | "agents"
                        | "terminal"
                        | "journal"
                        | "ports"
                        | "browser"
                        | "artifact-preview"
                        | "media-viewer"
                        | "dossier"
                ) {
                    return Err("Vue du panneau inconnue.".into());
                }
            }
            Command::Input {
                expected_destination,
                event,
            } => {
                validate_id(expected_destination, "expected_destination")?;
                event.validate()?;
            }
            Command::BrowserNavigate { url } => {
                validate_url(url)?;
            }
            Command::BrowserNavigateInSession {
                url,
                browser_session_id,
                ..
            } => {
                validate_url(url)?;
                validate_id(browser_session_id, "browser_session_id")?;
            }
            Command::Message {
                text,
                project_id,
                links,
                ..
            } => {
                validate_text(text)?;
                if let Some(project) = project_id {
                    validate_id(project, "project_id")?;
                }
                if links.len() > 20 {
                    return Err("Au plus 20 liens par message.".into());
                }
                for link in links {
                    if link.label.trim().is_empty() || link.label.len() > 200 {
                        return Err("Libellé de lien vide ou trop long.".into());
                    }
                    validate_url(&link.url)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn validate_url(value: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(value).map_err(|error| format!("Adresse invalide : {error}"))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Une adresse HTTP/HTTPS sans identifiants intégrés est requise.".into());
    }
    Ok(url)
}

pub fn capabilities() -> Value {
    json!({
        "schema_version":1,"protocol":PROTOCOL,"transport":"shared_desktop_sqlite",
        "commands":["desktop status","desktop inspect","desktop capabilities","desktop command <request.json>","desktop result <request_id>","desktop cancel <request_id>","desktop events <session_id> <after_event_id> [wait_ms]"],
        "actions":["navigate","select_project","studio_reveal","studio_audio_tts","studio_review_control","studio_render_control","studio_silence_control","studio_speech_control","studio_video_capture_control","studio_script_visuals_control","studio_skills_control","studio_capcut_control","browser_control","shell_preferences","work_panel_control","studio_panels","studio_timeline","studio_timeline_action","studio_chronology","studio_preview","studio_proposal_preview","studio_assemble_broll","canvas_renderer_acquire","canvas_renderer_release","canvas_renderer_authorize","canvas_renderer_quarantine","panel","browser_navigate","browser_navigate_in_session","browser_mode","refresh","message","input","snapshot"],
        "studio":{"reveal":"project_id canonique; view design|frame|video|montage_video|comparison|timeline|text_audio_workbench|audio_workbench|script_visuals|rhythm|code_artefacts","chronology":"studio_chronology(project_id, operation{action:select|create|rename|duplicate|set_primary|reorder|delete}); les opérations nommées exigent composition_id, sauf reorder qui exige composition_ids (ordre complet), rename exige un nom de 1 à 80 caractères et delete exige expected_revision; le projet exact doit être révélé et le chargement terminé","audio_tts":"studio_audio_tts(project_id, operation{action:open|generate|approve|insert|close}); open/generate exigent text,purpose,voice,language,profile explicites; voice est une clé exacte du catalogue compatible avec language; audition <=1500 caractères, narration <=20000; voix interdites refusées; génération, écoute/validation et insertion restent séparées","review_control":"studio_review_control(project_id, review{review:comparison|video|design}); comparaison : transport, step_frames, slot 1-4, liens, visible_count 1-4, focused_slot (null = grille), refresh_catalog, source_id, clear_slot, solo_audio, mute_montage_on_example_audio, seek_us, loop_in_us, loop_out_us, loop_enabled; vidéo : render_id/version_id et transport; design : revision_id, anchor_mode, zoom, fit, compare, pan et sync_composition; aucun clip ni brouillon design modifié","render_control":"studio_render_control(project_id, operation{action:start_full_export|cancel_export|start_work_area_subrender|stop_subrender}); start_full_export exige composition_id et expected_revision exacts plus un montage enregistré, chargé et rendable, puis publie une version dans Bibliothèque → Rendus; start_work_area_subrender exige 1 à 30 s (work_area courant ou in_us/out_us fournis ensemble) et n’écrit rien; l’état live est publié dans studio.composition_render et studio.subrender_preview","silence_control":"studio_silence_control(project_id, operation{action:analyze|set_range_included|set_all_ranges_included|apply|cancel}); analyze sélectionne le clip audio/vidéo ciblé et accepte threshold_db -60..-6, minimum_silence_seconds 0,20..5, edge_padding_seconds 0..0,5; set_range_included/set_all_ranges_included cochent les plages du rapport; apply exige expected_revision et confirm_full_clip_removal quand toute la durée du clip serait retirée; les plages et l’état sont publiés dans studio.composition_silence","speech_control":"studio_speech_control(project_id, operation{action:analyze|set_category|apply|cancel|reset}); analyze cible une vidéo et accepte sensitivity prudent|normal|agressif; set_category range un segment publié dans studio.composition_speech.segments sous spoken_visible|spoken_hidden|non_spoken; apply exige expected_revision et crée les pistes de classement natives","video_capture_control":"studio_video_capture_control(project_id, operation{action:select_video|set_mode|extract|select_frame|step_frame|purge}); sélectionne une vidéo du projet, extrait les captures éphémères, navigue dans studio.video_capture et purge les captures non commentées avec confirm=true","script_visuals_control":"studio_script_visuals_control(project_id, operation{action:select|select_shot|select_scene|seek|refresh|reload_document|save_draft}); pilote la sélection du panneau Visuels du script, recharge avec confirm_discard_dirty ou enregistre le document ouvert avec contrôle de conflit","skills_control":"studio_skills_control(project_id, operation{action:open_guide|close_guide|set_soft_deleted|restore_all|create|update|hard_delete}); section text_motion|video_montage|audio; create/update exigent les six champs obligatoires non vides; hard_delete exige confirm=true et supprime définitivement du profil local","capcut_control":"studio_capcut_control(project_id, operation{action:run_preflight|import_captions|retry_conversion|set_transition_workspace}); exige un brouillon CapCut lié aux titres identiques; l’écriture réelle dans le brouillon CapCut (plan/apply et confirmation) reste une action humaine dans l’interface; l’état est publié dans studio.capcut_caption","audio_gemini":"studio_audio_tts avec open_gemini|generate_gemini|approve_gemini|insert_gemini|reset_gemini; generate_gemini exige authorization=demande-explicite, audition <=1500 et narration <=20000 caractères; max_chars_per_chunk 500..12000; l’état est publié dans studio.audio_gemini et les rendus du projet dans studio.project_audio_results","panels":"studio_panels(project_id, composition_panel, rhythm_tool, workspace_panel_open, inspector_panel_open, view_visibility[{view,visible}], design_board_columns); après studio_reveal sur le projet exact","preview":"composition_id et expected_revision; start_us/end_us facultatifs (plages explicites de 1 à 180 s); si omis, le runtime choisit les 180 premières secondes uniquement pour une composition de plus de 10 minutes; jusqu’à 120 frame_times_us via la page de scène partagée; motion_elements visibles dans l’aperçu comme dans l’export final","proposal_preview":"set_id/proposal_id du lot actif, fenêtre de 8 s maximum; variante appliquée en mémoire sans enregistrement","timeline":"projet et composition actifs; clip_id/playhead_us/zoom/start_seconds facultatifs; selected_clip_ids, selected_track_id, snap_enabled, main_track_magnet_enabled et work_area (clear|mark_selected_clip|set_in|set_out|set|set_tracks) pilotent l’état live sans écrire la composition","timeline_action":"studio_timeline_action(project_id, composition_id, live_action): undo|redo|play|pause|toggle_play|copy_selected|cut_selected|paste_at_playhead|duplicate_selected|copy_attributes|paste_attributes|group_selected|ungroup_selected|create_compound_sequence|validate_voiceover_candidate|delete_left_of_playhead|delete_right_of_playhead|delete_selected {ripple}|step_frames {frames}|step_seconds {seconds}|seek_start|seek_end; chaque action exige sa précondition et délègue à l’éditeur du Studio; le transport global de l’aperçu rendu image par image, par seconde et vers les bornes est exposé","shell_preferences":"shell_preferences(preferences{ui_appearance:light|dark|auto, ui_density:standard|compact, browser_restore_tabs, panel_visible, panel_dock:right|bottom, panel_expanded, editing_studio_compact_layout, reset_layout}); un seul réglage de profil (apparence, densité ou onglets du Navigateur) par commande; la disposition est enregistrée de façon différée et panel_expanded exige un panneau visible; editing_studio_compact_layout est un override persistant, sinon la largeur de fenêtre reste la règle automatique",        "work_panel_control":"work_panel_control(operation{action:close_tab|open_dossier|select_document|open_media|open_artifact_preview|close_media}); close_tab ferme une vue sans arrêter son travail; open_dossier charge le dossier canonique du projet actif et peut sélectionner Info.md, plan.md, Prompts.md, users.md ou prompt:<fichier>; open_media exige un chemin absolu sous medias/<folderId>/ ou project/<folderId>/ du projet actif, ou un fichier Desktop enregistré exactement pour son projectId; open_artifact_preview résout l’artifact_id d’un artefact du projet actif et réutilise les aperçus vidéo, image, audio ou texte sans écriture","broll_assemble":"projet et composition actifs; sources explicites optionnelles (sinon Médias du Studio + hub project/medias/<folderId>/01_sources/b-roll); stratégie voice_sync|cadence_us|fill_selection; durée 0,1 s à 6 h; copie des sources externes dans le hub puis une seule transaction Composition annulable","publish":"editing-studio design plan/present et editing-studio present; fenêtre ouverte autorisée","approval":"Décision humaine dans le Studio, après dépôt"},
        "canvas_renderer":{"acquire":"canvas_renderer_acquire(project_id, lease_id, owner_run_id) démarre/réutilise la surface OSR cachée; le rendu Studio est accepté seulement pour son run_id actif; répéter le même bail et owner_run_id le renouvelle","authorize":"canvas_renderer_authorize(project_id, lease_id, owner_run_id, url) autorise une URL loopback canonique unique pour le projet et le run exacts; Desktop attend l’accusé CEF avant de poursuivre","lease_ttl_ms":120000,"release":"canvas_renderer_release(project_id, lease_id, owner_run_id) efface l’autorisation après le retour au target vide caché; le worker CEF reste chaud","quarantine":"canvas_renderer_quarantine(project_id, lease_id, owner_run_id) ferme CEF si le slot ne peut pas être remis au repos"},
        "destinations":["home","history","sites","browser","scripts","agent-scripts","settings","editing-studio","hyperframes-studio","motion","module:motion","production","projects","import","dossier","project-media"],
        "panel_tabs":["home","agents","terminal","journal","ports","browser","artifact-preview","media-viewer","dossier"],
        "poll_interval_ms":250,"session_ttl_ms":SESSION_TTL_MS,
        "native_input":{"coordinates":"ui_v2_logical_points","events":["click","pointer","text","key","scroll"],"guard":"expected_destination","scope":"ui_v2_structured_commands; embedded pages use CDP"},
        "snapshot":{"scope":"ui_v2_structured_state","embedded_pages":"use CDP screenshot separately","output":"Desktop/agent-snapshots"},
        "browser":{"discovery":"browser cdp","domain_allowlist":false,"separate_approval":false,"control":"browser_control(operation{action:new_tab|activate_tab|close_tab|navigation|focus_address|create_session|rename_session|switch_session|ensure_bookmark_folder}); page_id et session_id proviennent de l’état live; les noms de session font 1 à 48 caractères; ensure_bookmark_folder exige chrome://bookmarks/ dans la session par défaut","helper":"node native/track-content-desktop/agent-control.mjs cdp <request.json>"},
        "execution":"GUI acknowledges actual handling; deferred navigation is reported separately. Business commands use the existing catalog and scheduler.",
        "clients":"Any local agent with access to this Windows profile; no model API or subscription required."
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Command, Request, StudioAudioTtsOperation, StudioTtsPurpose, capabilities,
    };
    use crate::editing_studio::{BrollPacingStrategy, BrollUnderSupply, VideoScalingMode};
    use serde_json::{Value, json};

    fn valid_broll_request() -> Request {
        Request {
            schema_version: 1,
            request_id: "broll-request-1".into(),
            session_id: "broll-session-1".into(),
            agent_id: "broll-test".into(),
            expected_project_id: Some("project-broll-test".into()),
            timeout_ms: 180_000,
            command: Command::StudioAssembleBroll {
                project_id: "project-broll-test".into(),
                composition_id: "composition-broll-test".into(),
                target_track_id: "track-v2".into(),
                source_media_paths: vec!["C:/media/forest.mp4".into()],
                start_us: -1,
                duration_us: 30_000_000,
                strategy: BrollPacingStrategy::VoiceSync,
                scaling_mode: VideoScalingMode::CenterCrop,
                under_supply: BrollUnderSupply::Loop,
            },
        }
    }

    fn command_request(command: Value) -> Request {
        serde_json::from_value(json!({
            "schema_version": 1,
            "request_id": "lot4-request",
            "session_id": "lot4-session",
            "agent_id": "lot4-test",
            "command": command,
        }))
        .unwrap()
    }

    fn tts_command(action: &str, voice: &str) -> Request {
        command_request(json!({
            "action": "studio_audio_tts",
            "project_id": "project-a",
            "operation": {
                "action": action,
                "text": "Bonjour",
                "purpose": "audition",
                "voice": voice,
                "language": "fr",
                "profile": "natural"
            }
        }))
    }

    #[test]
    fn studio_audio_tts_requires_explicit_fields_and_rejects_forbidden_voices() {
        for voice in [
            "02",
            "05",
            "07",
            "09",
            "henri",
            "fr-FR-HenriNeural",
            "fr-FR-EloiseNeural",
            "fr-CH-FabriceNeural",
            "fr-BE-GerardNeural",
        ] {
            assert!(tts_command("generate", voice).validate().is_err(), "{voice}");
        }
        tts_command("generate", "denise")
            .validate()
            .unwrap();
        assert!(tts_command("generate", "fr-FR-DeniseNeural")
            .validate()
            .is_err());
        assert!(tts_command("generate", "DENISE")
            .validate()
            .is_err());
        assert!(serde_json::from_value::<Request>(json!({
            "schema_version": 1,
            "request_id": "lot4-request",
            "session_id": "lot4-session",
            "agent_id": "lot4-test",
            "command": {
                "action": "studio_audio_tts",
                "project_id": "project-a",
                "operation": {"action": "generate"}
            }
        }))
        .is_err());
        assert!(serde_json::from_value::<Request>(json!({
            "schema_version": 1,
            "request_id": "lot4-request",
            "session_id": "lot4-session",
            "agent_id": "lot4-test",
            "command": {
                "action": "studio_audio_tts",
                "project_id": "project-a",
                "operation": {
                    "action": "close",
                    "text": "unexpected"
                }
            }
        }))
        .is_err());
        command_request(json!({
            "action": "studio_audio_tts",
            "project_id": "project-a",
            "operation": {"action": "approve"}
        }))
        .validate()
        .unwrap();
    }

    #[test]
    fn studio_audio_tts_enforces_purpose_text_limits_and_enum_values() {
        let mut request = tts_command("generate", "female");
        if let Command::StudioAudioTts {
            operation: StudioAudioTtsOperation::Generate { text, .. },
            ..
        } = &mut request.command
        {
            *text = "a".repeat(1_501);
        }
        assert!(request.validate().is_err());
        let mut request = tts_command("generate", "female");
        if let Command::StudioAudioTts {
            operation: StudioAudioTtsOperation::Generate { language, .. },
            ..
        } = &mut request.command
        {
            *language = "xx".into();
        }
        assert!(request.validate().is_err());
        let mut request = tts_command("generate", "denise");
        if let Command::StudioAudioTts {
            operation: StudioAudioTtsOperation::Generate { language, .. },
            ..
        } = &mut request.command
        {
            *language = "en".into();
        }
        assert!(request.validate().is_err());
        let mut request = tts_command("generate", "female");
        if let Command::StudioAudioTts {
            operation: StudioAudioTtsOperation::Generate { text, purpose, .. },
            ..
        } = &mut request.command
        {
            *purpose = StudioTtsPurpose::Narration;
            *text = "a".repeat(20_000);
        }
        request.validate().unwrap();
    }

    #[test]
    fn studio_review_control_is_strict_and_bounded() {
        for review in [
            json!({"review":"comparison","transport":"step","step_frames":0}),
            json!({"review":"comparison","slot":5,"linked":true}),
            json!({"review":"comparison","linked":true}),
            json!({"review":"video","render_id":"r1","version_id":"v1"}),
            json!({"review":"video","render_id":"r1","transport":"first"}),
            json!({"review":"video","transport":"step"}),
            json!({"review":"design","zoom":0.1}),
            json!({"review":"design","fit":true,"zoom":1.0}),
            json!({"review":"design"}),
        ] {
            let request = command_request(json!({
                "action": "studio_review_control",
                "project_id": "project-a",
                "review": review,
            }));
            assert!(request.validate().is_err(), "{request:?}");
        }
        for review in [
            json!({"review":"comparison","transport":"step","step_frames":-1}),
            json!({"review":"comparison","slot":1,"linked":true}),
            json!({"review":"comparison","montage_linked":false}),
            json!({"review":"video","render_id":"r1"}),
            json!({"review":"video","version_id":"v1"}),
            json!({"review":"video","version_id":"v1","transport":"first"}),
            json!({"review":"video","transport":"first"}),
            json!({"review":"design","revision_id":"rev-1","anchor_mode":"point","zoom":2.0}),
            json!({"review":"design","fit":true}),
        ] {
            command_request(json!({
                "action": "studio_review_control",
                "project_id": "project-a",
                "review": review,
            }))
            .validate()
            .unwrap();
        }
    }

    #[test]
    fn studio_broll_agent_command_roundtrips_and_accepts_long_timeout() {
        let request = valid_broll_request();
        request.validate().unwrap();
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value["command"]["action"], "studio_assemble_broll");
        assert_eq!(value["command"]["strategy"]["mode"], "voice_sync");
        let decoded: Request = serde_json::from_value(value).unwrap();
        decoded.validate().unwrap();
    }

    #[test]
    fn shell_preferences_accept_one_bounded_setting_at_a_time() {
        let shell = |preferences: Value| {
            command_request(json!({
                "action": "shell_preferences",
                "preferences": preferences,
            }))
        };
        for invalid in [
            json!({}),
            json!({"ui_appearance": "light", "ui_density": "compact"}),
            json!({"ui_appearance": "auto", "browser_restore_tabs": true}),
            json!({"ui_density": "compact", "browser_restore_tabs": false}),
            json!({"panel_visible": false, "panel_expanded": true}),
            json!({"reset_layout": true, "panel_visible": true}),
            json!({"reset_layout": true, "editing_studio_compact_layout": false}),
        ] {
            assert!(shell(invalid.clone()).validate().is_err(), "{invalid}");
        }
        for valid in [
            json!({"ui_appearance": "auto"}),
            json!({"ui_density": "compact"}),
            json!({"browser_restore_tabs": false}),
            json!({"panel_visible": true, "panel_dock": "right"}),
            json!({"panel_expanded": true}),
            json!({"editing_studio_compact_layout": true}),
            json!({"editing_studio_compact_layout": false}),
            json!({"reset_layout": true}),
        ] {
            shell(valid.clone())
                .validate()
                .unwrap_or_else(|error| panic!("{valid}: {error}"));
        }
        // An unknown enum value is refused when decoding, before any validation.
        for invalid in [
            json!({"panel_dock": "left"}),
            json!({"ui_appearance": "sepia"}),
            json!({"unknown_setting": true}),
        ] {
            let raw = json!({
                "schema_version": 1,
                "request_id": "lot5-request",
                "session_id": "lot5-session",
                "agent_id": "lot5-test",
                "command": {"action": "shell_preferences", "preferences": invalid},
            });
            assert!(serde_json::from_value::<Request>(raw).is_err(), "{invalid}");
        }
    }

    #[test]
    fn work_panel_control_is_strict_and_bounded() {
        let panel = |operation: Value| {
            command_request(json!({
                "action": "work_panel_control",
                "operation": operation,
            }))
        };
        for invalid in [
            json!({"action": "close_tab", "tab": "home"}),
            json!({"action": "close_tab", "tab": "agents"}),
            json!({"action": "close_tab", "tab": "output"}),
            json!({"action": "close_tab", "tab": "unknown"}),
            json!({"action": "open_dossier", "folder_id": ""}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "secret.txt"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:../outside.md"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:."}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:.."}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:Scenes/."}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:Scenes/.."}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:Scenes/../outside.md"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:Other/scene.md"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:"}),
            json!({"action": "select_document", "active_document": "Info"}),
            json!({"action": "open_media", "path": "medias/00000016/source.png"}),
            json!({"action": "open_media", "path": ""}),
            json!({"action": "open_artifact_preview", "artifact_id": ""}),
            json!({"action": "open_artifact_preview", "artifact_id": "../artifact"}),
        ] {
            assert!(panel(invalid.clone()).validate().is_err(), "{invalid}");
        }
        for valid in [
            json!({"action": "close_tab", "tab": "dossier"}),
            json!({"action": "open_dossier", "folder_id": "00000016"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "users.md"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:scene-01.md"}),
            json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:Scenes/scene-01.md"}),
            json!({"action": "select_document", "active_document": "plan.md"}),
            json!({"action": "open_media", "path": "C:/medias/00000016/01_sources/images/a.png"}),
            json!({"action": "open_artifact_preview", "artifact_id": "artifact-0f3b7c21"}),
            json!({"action": "close_media"}),
        ] {
            panel(valid.clone())
                .validate()
                .unwrap_or_else(|error| panic!("{valid}: {error}"));
        }
    }

    #[test]
    fn panel_navigation_accepts_dossier_and_rejects_removed_or_unknown_views() {
        for tab in ["home", "agents", "dossier", "media-viewer"] {
            command_request(json!({"action": "panel", "tab": tab}))
                .validate()
                .unwrap();
        }
        for tab in ["output", "unknown"] {
            assert!(
                command_request(json!({"action": "panel", "tab": tab}))
                    .validate()
                    .is_err()
            );
        }
        assert!(capabilities()["panel_tabs"]
            .as_array()
            .unwrap()
            .contains(&json!("dossier")));
        assert!(capabilities()["destinations"]
            .as_array()
            .unwrap()
            .contains(&json!("dossier")));
    }

    #[test]
    fn studio_broll_agent_command_rejects_invalid_source_and_range() {
        let mut request = valid_broll_request();
        if let Command::StudioAssembleBroll {
            source_media_paths,
            ..
        } = &mut request.command
        {
            *source_media_paths = vec!["../outside.mp4".into()];
        }
        assert!(request.validate().is_err());

        let mut request = valid_broll_request();
        if let Command::StudioAssembleBroll { duration_us, .. } = &mut request.command {
            *duration_us = 99_999;
        }
        assert!(request.validate().is_err());
    }

    #[test]
    fn lot4_gemini_requires_explicit_authorization_and_bounded_text() {
        let gemini = |operation: Value| {
            command_request(json!({
                "action": "studio_audio_tts",
                "project_id": "project-a",
                "operation": operation,
            }))
        };
        let generate = |text: &str, purpose: &str, authorization: &str| {
            gemini(json!({
                "action": "generate_gemini",
                "text": text,
                "purpose": purpose,
                "voice": "Kore",
                "authorization": authorization,
            }))
        };

        for authorization in ["", "explicite", "DEMANDE-EXPLICITE"] {
            assert!(
                generate("Bonjour", "audition", authorization)
                    .validate()
                    .is_err(),
                "{authorization}"
            );
        }
        assert!(generate("   ", "audition", "demande-explicite").validate().is_err());
        assert!(
            generate(&"a".repeat(1_501), "audition", "demande-explicite")
                .validate()
                .is_err()
        );
        assert!(
            generate(&"a".repeat(20_001), "narration", "demande-explicite")
                .validate()
                .is_err()
        );
        generate(&"a".repeat(1_500), "audition", "demande-explicite")
            .validate()
            .unwrap();
        generate(&"a".repeat(20_000), "narration", "demande-explicite")
            .validate()
            .unwrap();

        for max_chars in [499_usize, 12_001] {
            assert!(
                gemini(json!({
                    "action": "open_gemini",
                    "text": "Bonjour",
                    "voice": "Kore",
                    "max_chars_per_chunk": max_chars,
                }))
                .validate()
                .is_err(),
                "{max_chars}"
            );
        }
        for max_chars in [500_usize, 6_000, 12_000] {
            gemini(json!({
                "action": "open_gemini",
                "text": "Bonjour",
                "voice": "Kore",
                "max_chars_per_chunk": max_chars,
            }))
            .validate()
            .unwrap();
        }
        for operation in [
            json!({"action": "approve_gemini", "purpose": "audition"}),
            json!({"action": "approve_gemini", "purpose": "narration"}),
            json!({"action": "insert_gemini"}),
            json!({"action": "reset_gemini"}),
        ] {
            gemini(operation)
                .validate()
                .unwrap_or_else(|error| panic!("{error}"));
        }
    }

    #[test]
    fn lot4_regenerate_candidate_and_project_review_are_strict() {
        let audio = |operation: Value| {
            command_request(json!({
                "action": "studio_audio_tts",
                "project_id": "project-a",
                "operation": operation,
            }))
        };

        for invalid in [
            json!({"action": "regenerate_candidate", "clip_id": ""}),
            json!({"action": "regenerate_candidate", "clip_id": "../clip"}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "edge_rate": -51}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "edge_rate": 101}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "text": "   "}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "text": "a".repeat(20_001)}),
        ] {
            assert!(audio(invalid.clone()).validate().is_err(), "{invalid}");
        }
        for valid in [
            json!({"action": "regenerate_candidate", "clip_id": "clip-1"}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "edge_rate": -50}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "edge_rate": 100}),
            json!({"action": "regenerate_candidate", "clip_id": "clip-1", "text": "Nouveau texte"}),
        ] {
            audio(valid.clone())
                .validate()
                .unwrap_or_else(|error| panic!("{valid}: {error}"));
        }
        assert!(audio(json!({"action": "refresh_project_results"})).validate().is_ok());

        for status in ["pending", "approved", "rejected"] {
            audio(json!({
                "action": "review_project_result",
                "request_id": "request-1",
                "composition_id": "composition-1",
                "review_status": status,
            }))
            .validate()
            .unwrap_or_else(|error| panic!("{status}: {error}"));
        }
        for invalid in [
            json!({"action": "review_project_result", "request_id": "request-1", "composition_id": "composition-1", "review_status": "done"}),
            json!({"action": "review_project_result", "request_id": "", "composition_id": "composition-1", "review_status": "approved"}),
            json!({"action": "review_project_result", "request_id": "request-1", "composition_id": "../c", "review_status": "approved"}),
        ] {
            assert!(audio(invalid.clone()).validate().is_err(), "{invalid}");
        }
    }

    #[test]
    fn lot4_skills_capcut_and_browser_operations_are_strict() {
        let skill = json!({
            "name_fr": "Nom",
            "category_fr": "Catégorie",
            "summary_fr": "Résumé",
            "intent_fr": "Intention",
            "use_when_fr": "Quand",
            "prompt_template_fr": "Consigne",
        });
        let skills = |operation: Value| {
            command_request(json!({
                "action": "studio_skills_control",
                "project_id": "project-a",
                "operation": operation,
            }))
        };

        for section in ["text_motion", "video_montage", "audio", "visual_research"] {
            skills(json!({"action": "create", "section": section, "skill": skill}))
                .validate()
                .unwrap_or_else(|error| panic!("{section}: {error}"));
            skills(json!({"action": "restore_all", "section": section}))
                .validate()
                .unwrap();
            skills(json!({"action": "open_guide", "section": section, "skill_id": "skill-1"}))
                .validate()
                .unwrap();
        }
        let mut empty = skill.clone();
        empty["name_fr"] = json!("   ");
        assert!(
            skills(json!({"action": "create", "section": "audio", "skill": empty}))
                .validate()
                .is_err()
        );
        assert!(
            skills(json!({"action": "update", "section": "audio", "id": "", "skill": skill}))
                .validate()
                .is_err()
        );
        assert!(
            skills(json!({
                "action": "set_soft_deleted",
                "section": "audio",
                "skill_id": "../x",
                "deleted": true,
            }))
            .validate()
            .is_err()
        );
        skills(json!({
            "action": "set_soft_deleted",
            "section": "audio",
            "skill_id": "skill-1",
            "deleted": true,
        }))
        .validate()
        .unwrap();
        assert!(
            skills(json!({"action": "hard_delete", "section": "audio", "id": "../x", "confirm": true}))
                .validate()
                .is_err()
        );
        skills(json!({"action": "hard_delete", "section": "audio", "id": "skill-1", "confirm": true}))
            .validate()
            .unwrap();

        let capcut = |operation: Value| {
            command_request(json!({
                "action": "studio_capcut_control",
                "project_id": "project-a",
                "operation": operation,
            }))
        };
        for operation in [
            json!({"action": "run_preflight"}),
            json!({"action": "import_captions"}),
            json!({"action": "retry_conversion"}),
            json!({"action": "set_transition_workspace", "open": true}),
        ] {
            capcut(operation).validate().unwrap();
        }

        let browser = |operation: Value| {
            command_request(json!({"action": "browser_control", "operation": operation}))
        };
        for operation in [
            json!({"action": "new_tab"}),
            json!({"action": "focus_address"}),
            json!({"action": "navigation", "direction": "back"}),
            json!({"action": "activate_tab", "page_id": "page-1"}),
            json!({"action": "close_tab", "page_id": "page-1"}),
            json!({"action": "create_session", "name": "Recherche"}),
            json!({"action": "rename_session", "session_id": "session-1", "name": "Recherche"}),
            json!({"action": "switch_session", "session_id": "session-1"}),
            json!({"action": "ensure_bookmark_folder", "request_id": "request-1"}),
        ] {
            browser(operation.clone())
                .validate()
                .unwrap_or_else(|error| panic!("{operation}: {error}"));
        }
        for invalid in [
            json!({"action": "activate_tab", "page_id": ""}),
            json!({"action": "close_tab", "page_id": "../page"}),
            json!({"action": "create_session", "name": "   "}),
            json!({"action": "create_session", "name": "a".repeat(49)}),
            json!({"action": "rename_session", "session_id": "", "name": "Recherche"}),
            json!({"action": "switch_session", "session_id": "../session"}),
            json!({"action": "ensure_bookmark_folder", "request_id": ""}),
        ] {
            assert!(browser(invalid.clone()).validate().is_err(), "{invalid}");
        }
        browser(json!({"action": "create_session", "name": "a".repeat(48)}))
            .validate()
            .unwrap();

        let capabilities = capabilities();
        for action in [
            "studio_skills_control",
            "studio_capcut_control",
            "browser_control",
        ] {
            assert!(
                capabilities["actions"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(action)),
                "{action}"
            );
        }
    }
}
