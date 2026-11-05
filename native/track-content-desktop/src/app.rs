#[path = "app/agent_context_share.rs"]
mod agent_context_share;
#[path = "app/agent_runtime_input.rs"]
mod agent_runtime_input;
#[path = "app/agent_runtime_state.rs"]
mod agent_runtime_state;
#[path = "app/app_state.rs"]
mod app_state;
#[path = "app/artifact_preview_ui.rs"]
mod artifact_preview_ui;
#[path = "app/audacity_comparison_ui.rs"]
mod audacity_comparison_ui;
#[path = "app/audacity_ui.rs"]
mod audacity_ui;
#[path = "app/capcut_motion_templates_ui.rs"]
mod capcut_motion_templates_ui;
#[path = "app/capcut_ui.rs"]
mod capcut_ui;
#[path = "app/capture_ui.rs"]
mod capture_ui;
#[path = "app/comparison_ui.rs"]
mod comparison_ui;
#[path = "app/compilation_ui.rs"]
mod compilation_ui;
#[path = "app/dossier_ui.rs"]
mod dossier_ui;
#[path = "app/dynamic_text_ui.rs"]
mod dynamic_text_ui;
#[path = "app/editing_studio_ab_ui.rs"]
mod editing_studio_ab_ui;
#[path = "app/editing_studio_composition_ui.rs"]
mod editing_studio_composition_ui;
#[path = "app/editing_studio_creative_system_ui.rs"]
mod editing_studio_creative_system_ui;
#[path = "app/editing_studio_design_ui.rs"]
mod editing_studio_design_ui;
#[path = "app/editing_studio_editor_ui.rs"]
mod editing_studio_editor_ui;
#[path = "app/editing_studio_render_ui.rs"]
mod editing_studio_render_ui;
#[path = "app/editing_studio_speech_ui.rs"]
mod editing_studio_speech_ui;
#[path = "app/editing_studio_pause_ui.rs"]
mod editing_studio_pause_ui;
#[path = "app/editing_studio_rush_ui.rs"]
mod editing_studio_rush_ui;
#[path = "app/editing_studio_script_visuals_ui.rs"]
mod editing_studio_script_visuals_ui;
#[path = "app/editing_studio_text_audio_ui.rs"]
mod editing_studio_text_audio_ui;
#[path = "app/editing_studio_theme.rs"]
mod editing_studio_theme;
#[path = "app/panel_resize.rs"]
mod panel_resize;
#[path = "app/editing_studio_ui.rs"]
mod editing_studio_ui;
#[path = "app/frame_animation_ui.rs"]
mod frame_animation_ui;
#[path = "app/history_screen_ui.rs"]
mod history_screen_ui;
#[path = "app/home_dashboard_ui.rs"]
mod home_dashboard_ui;
#[path = "app/hyperframes_ui.rs"]
mod hyperframes_ui;
#[path = "app/media_ui.rs"]
mod media_ui;
#[path = "app/media_viewer_ui.rs"]
mod media_viewer_ui;
#[path = "app/module_router.rs"]
mod module_router;
#[path = "app/motion_ui.rs"]
mod motion_ui;
#[path = "app/native_titlebar.rs"]
mod native_titlebar;
#[path = "app/production_ui.rs"]
mod production_ui;
#[path = "app/project_media_ui.rs"]
mod project_media_ui;
#[path = "app/project_selector_ui.rs"]
mod project_selector_ui;
#[path = "app/project_state.rs"]
mod project_state;
#[path = "app/quiz_video_ui.rs"]
mod quiz_video_ui;
#[path = "app/run_state.rs"]
mod run_state;
#[path = "app/script_ui.rs"]
mod script_ui;
#[path = "app/shell_ui.rs"]
mod shell_ui;
#[path = "app/speech_ui.rs"]
mod speech_ui;
#[path = "app/studio_message_center.rs"]
mod studio_message_center;
#[path = "app/vectorize_ui.rs"]
mod vectorize_ui;
#[path = "app/visual_variation_ui.rs"]
mod visual_variation_ui;
#[path = "app/voice_tts_editor_ui.rs"]
mod voice_tts_editor_ui;
#[path = "app/voice_ui.rs"]
mod voice_ui;
#[path = "app/work_panel_ui.rs"]
mod work_panel_ui;
#[path = "app/workspace_screens_ui.rs"]
mod workspace_screens_ui;

#[cfg(test)]
use crate::artifact_access::decode_image_bytes as decode_desktop_image_bytes;
use crate::artifact_jobs::{
    Action as ArtifactAction, Jobs as ArtifactJobs, Output as ArtifactOutput,
};
use crate::catalog;
use crate::domain::{RecipeManifest, RunPlan, RunSummary};
use crate::work_panel::Tab as RightPanelTab;
use crate::{
    planner,
    storage::{ArtifactRecord, Database, NativeProjectSummary, OperationRecord},
    worker,
};
use eframe::egui;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComparisonProbeTarget {
    SourceA,
    SourceB,
    Audio,
    Intro,
}

impl ComparisonProbeTarget {
    fn key(self) -> &'static str {
        match self {
            Self::SourceA => "source-a",
            Self::SourceB => "source-b",
            Self::Audio => "audio",
            Self::Intro => "intro",
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::SourceA => "source A",
            Self::SourceB => "source B",
            Self::Audio => "audio",
            Self::Intro => "intro motion",
        }
    }
    fn media_kind(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::SourceA | Self::SourceB | Self::Intro => "video",
        }
    }
}

enum ComparisonProbeMessage {
    Progress {
        read_bytes: u64,
        total_bytes: u64,
    },
    Finished(
        (
            String,
            ComparisonProbeTarget,
            String,
            PathBuf,
            i64,
            comparison_ui::ComparisonProbeResult,
            Result<(), String>,
        ),
    ),
}

enum ComparisonLoadMessage {
    Finished {
        project_id: String,
        result: Result<(i64, Value, Vec<ArtifactRecord>), String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComparisonFileDialogAction {
    Select,
    Import,
}

enum ComparisonFileDialogMessage {
    Finished {
        generation: u64,
        project_id: String,
        target: ComparisonProbeTarget,
        action: ComparisonFileDialogAction,
        path: Option<PathBuf>,
    },
}

enum ComparisonImportMessage {
    Progress {
        copied_bytes: u64,
        total_bytes: u64,
    },
    Finished(
        (
            String,
            ComparisonProbeTarget,
            PathBuf,
            String,
            i64,
            i64,
            comparison_ui::ComparisonImportResult,
            Result<i64, String>,
            Result<(), String>,
        ),
    ),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComparisonIoKind {
    SaveDraft,
    ExportPlan,
}

enum ComparisonIoMessage {
    DraftSaved {
        project_id: String,
        draft_snapshot: Value,
        result: Result<i64, String>,
    },
    PlanExported {
        project_id: String,
        expected_revision: i64,
        draft_snapshot: Value,
        result: Result<crate::comparison::SavedOutputs, String>,
    },
}

#[derive(Default)]
struct ComparisonTaskState {
    active_step: comparison_ui::ComparisonStep,
    load_rx: Option<Receiver<ComparisonLoadMessage>>,
    loading_project_id: Option<String>,
    load_failed_project_id: Option<String>,
    file_dialog_rx: Option<Receiver<ComparisonFileDialogMessage>>,
    file_dialog_running: Option<(
        u64,
        String,
        ComparisonProbeTarget,
        ComparisonFileDialogAction,
    )>,
    file_dialog_generation: u64,
    audio_preview_project_id: String,
    audio_preview_ref: Option<String>,
    audio_preview_sha256: Option<String>,
    media_search: String,
    preview_pending: Option<(String, ComparisonProbeTarget, String)>,
    preview_ref: Option<String>,
    probe_rx: Option<Receiver<ComparisonProbeMessage>>,
    probe_running: Option<(String, ComparisonProbeTarget, String, PathBuf, i64)>,
    probe_cancel: Option<Arc<AtomicBool>>,
    probe_progress: Option<(u64, u64)>,
    import_rx: Option<Receiver<ComparisonImportMessage>>,
    import_running: Option<(String, ComparisonProbeTarget, PathBuf, String, i64, i64)>,
    import_cancel: Option<Arc<AtomicBool>>,
    import_progress: Option<(u64, u64)>,
    io_rx: Option<Receiver<ComparisonIoMessage>>,
    io_running: Option<ComparisonIoKind>,
}

enum DossierImportMessage {
    Preview(Result<crate::dossiers::DossierImportPreview, String>),
    Applied(Result<crate::dossiers::DossierImportReport, String>),
}

const STICKMAN_PREVIEW_WIDTH: u32 = 270;
const STICKMAN_PREVIEW_HEIGHT: u32 = 480;
const STICKMAN_PREVIEW_FPS: u64 = 15;
const STICKMAN_PREVIEW_DURATION_MS: u64 = 5_000;
#[cfg(test)]
const STICKMAN_PREVIEW_LAST_FRAME_MS: u64 =
    STICKMAN_PREVIEW_DURATION_MS - (1_000 + STICKMAN_PREVIEW_FPS - 1) / STICKMAN_PREVIEW_FPS;

fn read_stickman_rgba_frame(reader: &mut impl Read, frame: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0;
    while filled < frame.len() {
        match reader.read(&mut frame[filled..]) {
            Ok(0) if filled == 0 => return Ok(false),
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "incomplete RGBA frame",
                ));
            }
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

enum StickmanFrameMessage {
    Frame { index: usize, rgba: Vec<u8> },
    Finished(Result<(), String>),
}

#[derive(Default)]
struct StickmanPlayer {
    source_path: Option<PathBuf>,
    external_video_path: Option<PathBuf>,
    external_duration_ms: Option<u64>,
    duration_limit_ms: Option<u64>,
    child: Option<Child>,
    frame_rx: Option<Receiver<StickmanFrameMessage>>,
    texture: Option<(usize, egui::TextureHandle)>,
    frame_index: usize,
    playhead_ms: u64,
    playing: bool,
    error: Option<String>,
}

struct VoiceComparisonPlayer {
    request_id: String,
    label: String,
    wav_path: PathBuf,
    player: crate::audio_preview::AudioPlayer,
}

impl StickmanPlayer {
    fn active_duration_ms(&self) -> u64 {
        let maximum = self.duration_limit_ms.unwrap_or(300_000);
        self.external_duration_ms
            .unwrap_or(STICKMAN_PREVIEW_DURATION_MS)
            .clamp(1_000, maximum)
    }

    fn last_seek_ms(&self) -> u64 {
        self.active_duration_ms()
            .saturating_sub((1_000 + STICKMAN_PREVIEW_FPS - 1) / STICKMAN_PREVIEW_FPS)
    }
}

impl Drop for StickmanPlayer {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(path) = self.source_path.as_ref() {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod stickman_frame_reader_tests {
    use super::comparison_ui::{
        comparison_audio_preview_artifact_record, comparison_audio_preview_matches,
        comparison_preview_artifact_record,
    };
    use super::{
        ComparisonProbeTarget, STICKMAN_PREVIEW_DURATION_MS, STICKMAN_PREVIEW_LAST_FRAME_MS,
        StickmanPlayer, read_stickman_rgba_frame,
    };
    use crate::comparison::Source;
    use std::io::{Cursor, ErrorKind};

    #[test]
    fn raw_frame_reader_accepts_complete_frames_and_clean_eof() {
        let mut reader = Cursor::new(b"abcdefgh");
        let mut frame = [0u8; 4];
        assert!(read_stickman_rgba_frame(&mut reader, &mut frame).unwrap());
        assert_eq!(&frame, b"abcd");
        assert!(read_stickman_rgba_frame(&mut reader, &mut frame).unwrap());
        assert_eq!(&frame, b"efgh");
        assert!(!read_stickman_rgba_frame(&mut reader, &mut frame).unwrap());
    }

    #[test]
    fn raw_frame_reader_rejects_a_truncated_frame() {
        let mut reader = Cursor::new(b"abc");
        let mut frame = [0u8; 4];
        assert_eq!(
            read_stickman_rgba_frame(&mut reader, &mut frame)
                .unwrap_err()
                .kind(),
            ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn seek_limit_points_to_the_last_frame_before_video_end() {
        assert_eq!(STICKMAN_PREVIEW_LAST_FRAME_MS, 4_933);
        assert!(STICKMAN_PREVIEW_LAST_FRAME_MS < STICKMAN_PREVIEW_DURATION_MS);
    }

    #[test]
    fn artifact_video_preview_uses_duration_metadata_with_a_five_minute_limit() {
        let mut player = StickmanPlayer::default();
        assert_eq!(player.active_duration_ms(), STICKMAN_PREVIEW_DURATION_MS);
        player.external_duration_ms = Some(500_000);
        assert_eq!(player.active_duration_ms(), 300_000);
        assert_eq!(player.last_seek_ms(), 299_933);
        player.external_duration_ms = Some(200);
        assert_eq!(player.active_duration_ms(), 1_000);
    }

    #[test]
    fn comparison_preview_requires_a_project_absolute_path_and_valid_sha256() {
        let mut source = Source {
            local_path: std::env::temp_dir()
                .join("comparison-preview.mp4")
                .display()
                .to_string(),
            file_name: "comparison-preview.mp4".into(),
            sha256: "a".repeat(64),
            duration_seconds: Some(12.5),
            ..Source::default()
        };
        let artifact = comparison_preview_artifact_record(
            "project-a",
            ComparisonProbeTarget::SourceA,
            &source.file_name,
            &source.local_path,
            &source.sha256,
            source.duration_seconds,
        )
        .unwrap();
        assert_eq!(artifact.project_id, "project-a");
        assert_eq!(artifact.tool_id, "comparison-preview");
        assert_eq!(artifact.storage_ref, source.local_path);
        assert_eq!(artifact.metadata["durationSeconds"], 12.5);
        let intro = comparison_preview_artifact_record(
            "project-a",
            ComparisonProbeTarget::Intro,
            "intro.mp4",
            &source.local_path,
            &source.sha256,
            Some(3.0),
        )
        .unwrap();
        assert_eq!(intro.metadata["target"], "intro");
        assert_eq!(intro.name, "intro.mp4");
        assert!(
            comparison_preview_artifact_record(
                "project-a",
                ComparisonProbeTarget::Audio,
                "audio.mp3",
                &source.local_path,
                &source.sha256,
                Some(3.0),
            )
            .is_err()
        );
        assert!(
            comparison_preview_artifact_record(
                "desktop-global",
                ComparisonProbeTarget::SourceA,
                &source.file_name,
                &source.local_path,
                &source.sha256,
                source.duration_seconds
            )
            .is_err()
        );
        source.sha256 = "invalid".into();
        assert!(
            comparison_preview_artifact_record(
                "project-a",
                ComparisonProbeTarget::SourceA,
                &source.file_name,
                &source.local_path,
                &source.sha256,
                source.duration_seconds
            )
            .unwrap_err()
            .contains("SHA-256")
        );
        source.sha256 = "a".repeat(64);
        source.local_path.clear();
        assert!(
            comparison_preview_artifact_record(
                "project-a",
                ComparisonProbeTarget::SourceA,
                &source.file_name,
                &source.local_path,
                &source.sha256,
                source.duration_seconds
            )
            .unwrap_err()
            .contains("importe")
        );
    }

    #[test]
    fn comparison_audio_preview_requires_project_managed_path_and_hash() {
        let path = std::env::temp_dir()
            .join("comparison-audio-preview.mp3")
            .display()
            .to_string();
        let artifact = comparison_audio_preview_artifact_record(
            "project-a",
            "music.mp3",
            &path,
            &"b".repeat(64),
            Some(32.0),
        )
        .unwrap();
        assert_eq!(artifact.project_id, "project-a");
        assert_eq!(artifact.mime_type, "audio/*");
        assert_eq!(artifact.metadata["target"], "audio");
        assert!(
            comparison_audio_preview_artifact_record(
                "desktop-global",
                "music.mp3",
                &path,
                &"b".repeat(64),
                Some(32.0),
            )
            .is_err()
        );
        assert!(
            comparison_audio_preview_artifact_record(
                "project-a",
                "music.mp3",
                "workflow:audio",
                &"b".repeat(64),
                Some(32.0),
            )
            .is_err()
        );
        assert!(
            comparison_audio_preview_artifact_record(
                "project-a",
                "music.mp3",
                &path,
                "invalid",
                Some(32.0),
            )
            .is_err()
        );
    }

    #[test]
    fn comparison_audio_preview_discards_a_changed_project_source_or_hash() {
        let current = || {
            comparison_audio_preview_matches(
                "project-a",
                "project-a",
                "C:/Desktop/audio.mp3",
                &"c".repeat(64),
                "project-a",
                "C:/Desktop/audio.mp3",
                &"c".repeat(64),
            )
        };
        assert!(current());
        assert!(!comparison_audio_preview_matches(
            "project-b",
            "project-a",
            "C:/Desktop/audio.mp3",
            &"c".repeat(64),
            "project-a",
            "C:/Desktop/audio.mp3",
            &"c".repeat(64),
        ));
        assert!(!comparison_audio_preview_matches(
            "project-a",
            "project-a",
            "C:/Desktop/other.mp3",
            &"c".repeat(64),
            "project-a",
            "C:/Desktop/audio.mp3",
            &"c".repeat(64),
        ));
        assert!(!comparison_audio_preview_matches(
            "project-a",
            "project-a",
            "C:/Desktop/audio.mp3",
            &"d".repeat(64),
            "project-a",
            "C:/Desktop/audio.mp3",
            &"c".repeat(64),
        ));
    }
}

#[cfg(test)]
mod comparison_registry_selection_tests {
    use super::comparison_ui::assign_comparison_registry_media;
    use crate::comparison::Source;
    use crate::media::ContentMediaRecord;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn media(source_ref: String) -> ContentMediaRecord {
        ContentMediaRecord {
            media_id: "desktop-asset:clip-a".into(),
            source_ref,
            label: "Clip A".into(),
            kind: "video".into(),
            surface: "asset".into(),
            lineage: None,
            classification: "unclassified".into(),
            segments: Vec::new(),
            treatments: Vec::new(),
            added_at: String::new(),
            updated_at: String::new(),
            extra: BTreeMap::new(),
        }
    }

    #[test]
    fn selecting_a_registry_video_keeps_the_project_media_id_and_invalidates_old_probe() {
        let path = std::env::temp_dir().join("clip-a.mp4");
        let mut source = Source {
            source_id: "previous-id".into(),
            local_path: "C:\\old.mp4".into(),
            file_name: "old.mp4".into(),
            sha256: "a".repeat(64),
            duration_seconds: Some(12.0),
            ..Source::default()
        };
        source
            .extra
            .insert("desktopMediaProbe".into(), json!({"width": 9}));
        assign_comparison_registry_media(&mut source, &media(path.display().to_string()));
        assert_eq!(source.source_id, "desktop-asset:clip-a");
        assert_eq!(source.local_path, path.display().to_string());
        assert_eq!(source.file_name, "clip-a.mp4");
        assert!(source.sha256.is_empty());
        assert!(source.duration_seconds.is_none());
        assert!(!source.extra.contains_key("desktopMediaProbe"));
        assert_eq!(source.extra["mediaRegistryId"], "desktop-asset:clip-a");
    }

    #[test]
    fn non_path_registry_reference_does_not_become_a_local_file_path() {
        let mut source = Source::default();
        assign_comparison_registry_media(&mut source, &media("workflow:clip-a".into()));
        assert_eq!(source.source_id, "desktop-asset:clip-a");
        assert!(source.local_path.is_empty());
        assert_eq!(source.file_name, "Clip A");
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Settings,
    Tools,
    Browser,
    EditingStudio,
    HyperframesStudio,
    Sites,
    Production,
    History,
    Projects,
    Module,
    Reference,
    Import,
}

pub(crate) use crate::sites::BrowserSurface;

#[derive(Clone)]
struct WorkspaceTab {
    screen: Screen,
    browser_surface: BrowserSurface,
    selected_tool_id: Option<String>,
    selected_reference_id: Option<String>,
}

impl WorkspaceTab {
    fn for_screen(screen: Screen) -> Self {
        let (screen, browser_surface) = match screen {
            Screen::Tools => (Screen::Browser, BrowserSurface::Tools),
            Screen::HyperframesStudio => (Screen::Browser, BrowserSurface::HyperframesStudio),
            screen => (screen, BrowserSurface::Navigator),
        };
        Self {
            screen,
            browser_surface,
            selected_tool_id: None,
            selected_reference_id: None,
        }
    }

    fn browser(surface: BrowserSurface) -> Self {
        Self {
            screen: Screen::Browser,
            browser_surface: surface,
            selected_tool_id: None,
            selected_reference_id: None,
        }
    }

    fn module(tool_id: &str) -> Self {
        Self {
            screen: Screen::Module,
            browser_surface: BrowserSurface::Navigator,
            selected_tool_id: Some(tool_id.to_owned()),
            selected_reference_id: None,
        }
    }

    fn reference(reference_id: &str) -> Self {
        Self {
            screen: Screen::Reference,
            browser_surface: BrowserSurface::Navigator,
            selected_tool_id: None,
            selected_reference_id: Some(reference_id.to_owned()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProjectRegistrySyncUiState {
    Pending,
    Running,
    Succeeded,
    Failed,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct PlanTaskProgress {
    total: usize,
    completed: usize,
    running: usize,
    awaiting_review: usize,
    needs_attention: usize,
    waiting: usize,
}

fn summarize_task_statuses<'a>(statuses: impl IntoIterator<Item = &'a str>) -> PlanTaskProgress {
    let mut summary = PlanTaskProgress::default();
    for status in statuses {
        summary.total += 1;
        match status {
            "completed" => summary.completed += 1,
            "running" => summary.running += 1,
            "awaiting_review" => summary.awaiting_review += 1,
            "failed" | "blocked_dependency" | "interrupted" => summary.needs_attention += 1,
            _ => summary.waiting += 1,
        }
    }
    summary
}

#[cfg(test)]
mod dashboard_progress_tests {
    use super::{PlanTaskProgress, summarize_task_statuses};

    #[test]
    fn dashboard_counts_completed_active_review_blocked_and_waiting_tasks() {
        let progress = summarize_task_statuses([
            "completed",
            "running",
            "awaiting_review",
            "failed",
            "blocked_dependency",
            "interrupted",
            "planned",
        ]);
        assert_eq!(
            progress,
            PlanTaskProgress {
                total: 7,
                completed: 1,
                running: 1,
                awaiting_review: 1,
                needs_attention: 3,
                waiting: 1,
            }
        );
    }

    #[test]
    fn dashboard_reports_empty_plan_without_dividing_by_zero() {
        let progress = summarize_task_statuses(std::iter::empty());
        assert_eq!(progress, PlanTaskProgress::default());
    }
}

fn project_tool_artifacts(
    artifacts: &[ArtifactRecord],
    project_id: &str,
    tool_id: &str,
) -> Vec<ArtifactRecord> {
    artifacts
        .iter()
        .filter(|artifact| artifact.project_id == project_id && artifact.tool_id == tool_id)
        .cloned()
        .collect()
}

pub struct TrackContentApp {
    shell: app_state::ShellUiState,
    dossier: app_state::DossierUiState,
    project_catalog: app_state::ProjectCatalogUiState,
    stickman: app_state::StickmanUiState,
    artifacts: app_state::ArtifactUiState,
    media_viewer: app_state::MediaViewerUiState,
    scripts: app_state::ScriptUiState,
    capture: app_state::CaptureUiState,
    capcut: app_state::CapCutUiState,
    dynamic_text: app_state::DynamicTextUiState,
    quiz_video: app_state::QuizVideoUiState,
    visual_variation: app_state::VisualVariationUiState,
    frame_animation: app_state::FrameAnimationUiState,
    compilation: app_state::CompilationUiState,
    hyperframes: app_state::HyperFramesUiState,
    voice: app_state::VoiceUiState,
    audacity: app_state::AudacityUiState,
    speech: app_state::SpeechUiState,
    media: app_state::MediaUiState,
    vectorize: app_state::VectorizeUiState,
    workspaces: app_state::WorkspaceUiState,
    operations_refresh: run_state::OperationsRefreshState,
    #[cfg(feature = "gui-diagnostics")]
    diagnostic_open_project_picker: bool,
    #[cfg(feature = "gui-diagnostics")]
    diagnostic_skip_composition_player: bool,
}

fn parse_run_timestamp_ms(value: &Value) -> Option<i64> {
    let text = value.as_str()?;
    let (date, time) = text.split_once('T')?;
    if date.len() != 10 || !time.ends_with('Z') {
        return None;
    }
    let year: i64 = date.get(0..4)?.parse().ok()?;
    let month: i64 = date.get(5..7)?.parse().ok()?;
    let day: i64 = date.get(8..10)?.parse().ok()?;
    if date.as_bytes().get(4) != Some(&b'-')
        || date.as_bytes().get(7) != Some(&b'-')
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
    {
        return None;
    }
    let clock = time.strip_suffix('Z')?;
    let (whole_seconds, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    if whole_seconds.len() != 8
        || whole_seconds.as_bytes().get(2) != Some(&b':')
        || whole_seconds.as_bytes().get(5) != Some(&b':')
    {
        return None;
    }
    let hour: i64 = whole_seconds.get(0..2)?.parse().ok()?;
    let minute: i64 = whole_seconds.get(3..5)?.parse().ok()?;
    let second: i64 = whole_seconds.get(6..8)?.parse().ok()?;
    if hour > 23
        || minute > 59
        || second > 59
        || fraction.len() > 9
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let fraction_ms = if fraction.is_empty() {
        0
    } else {
        let digits = format!("{:0<3}", &fraction[..fraction.len().min(3)]);
        digits.parse::<i64>().ok()?
    };
    let adjusted_year = year - if month <= 2 { 1 } else { 0 };
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days_since_epoch = era * 146_097 + day_of_era - 719_468;
    Some((((days_since_epoch * 24 + hour) * 60 + minute) * 60 + second) * 1000 + fraction_ms)
}

fn comparison_pick_file(title: &str, filter: &str, extensions: &[&str]) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter, extensions)
        .pick_file()
}

fn block_on_file_dialog<F: std::future::Future>(future: F) -> F::Output {
    struct ThreadWake(std::thread::Thread);

    impl std::task::Wake for ThreadWake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = std::task::Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match std::future::Future::poll(future.as_mut(), &mut context) {
            std::task::Poll::Ready(output) => return output,
            std::task::Poll::Pending => std::thread::park(),
        }
    }
}

fn voice_polish_candidate_paths(
    source: &Path,
    output_directory: &Path,
) -> Result<(PathBuf, PathBuf), String> {
    if !source.is_file() {
        return Err("Choisis un fichier audio source existant.".to_owned());
    }
    if !output_directory.is_dir() {
        return Err("Le dossier de sortie doit exister.".to_owned());
    }
    let stem = source
        .file_stem()
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string_lossy().into_owned())
        .ok_or_else(|| "Le nom du fichier audio source est invalide.".to_owned())?;
    for sequence in 1..=10_000 {
        let suffix = if sequence == 1 {
            String::new()
        } else {
            format!("-{sequence}")
        };
        let output_path = output_directory.join(format!("{stem}-nettoyee{suffix}.wav"));
        let report_path = output_directory.join(format!("{stem}-nettoyee{suffix}-rapport.json"));
        if output_path != source && !output_path.exists() && !report_path.exists() {
            return Ok((output_path, report_path));
        }
    }
    Err("Aucun nom de sortie libre n’a été trouvé dans ce dossier.".to_owned())
}

fn voice_profile_candidate_paths(
    source: &Path,
    output_directory: &Path,
    include_grave: bool,
    include_claire: bool,
) -> Result<(Option<PathBuf>, Option<PathBuf>, PathBuf), String> {
    if !source.is_file() {
        return Err("Choisis un fichier audio source existant.".to_owned());
    }
    if !output_directory.is_dir() {
        return Err("Le dossier de sortie doit exister.".to_owned());
    }
    if !include_grave && !include_claire {
        return Err("Sélectionne au moins un profil de voix.".to_owned());
    }
    let stem = source
        .file_stem()
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string_lossy().into_owned())
        .ok_or_else(|| "Le nom du fichier audio source est invalide.".to_owned())?;
    for sequence in 1..=10_000 {
        let suffix = if sequence == 1 {
            String::new()
        } else {
            format!("-{sequence}")
        };
        let grave =
            include_grave.then(|| output_directory.join(format!("{stem}-voix-grave{suffix}.mp3")));
        let claire = include_claire
            .then(|| output_directory.join(format!("{stem}-voix-claire{suffix}.mp3")));
        let report = output_directory.join(format!("{stem}-profils-voix-rapport{suffix}.json"));
        let candidates = grave
            .iter()
            .chain(claire.iter())
            .chain(std::iter::once(&report));
        if candidates.into_iter().all(|path| {
            let source_matches = path
                .to_string_lossy()
                .eq_ignore_ascii_case(&source.to_string_lossy());
            !source_matches && !path.exists()
        }) {
            return Ok((grave, claire, report));
        }
    }
    Err("Aucun nom de sortie libre n’a été trouvé dans ce dossier.".to_owned())
}

#[cfg(test)]
mod voice_profile_path_tests {
    use super::voice_profile_candidate_paths;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("track-content-voice-paths-{nonce}"));
        fs::create_dir_all(&directory).expect("create test directory");
        directory
    }

    #[test]
    fn voice_profile_paths_choose_a_free_group_without_overwriting() {
        let directory = test_directory();
        let source = directory.join("prise.mp4");
        fs::write(&source, b"source").expect("write source");
        fs::write(directory.join("prise-voix-grave.mp3"), b"keep").expect("write collision");

        let (grave, claire, report) =
            voice_profile_candidate_paths(&source, &directory, true, true).expect("free paths");
        let grave = grave.expect("grave selected");
        let claire = claire.expect("claire selected");
        assert_eq!(grave.file_name().unwrap(), "prise-voix-grave-2.mp3");
        assert_eq!(claire.file_name().unwrap(), "prise-voix-claire-2.mp3");
        assert_eq!(
            report.file_name().unwrap(),
            "prise-profils-voix-rapport-2.json"
        );
        assert_eq!(
            fs::read(directory.join("prise-voix-grave.mp3")).unwrap(),
            b"keep"
        );

        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn voice_profile_paths_require_a_selected_profile() {
        let directory = test_directory();
        let source = directory.join("prise.wav");
        fs::write(&source, b"source").expect("write source");
        assert!(voice_profile_candidate_paths(&source, &directory, false, false).is_err());
        fs::remove_dir_all(directory).expect("remove test directory");
    }
}

fn is_speech_preview_storage_path(path: &Path, project_id: &str) -> bool {
    let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()))[..24].to_owned();
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let Some(uuid) = file_name
        .strip_prefix("speech-frame-")
        .and_then(|name| name.strip_suffix(".jpg"))
    else {
        return false;
    };
    let uuid_bytes = uuid.as_bytes();
    let valid_uuid = uuid_bytes.len() == 36
        && [8, 13, 18, 23]
            .iter()
            .all(|index| uuid_bytes[*index] == b'-')
        && uuid_bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| [8, 13, 18, 23].contains(&index) || byte.is_ascii_hexdigit());
    let parent = path.parent();
    let component_is = |candidate: Option<&Path>, expected: &str| {
        candidate
            .and_then(Path::file_name)
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(expected))
    };
    path.is_absolute()
        && valid_uuid
        && component_is(parent, &project_key)
        && component_is(parent.and_then(Path::parent), "speech-preview")
        && component_is(
            parent.and_then(Path::parent).and_then(Path::parent),
            "artifacts",
        )
}

fn parse_hex_color(value: &str) -> Option<egui::Color32> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(egui::Color32::from_rgb(red, green, blue))
}

fn media_filter_combo(
    ui: &mut egui::Ui,
    label: &str,
    selected: &mut String,
    options: &[(&str, &str)],
) {
    let selected_label = options
        .iter()
        .find(|(value, _)| *value == selected)
        .map(|(_, label)| *label)
        .unwrap_or("Tous");
    egui::ComboBox::from_label(label)
        .selected_text(selected_label)
        .show_ui(ui, |ui| {
            for (value, option_label) in options {
                ui.selectable_value(selected, (*value).to_owned(), *option_label);
            }
        });
}

fn media_detail_label(value: &str) -> &'static str {
    match value {
        "brut" => "Brut",
        "reposte" => "Reposté",
        "compilation" => "Compilation",
        "spiral-hypnose" => "Spiral / hypnose",
        "histoire" => "Histoire",
        "trouvee-ailleurs" => "Trouvée ailleurs",
        "creee-par-toi" => "Créée par toi",
        _ => "Détail inconnu",
    }
}

fn builtin_compilation_templates() -> Vec<Value> {
    vec![
        json!({"version":1,"id":"quick-cuts","name":"Coupes rapides","kind":"quick-cuts","clipSeconds":1.15,"rhythm":"alternating","transition":"cut"}),
        json!({"version":1,"id":"dynamic-pulse","name":"Rythme dynamique","kind":"dynamic-pulse","clipSeconds":1.65,"rhythm":"build","transition":"flash"}),
        json!({"version":1,"id":"clean-cards","name":"Cartes propres","kind":"clean-cards","clipSeconds":2.25,"rhythm":"steady","transition":"border"}),
    ]
}

/// Voix Edge TTS appliquée quand aucune voix n'est précisée : `female` vaut
/// `fr-FR-VivienneMultilingualNeural` en français. Règle et portée dans
/// `memory/agents/03-video-capcut-medias.md` (« Voix de synthèse »), défaut
/// technique partagé avec `TTS_DEFAULT_VOICE_KEY` de
/// `tools/tts-voice-catalog.mjs`.
const VOICE_TTS_DEFAULT_VOICE: &str = "female";

fn voice_tts_default_settings() -> BTreeMap<String, i32> {
    voice_tts_profile_settings("natural")
}

fn voice_tts_default_batch_settings() -> BTreeMap<String, BTreeMap<String, i32>> {
    ["natural", "warm", "clear", "dynamic"]
        .into_iter()
        .map(|profile| (profile.to_owned(), voice_tts_profile_settings(profile)))
        .collect()
}

fn voice_tts_profile_settings(profile: &str) -> BTreeMap<String, i32> {
    let values = match profile {
        "warm" => [
            ("rate", 0),
            ("pitch", -4),
            ("volume", 0),
            ("bass", 3),
            ("presence", -1),
            ("brilliance", -2),
        ],
        "clear" => [
            ("rate", 2),
            ("pitch", 2),
            ("volume", 0),
            ("bass", -1),
            ("presence", 3),
            ("brilliance", 2),
        ],
        "dynamic" => [
            ("rate", 8),
            ("pitch", 3),
            ("volume", 2),
            ("bass", 0),
            ("presence", 2),
            ("brilliance", 1),
        ],
        _ => [
            ("rate", 2),
            ("pitch", 0),
            ("volume", 0),
            ("bass", 0),
            ("presence", 0),
            ("brilliance", 0),
        ],
    };
    values
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

fn voice_tts_signature(project_id: &str, result: &Value) -> Option<String> {
    let signature = json!({
        "projectId": project_id,
        "voiceId": result.get("voiceId")?.as_str()?,
        "language": result.get("language")?.as_str()?,
        "profile": result.get("profile")?.as_str()?,
        "settings": result.get("settings")?,
    });
    Some(format!(
        "{:x}",
        sha2::Sha256::digest(serde_json::to_vec(&signature).ok()?)
    ))
}

fn saved_voice_auditions(operations: &[OperationRecord]) -> Vec<Value> {
    let mut auditions = Vec::new();
    for operation in operations {
        if operation.tool_id != "voice"
            || operation.settings.get("scriptId").and_then(Value::as_str)
                != Some("audio.tts-generate")
        {
            continue;
        }
        let output = &operation.outputs;
        match output.get("format").and_then(Value::as_str) {
            Some("track-content-voice-tts-result-v1")
                if operation.status == "completed"
                    && output.get("purpose").and_then(Value::as_str) == Some("audition")
                    && output
                        .get("requestId")
                        .and_then(Value::as_str)
                        .is_some_and(|id| !id.is_empty()) =>
            {
                auditions.push(output.clone());
            }
            Some("track-content-voice-tts-batch-result-v1")
                if matches!(operation.status.as_str(), "completed" | "failed")
                    && operation
                        .settings
                        .get("receiptValidated")
                        .and_then(Value::as_bool)
                        == Some(true)
                    && matches!(
                        output.get("status").and_then(Value::as_str),
                        Some("completed" | "partial")
                    )
                    && output.get("purpose").and_then(Value::as_str) == Some("audition") =>
            {
                if let Some(results) = output.get("results").and_then(Value::as_array) {
                    auditions.extend(
                        results
                            .iter()
                            .filter(|result| {
                                result.get("format").and_then(Value::as_str)
                                    == Some("track-content-voice-tts-result-v1")
                                    && result.get("purpose").and_then(Value::as_str)
                                        == Some("audition")
                                    && result
                                        .get("requestId")
                                        .and_then(Value::as_str)
                                        .is_some_and(|id| !id.is_empty())
                            })
                            .cloned(),
                    );
                }
            }
            _ => {}
        }
        auditions.truncate(12);
        if auditions.len() == 12 {
            break;
        }
    }
    auditions
}

type VoiceComparisonPreview = (String, String, PathBuf);
fn audacity_audio_comparison_candidates(files: &[Value]) -> Vec<(String, String, String)> {
    const MAX_SOURCE_BYTES: u64 = 32 * 1024 * 1024;
    files
        .iter()
        .filter_map(|item| {
            if item.get("available").and_then(Value::as_bool) != Some(true)
                || !item
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .is_some_and(|mime| mime.starts_with("audio/"))
            {
                return None;
            }
            let name = item.get("name").and_then(Value::as_str)?.trim();
            let storage_ref = item.get("storageRef").and_then(Value::as_str)?.trim();
            let sha256 = item.get("sha256").and_then(Value::as_str)?;
            let size_bytes = item.get("sizeBytes").and_then(Value::as_u64)?;
            if name.is_empty()
                || storage_ref.is_empty()
                || size_bytes == 0
                || size_bytes > MAX_SOURCE_BYTES
                || sha256.len() != 64
                || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                return None;
            }
            Some((name.to_owned(), storage_ref.to_owned(), sha256.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod voice_audition_history_tests {
    use super::saved_voice_auditions;
    use crate::storage::OperationRecord;
    use serde_json::{Value, json};

    fn operation(
        id: &str,
        status: &str,
        script_id: &str,
        purpose: &str,
        format: &str,
    ) -> OperationRecord {
        OperationRecord {
            operation_id: id.to_owned(),
            project_id: "project-a".to_owned(),
            draft_id: None,
            tool_id: "voice".to_owned(),
            status: status.to_owned(),
            settings: json!({"scriptId": script_id}),
            inputs: json!({}),
            outputs: json!({"format": format, "purpose": purpose, "requestId": id}),
            error: None,
            created_at_ms: 1,
            started_at_ms: Some(1),
            completed_at_ms: Some(2),
            duration_ms: Some(1),
        }
    }

    fn batch_operation(status: &str, result_status: &str, results: Vec<Value>) -> OperationRecord {
        OperationRecord {
            operation_id: "batch-a".to_owned(),
            project_id: "project-a".to_owned(),
            draft_id: None,
            tool_id: "voice".to_owned(),
            status: status.to_owned(),
            settings: json!({"scriptId":"audio.tts-generate","receiptValidated":true}),
            inputs: json!({}),
            outputs: json!({
                "format":"track-content-voice-tts-batch-result-v1",
                "schemaVersion":1,
                "purpose":"audition",
                "status":result_status,
                "results":results
            }),
            error: (status == "failed").then(|| "Un profil a échoué.".to_owned()),
            created_at_ms: 1,
            started_at_ms: Some(1),
            completed_at_ms: Some(2),
            duration_ms: Some(1),
        }
    }

    fn audition_result(request_id: &str) -> Value {
        json!({
            "format":"track-content-voice-tts-result-v1",
            "schemaVersion":1,
            "purpose":"audition",
            "requestId":request_id
        })
    }

    #[test]
    fn audition_history_keeps_only_completed_edge_tts_audition_receipts() {
        let operations = vec![
            operation(
                "audition-a",
                "completed",
                "audio.tts-generate",
                "audition",
                "track-content-voice-tts-result-v1",
            ),
            operation(
                "narration-a",
                "completed",
                "audio.tts-generate",
                "narration",
                "track-content-voice-tts-result-v1",
            ),
            operation(
                "failed-audition",
                "failed",
                "audio.tts-generate",
                "audition",
                "track-content-voice-tts-result-v1",
            ),
            operation(
                "other-tool",
                "completed",
                "audio.voice-polish",
                "audition",
                "track-content-voice-tts-result-v1",
            ),
        ];
        let history = saved_voice_auditions(&operations);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0]["requestId"], "audition-a");
    }

    #[test]
    fn audition_history_flattens_batch_results_and_keeps_completed_profiles_from_partial_batches() {
        let operations = vec![
            batch_operation(
                "failed",
                "partial",
                vec![
                    audition_result("batch-natural"),
                    audition_result("batch-warm"),
                ],
            ),
            operation(
                "single-audition",
                "completed",
                "audio.tts-generate",
                "audition",
                "track-content-voice-tts-result-v1",
            ),
        ];
        let history = saved_voice_auditions(&operations);
        assert_eq!(
            history
                .iter()
                .map(|result| result["requestId"].as_str().unwrap_or_default())
                .collect::<Vec<_>>(),
            vec!["batch-natural", "batch-warm", "single-audition"]
        );
    }
}

#[cfg(test)]
mod voice_tts_batch_contract_tests {
    use super::{
        LocalVoiceTtsProfile, LocalVoiceTtsRequestMetadata, voice_tts_batch_result_artifacts,
        voice_tts_default_batch_settings, voice_tts_preflight_matches,
    };
    use serde_json::{Value, json};
    use sha2::Digest;
    use std::path::PathBuf;

    fn request_ids() -> (&'static str, [&'static str; 4]) {
        (
            "00000000-0000-4000-8000-000000000000",
            [
                "10000000-0000-4000-8000-000000000001",
                "20000000-0000-4000-8000-000000000002",
                "30000000-0000-4000-8000-000000000003",
                "40000000-0000-4000-8000-000000000004",
            ],
        )
    }

    fn metadata() -> LocalVoiceTtsRequestMetadata {
        let (batch_id, request_ids) = request_ids();
        let defaults = voice_tts_default_batch_settings();
        LocalVoiceTtsRequestMetadata {
            schema_version: 2,
            request_id: batch_id.to_owned(),
            project_id: "project-a".to_owned(),
            voice: "female".to_owned(),
            language: "auto".to_owned(),
            purpose: "audition".to_owned(),
            approved_audition_id: None,
            request_sha256: "a".repeat(64),
            profiles: ["natural", "warm", "clear", "dynamic"]
                .into_iter()
                .zip(request_ids)
                .map(|(profile, request_id)| LocalVoiceTtsProfile {
                    profile: profile.to_owned(),
                    request_id: request_id.to_owned(),
                    settings: defaults.get(profile).cloned().unwrap_or_default(),
                })
                .collect(),
        }
    }

    fn preflight(metadata: &LocalVoiceTtsRequestMetadata) -> Value {
        let profiles = metadata
            .profiles
            .iter()
            .map(|profile| {
                json!({
                    "profile": profile.profile,
                    "requestId": profile.request_id,
                    "preflight": {
                        "format":"track-content-voice-tts-preflight-v1",
                        "schemaVersion":1,
                        "ready":true,
                        "projectId":metadata.project_id,
                        "requestId":profile.request_id,
                        "requestSha256":metadata.request_sha256,
                        "voiceId":"fr-FR-VivienneMultilingualNeural",
                        "language":"fr",
                        "profile":profile.profile,
                        "purpose":"audition",
                        "settings":profile.settings,
                    }
                })
            })
            .collect::<Vec<_>>();
        json!({
            "format":"track-content-voice-tts-batch-preflight-v1",
            "schemaVersion":1,
            "ready":true,
            "projectId":metadata.project_id,
            "batchId":metadata.request_id,
            "requestSha256":metadata.request_sha256,
            "voiceId":"fr-FR-VivienneMultilingualNeural",
            "language":"fr",
            "purpose":"audition",
            "profiles":profiles,
        })
    }

    #[test]
    fn batch_preflight_requires_each_profile_to_match_its_local_request() {
        let metadata = metadata();
        let mut receipt = preflight(&metadata);
        assert!(voice_tts_preflight_matches(
            &receipt,
            &metadata,
            "project-a"
        ));
        receipt["profiles"][2]["preflight"]["settings"]["rate"] = json!(30);
        assert!(!voice_tts_preflight_matches(
            &receipt,
            &metadata,
            "project-a"
        ));
        let receipt = preflight(&metadata);
        assert!(!voice_tts_preflight_matches(
            &receipt,
            &metadata,
            "project-other"
        ));
    }

    fn fake_individual_result(
        metadata: &LocalVoiceTtsRequestMetadata,
        local_app_data: &std::path::Path,
    ) -> Value {
        let profile = &metadata.profiles[0];
        let project_hash = format!("{:x}", sha2::Sha256::digest(metadata.project_id.as_bytes()));
        let output_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("artifacts")
            .join("voice")
            .join(&project_hash[..24])
            .join(format!("tts-{}", profile.request_id));
        std::fs::create_dir_all(&output_dir).expect("test output folder can be created");
        let files: [(&str, &str, &str, &[u8]); 3] = [
            ("narration.mp3", "audio", "audio/mpeg", b"fake-mp3"),
            (
                "narration-mot-par-mot.srt",
                "subtitle",
                "application/x-subrip",
                b"1\n00:00:00,000 --> 00:00:00,500\nBonjour\n",
            ),
            ("rapport.json", "report", "application/json", b"{}\n"),
        ];
        let items = files
            .iter()
            .map(|(filename, kind, mime, bytes)| {
                let path: PathBuf = output_dir.join(filename);
                std::fs::write(&path, bytes).expect("test artifact can be written");
                json!({
                    "storageRef":path.to_string_lossy(),
                    "name":filename,
                    "kind":kind,
                    "mimeType":mime,
                    "sizeBytes":bytes.len(),
                    "sha256":format!("{:x}",sha2::Sha256::digest(bytes)),
                    "metadata":{"profile":profile.profile},
                })
            })
            .collect::<Vec<_>>();
        json!({
            "format":"track-content-voice-tts-result-v1",
            "schemaVersion":1,
            "status":"completed",
            "projectId":metadata.project_id,
            "requestId":profile.request_id,
            "requestSha256":metadata.request_sha256,
            "engine":"edge-tts",
            "language":"fr",
            "requestedLanguage":metadata.language,
            "voice":"female",
            "voiceId":"fr-FR-VivienneMultilingualNeural",
            "voiceLabel":"Voix féminine · Vivienne",
            "profile":profile.profile,
            "purpose":"audition",
            "approvedAuditionRequestId":null,
            "settings":profile.settings,
            "durationSeconds":2.0,
            "artifacts":items,
        })
    }

    #[test]
    fn partial_batch_receipt_registers_only_verified_completed_profiles() {
        let metadata = metadata();
        let local_app_data = std::env::temp_dir().join(format!(
            "track-content-tts-batch-contract-{}",
            uuid::Uuid::new_v4()
        ));
        let individual = fake_individual_result(&metadata, &local_app_data);
        let completed_artifacts = individual["artifacts"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let profiles = json!([
            {"profile":"natural","requestId":metadata.profiles[0].request_id,"status":"completed","durationSeconds":2.0},
            {"profile":"warm","requestId":metadata.profiles[1].request_id,"status":"failed","error":"La génération Edge TTS du profil warm a échoué."},
            {"profile":"clear","requestId":metadata.profiles[2].request_id,"status":"not_run","reason":"Un profil précédent a échoué."},
            {"profile":"dynamic","requestId":metadata.profiles[3].request_id,"status":"not_run","reason":"Un profil précédent a échoué."}
        ]);
        let mut receipt = json!({
            "format":"track-content-voice-tts-batch-result-v1",
            "schemaVersion":1,
            "status":"partial",
            "projectId":metadata.project_id,
            "batchId":metadata.request_id,
            "requestSha256":metadata.request_sha256,
            "engine":"edge-tts",
            "purpose":"audition",
            "voiceId":"fr-FR-VivienneMultilingualNeural",
            "language":"fr",
            "profileCount":4,
            "completedProfileCount":1,
            "failedProfileCount":1,
            "notRunProfileCount":2,
            "profiles":profiles,
            "results":[individual],
            "failures":[{"profile":"warm","requestId":metadata.profiles[1].request_id,"error":"La génération Edge TTS du profil warm a échoué."}],
            "artifacts":completed_artifacts,
        });
        let artifacts = voice_tts_batch_result_artifacts(&receipt, &metadata, &local_app_data, 10)
            .expect("completed profile assets and partial receipt are valid");
        assert_eq!(artifacts.len(), 3);
        assert!(artifacts.iter().all(|artifact| {
            artifact.metadata.get("profile").and_then(Value::as_str) == Some("natural")
        }));
        receipt["failures"][0]["requestId"] = json!(metadata.profiles[2].request_id);
        assert!(
            voice_tts_batch_result_artifacts(&receipt, &metadata, &local_app_data, 10).is_err()
        );
        std::fs::remove_dir_all(local_app_data).expect("test output folder can be removed");
    }
}

#[cfg(test)]
mod audacity_audio_comparison_tests {
    use super::audacity_audio_comparison_candidates;
    use serde_json::json;

    fn audio(name: &str, size_bytes: u64, sha256: &str) -> serde_json::Value {
        json!({"available":true,"mimeType":"audio/wav","name":name,"storageRef":format!("artifacts/audio/{name}"),"sizeBytes":size_bytes,"sha256":sha256})
    }

    #[test]
    fn comparison_only_lists_available_bounded_audio_files_with_hashes() {
        let files = vec![
            audio("prise.wav", 1024, &"a".repeat(64)),
            audio("variante.wav", 2048, &"b".repeat(64)),
            audio("too-large.wav", 32 * 1024 * 1024 + 1, &"c".repeat(64)),
            audio("bad-hash.wav", 1024, "bad"),
            json!({"available":false,"mimeType":"audio/wav","name":"missing.wav","storageRef":"artifacts/missing.wav","sizeBytes":1024,"sha256":&"d".repeat(64)}),
            json!({"available":true,"mimeType":"application/json","name":"report.json","storageRef":"artifacts/report.json","sizeBytes":1024,"sha256":&"e".repeat(64)}),
        ];
        let candidates = audacity_audio_comparison_candidates(&files);
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].0, "prise.wav");
        assert_eq!(candidates[1].0, "variante.wav");
    }
}

fn local_desktop_artifact_path(storage_ref: &str) -> Result<PathBuf, String> {
    crate::artifact_access::local_path(storage_ref)
}

fn artifact_preview_duration_ms(artifact: &ArtifactRecord) -> u64 {
    let seconds = artifact
        .metadata
        .get("durationSeconds")
        .or_else(|| artifact.metadata.get("duration"))
        .and_then(Value::as_f64)
        .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
        .unwrap_or(10.0)
        .clamp(1.0, 300.0);
    (seconds * 1000.0).round() as u64
}

fn frame_animation_artifact_record(
    project_id: &str,
    item: &Value,
) -> Result<ArtifactRecord, String> {
    if item
        .get("projectId")
        .and_then(Value::as_str)
        .is_some_and(|owner| owner != project_id)
    {
        return Err("La capture appartient à un autre projet.".into());
    }
    let storage_ref = item
        .get("storageRef")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or("La référence de la capture est absente.")?;
    let sha256 = item
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("L’empreinte SHA-256 de la capture est absente ou invalide.")?;
    let kind = item
        .get("kind")
        .and_then(Value::as_str)
        .ok_or("Le type de la capture est absent.")?;
    let mime_type = item
        .get("mimeType")
        .and_then(Value::as_str)
        .ok_or("Le format de la capture est absent.")?;
    Ok(ArtifactRecord {
        artifact_id: storage_ref.to_owned(),
        project_id: project_id.to_owned(),
        tool_id: "frame-animation".into(),
        kind: kind.to_owned(),
        name: item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Résultat")
            .to_owned(),
        mime_type: mime_type.to_owned(),
        storage_ref: storage_ref.to_owned(),
        sha256: sha256.to_owned(),
        prompt: None,
        metadata: item.get("metadata").cloned().unwrap_or(Value::Null),
        created_at_ms: 0,
        updated_at_ms: 0,
    })
}

fn vectorize_preview_matches_artifact(
    preview_tool_id: &str,
    preview_artifact_id: &str,
    artifact_id: &str,
) -> bool {
    preview_tool_id == "vectorize"
        && !preview_artifact_id.is_empty()
        && preview_artifact_id == artifact_id
}

fn visual_watcher_status_label(status: &str) -> &'static str {
    match status {
        "watching" => "Surveillance active",
        "waiting-stability" => "Attente d’une source stable",
        "waiting-capcut-close" => "CapCut doit être fermé",
        "waiting-resources" => "En attente des ressources partagées",
        "processing" => "Ajout de la piste miroir en cours",
        "stopping" => "Arrêt demandé; la transaction finit ou restaure sa sauvegarde",
        "up-to-date" => "Projet à jour",
        "needs-media-selection" => "Sélection de médias requise",
        "error" => "Erreur du watcher",
        "stopped" => "Surveillance arrêtée",
        _ => "État inconnu",
    }
}

fn visual_watcher_heartbeat_label(timestamp_ms: i64) -> String {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(timestamp_ms);
    let seconds = now_ms.saturating_sub(timestamp_ms).max(0) / 1_000;
    if seconds < 60 {
        format!("il y a {seconds} s")
    } else if seconds < 3_600 {
        format!("il y a {} min", seconds / 60)
    } else {
        format!("il y a {} h", seconds / 3_600)
    }
}

fn visual_watcher_heartbeat_is_stale(timestamp_ms: i64) -> bool {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(timestamp_ms);
    now_ms.saturating_sub(timestamp_ms) > 10_000
}

fn script_stdout_json(run: &Value) -> Option<Value> {
    run.get("logs")?
        .as_array()?
        .iter()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            entry
                .get("message")
                .and_then(Value::as_str)
                .and_then(|message| serde_json::from_str::<Value>(message.trim()).ok())
        })
}

#[derive(Clone, Debug)]
struct LocalVoiceTtsProfile {
    profile: String,
    request_id: String,
    settings: BTreeMap<String, i32>,
}

#[derive(Clone, Debug)]
struct LocalVoiceTtsRequestMetadata {
    schema_version: u64,
    request_id: String,
    project_id: String,
    voice: String,
    language: String,
    purpose: String,
    approved_audition_id: Option<String>,
    request_sha256: String,
    profiles: Vec<LocalVoiceTtsProfile>,
}

fn local_voice_request_metadata(request_path: &str) -> Option<LocalVoiceTtsRequestMetadata> {
    let local_app_data = crate::desktop_data::local_root_os().map(PathBuf::from)?;
    let input_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("agent-inputs")
        .canonicalize()
        .ok()?;
    let candidate = PathBuf::from(request_path);
    let info = std::fs::symlink_metadata(&candidate).ok()?;
    if !info.is_file() || info.file_type().is_symlink() || info.len() > 512 * 1024 {
        return None;
    }
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(&input_root) {
        return None;
    }
    let bytes = std::fs::read(canonical).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let schema_version = value.get("schema_version").and_then(Value::as_u64)?;
    let project_id = value.get("project_id").and_then(Value::as_str)?.to_owned();
    let voice = value.get("voice").and_then(Value::as_str)?.to_owned();
    let language = value.get("language").and_then(Value::as_str)?.to_owned();
    if project_id.trim().is_empty()
        || !matches!(voice.as_str(), "male" | "female" | "henri")
        || !matches!(
            language.as_str(),
            "auto" | "fr" | "en" | "es" | "it" | "de" | "pt"
        )
    {
        return None;
    }
    let purpose = value.get("purpose").and_then(Value::as_str)?;
    if !matches!(purpose, "audition" | "narration") {
        return None;
    }
    let approved_audition_id = value
        .get("approved_audition_request_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if (purpose == "narration") != approved_audition_id.is_some()
        || approved_audition_id
            .as_deref()
            .is_some_and(|id| !is_uuid_v4_identifier(id))
    {
        return None;
    }
    let (request_id, profiles) = match schema_version {
        1 => {
            let request_id = value.get("request_id").and_then(Value::as_str)?.to_owned();
            let profile = value.get("profile").and_then(Value::as_str)?.to_owned();
            let settings = local_voice_tts_settings(value.get("settings")?)?;
            if !is_uuid_v4_identifier(&request_id)
                || !matches!(profile.as_str(), "natural" | "warm" | "clear" | "dynamic")
            {
                return None;
            }
            (
                request_id.clone(),
                vec![LocalVoiceTtsProfile {
                    profile,
                    request_id,
                    settings,
                }],
            )
        }
        2 if purpose == "audition" && approved_audition_id.is_none() => {
            let batch_id = value.get("batch_id").and_then(Value::as_str)?.to_owned();
            if !is_uuid_v4_identifier(&batch_id) {
                return None;
            }
            let entries = value.get("profiles").and_then(Value::as_array)?;
            let expected_profiles = ["natural", "warm", "clear", "dynamic"];
            if entries.len() != expected_profiles.len() {
                return None;
            }
            let mut request_ids = BTreeSet::from([batch_id.to_lowercase()]);
            let mut profiles = Vec::with_capacity(expected_profiles.len());
            for (entry, expected_profile) in entries.iter().zip(expected_profiles) {
                let profile = entry.get("profile").and_then(Value::as_str)?;
                let request_id = entry.get("request_id").and_then(Value::as_str)?;
                if profile != expected_profile
                    || !is_uuid_v4_identifier(request_id)
                    || !request_ids.insert(request_id.to_lowercase())
                {
                    return None;
                }
                profiles.push(LocalVoiceTtsProfile {
                    profile: profile.to_owned(),
                    request_id: request_id.to_owned(),
                    settings: local_voice_tts_settings(entry.get("settings")?)?,
                });
            }
            (batch_id, profiles)
        }
        _ => return None,
    };
    let request_sha256 = format!("{:x}", sha2::Sha256::digest(&bytes));
    Some(LocalVoiceTtsRequestMetadata {
        schema_version,
        request_id,
        project_id,
        voice,
        language,
        purpose: purpose.to_owned(),
        approved_audition_id,
        request_sha256,
        profiles,
    })
}

fn local_voice_tts_settings(value: &Value) -> Option<BTreeMap<String, i32>> {
    let object = value.as_object()?;
    let expected_keys = ["rate", "pitch", "volume", "bass", "presence", "brilliance"];
    if object.len() != expected_keys.len()
        || object
            .keys()
            .any(|key| !expected_keys.contains(&key.as_str()))
    {
        return None;
    }
    let mut settings = BTreeMap::new();
    for (key, minimum, maximum) in [
        ("rate", -30, 30),
        ("pitch", -40, 40),
        ("volume", -20, 20),
        ("bass", -6, 6),
        ("presence", -6, 6),
        ("brilliance", -6, 6),
    ] {
        let setting = value
            .get(key)?
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())?;
        if !(minimum..=maximum).contains(&setting) {
            return None;
        }
        settings.insert(key.to_owned(), setting);
    }
    Some(settings)
}

fn is_uuid_v4_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && [8, 13, 18, 23]
            .into_iter()
            .all(|index| bytes[index] == b'-')
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| [8, 13, 18, 23].contains(&index) || byte.is_ascii_hexdigit())
        && bytes[14] == b'4'
        && matches!(bytes[19].to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b')
}

fn voice_tts_preflight_request_id(preflight: &Value) -> Option<&str> {
    match preflight.get("format").and_then(Value::as_str) {
        Some("track-content-voice-tts-preflight-v1") => {
            preflight.get("requestId").and_then(Value::as_str)
        }
        Some("track-content-voice-tts-batch-preflight-v1") => {
            preflight.get("batchId").and_then(Value::as_str)
        }
        _ => None,
    }
}

fn voice_tts_preflight_matches(
    preflight: &Value,
    metadata: &LocalVoiceTtsRequestMetadata,
    project_id: &str,
) -> bool {
    if preflight.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || preflight.get("ready").and_then(Value::as_bool) != Some(true)
        || preflight.get("projectId").and_then(Value::as_str) != Some(project_id)
        || metadata.project_id != project_id
        || preflight.get("requestSha256").and_then(Value::as_str)
            != Some(metadata.request_sha256.as_str())
        || preflight.get("purpose").and_then(Value::as_str) != Some(metadata.purpose.as_str())
    {
        return false;
    }
    match metadata.schema_version {
        1 => {
            preflight.get("format").and_then(Value::as_str)
                == Some("track-content-voice-tts-preflight-v1")
                && preflight.get("requestId").and_then(Value::as_str)
                    == Some(metadata.request_id.as_str())
                && preflight
                    .get("approvedAuditionRequestId")
                    .and_then(Value::as_str)
                    == metadata.approved_audition_id.as_deref()
                && metadata.profiles.first().is_some_and(|profile| {
                    preflight.get("profile").and_then(Value::as_str)
                        == Some(profile.profile.as_str())
                        && preflight.get("settings") == Some(&json!(profile.settings))
                })
        }
        2 => {
            if preflight.get("format").and_then(Value::as_str)
                != Some("track-content-voice-tts-batch-preflight-v1")
                || preflight.get("batchId").and_then(Value::as_str)
                    != Some(metadata.request_id.as_str())
            {
                return false;
            }
            let Some(batch_voice_id) = preflight
                .get("voiceId")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            else {
                return false;
            };
            let Some(batch_language) = preflight
                .get("language")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
            else {
                return false;
            };
            let Some(profile_preflights) = preflight.get("profiles").and_then(Value::as_array)
            else {
                return false;
            };
            profile_preflights.len() == metadata.profiles.len()
                && profile_preflights
                    .iter()
                    .zip(&metadata.profiles)
                    .all(|(entry, expected)| {
                        entry.get("profile").and_then(Value::as_str)
                            == Some(expected.profile.as_str())
                            && entry.get("requestId").and_then(Value::as_str)
                                == Some(expected.request_id.as_str())
                            && entry.get("preflight").is_some_and(|inner| {
                                inner.get("format").and_then(Value::as_str)
                                    == Some("track-content-voice-tts-preflight-v1")
                                    && inner.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                                    && inner.get("ready").and_then(Value::as_bool) == Some(true)
                                    && inner.get("projectId").and_then(Value::as_str)
                                        == Some(project_id)
                                    && inner.get("requestId").and_then(Value::as_str)
                                        == Some(expected.request_id.as_str())
                                    && inner.get("requestSha256").and_then(Value::as_str)
                                        == Some(metadata.request_sha256.as_str())
                                    && inner.get("profile").and_then(Value::as_str)
                                        == Some(expected.profile.as_str())
                                    && inner.get("purpose").and_then(Value::as_str)
                                        == Some("audition")
                                    && inner.get("settings") == Some(&json!(expected.settings))
                                    && inner.get("voiceId").and_then(Value::as_str)
                                        == Some(batch_voice_id)
                                    && inner.get("language").and_then(Value::as_str)
                                        == Some(batch_language)
                            })
                    })
        }
        _ => false,
    }
}

fn voice_tts_result_artifacts(
    result: &Value,
    project_id: &str,
    request_id: &str,
    request_sha256: &str,
    expected_profile: &LocalVoiceTtsProfile,
    expected_voice: &str,
    expected_language: &str,
    purpose: &str,
    approved_audition_id: Option<&str>,
    local_app_data: &std::path::Path,
    created_at_ms: i64,
) -> Result<Vec<ArtifactRecord>, String> {
    if !is_uuid_v4_identifier(request_id)
        || result.get("format").and_then(Value::as_str) != Some("track-content-voice-tts-result-v1")
        || result.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || result.get("status").and_then(Value::as_str) != Some("completed")
        || result.get("projectId").and_then(Value::as_str) != Some(project_id)
        || result.get("requestId").and_then(Value::as_str) != Some(request_id)
        || result.get("profile").and_then(Value::as_str) != Some(expected_profile.profile.as_str())
        || result.get("voice").and_then(Value::as_str) != Some(expected_voice)
        || result.get("requestedLanguage").and_then(Value::as_str) != Some(expected_language)
        || result.get("settings") != Some(&json!(expected_profile.settings))
        || !result
            .get("requestSha256")
            .and_then(Value::as_str)
            .is_some_and(|hash| hash.eq_ignore_ascii_case(request_sha256))
        || result.get("purpose").and_then(Value::as_str) != Some(purpose)
        || result
            .get("approvedAuditionRequestId")
            .and_then(Value::as_str)
            != approved_audition_id
    {
        return Err(
            "Le reçu individuel Edge TTS ne correspond pas à sa demande approuvée.".to_owned(),
        );
    }
    let items = result
        .get("artifacts")
        .and_then(Value::as_array)
        .filter(|items| items.len() == 3)
        .ok_or("Le reçu individuel doit contenir un MP3, un SRT et un rapport.")?;
    let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let output_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("voice")
        .join(&project_hash[..24])
        .join(format!("tts-{request_id}"))
        .canonicalize()
        .map_err(|_| {
            "Le dossier individuel Edge TTS est absent de la bibliothèque Desktop.".to_owned()
        })?;
    let mut seen_kinds = BTreeSet::new();
    let mut artifacts = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let kind = item.get("kind").and_then(Value::as_str).unwrap_or_default();
        let (expected_name, expected_mime, display_name) = match kind {
            "audio" => ("narration.mp3", "audio/mpeg", "Narration Edge TTS"),
            "subtitle" => (
                "narration-mot-par-mot.srt",
                "application/x-subrip",
                "Sous-titres mot par mot",
            ),
            "report" => ("rapport.json", "application/json", "Rapport de narration"),
            _ => return Err(format!("La sortie vocale {} a un type inconnu.", index + 1)),
        };
        let storage_ref = item
            .get("storageRef")
            .and_then(Value::as_str)
            .filter(|storage_ref| !storage_ref.trim().is_empty())
            .ok_or_else(|| {
                format!(
                    "La référence de la sortie vocale {} est absente.",
                    index + 1
                )
            })?;
        let candidate = PathBuf::from(storage_ref);
        let info = std::fs::symlink_metadata(&candidate)
            .map_err(|_| format!("La sortie vocale {} est absente.", index + 1))?;
        if !info.is_file() || info.file_type().is_symlink() || info.len() > 128 * 1024 * 1024 {
            return Err(format!(
                "La sortie vocale {} n’est pas un fichier ordinaire.",
                index + 1
            ));
        }
        let artifact_path = candidate
            .canonicalize()
            .map_err(|_| format!("La sortie vocale {} ne peut pas être vérifiée.", index + 1))?;
        if artifact_path.parent() != Some(output_dir.as_path())
            || artifact_path.file_name().and_then(|name| name.to_str()) != Some(expected_name)
            || item.get("mimeType").and_then(Value::as_str) != Some(expected_mime)
            || !seen_kinds.insert(kind.to_owned())
        {
            return Err(format!(
                "La sortie vocale {} ne correspond pas au dossier, au nom ou au format attendu.",
                index + 1
            ));
        }
        let bytes = std::fs::read(&artifact_path)
            .map_err(|_| format!("La sortie vocale {} ne peut pas être lue.", index + 1))?;
        let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
        let expected_sha = item
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if expected_sha.len() != 64
            || !actual_sha.eq_ignore_ascii_case(expected_sha)
            || item.get("sizeBytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
        {
            return Err(format!(
                "La taille ou l’empreinte SHA-256 de la sortie vocale {} ne correspond pas au reçu.",
                index + 1
            ));
        }
        let mut metadata = item
            .get("metadata")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        metadata.insert("requestId".to_owned(), json!(request_id));
        metadata.insert("sizeBytes".to_owned(), json!(bytes.len()));
        metadata.insert("profile".to_owned(), json!(expected_profile.profile));
        metadata.insert("voice".to_owned(), json!(expected_voice));
        metadata.insert("requestedLanguage".to_owned(), json!(expected_language));
        artifacts.push(ArtifactRecord {
            artifact_id: format!("voice-tts-{request_id}-{index}"),
            project_id: project_id.to_owned(),
            tool_id: "voice".to_owned(),
            kind: kind.to_owned(),
            name: display_name.to_owned(),
            mime_type: expected_mime.to_owned(),
            storage_ref: artifact_path.to_string_lossy().into_owned(),
            sha256: actual_sha,
            prompt: None,
            metadata: Value::Object(metadata),
            created_at_ms,
            updated_at_ms: created_at_ms,
        });
    }
    if seen_kinds
        != BTreeSet::from([
            "audio".to_owned(),
            "subtitle".to_owned(),
            "report".to_owned(),
        ])
    {
        return Err(
            "Le reçu individuel ne contient pas exactement un MP3, un SRT et un rapport."
                .to_owned(),
        );
    }
    Ok(artifacts)
}

fn voice_tts_batch_result_artifacts(
    result: &Value,
    metadata: &LocalVoiceTtsRequestMetadata,
    local_app_data: &std::path::Path,
    created_at_ms: i64,
) -> Result<Vec<ArtifactRecord>, String> {
    let invalid = || {
        "Le reçu batch Edge TTS ne correspond pas à la demande et à ses quatre profils.".to_owned()
    };
    if metadata.schema_version != 2
        || metadata.purpose != "audition"
        || !is_uuid_v4_identifier(&metadata.request_id)
        || result.get("format").and_then(Value::as_str)
            != Some("track-content-voice-tts-batch-result-v1")
        || result.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || result.get("projectId").and_then(Value::as_str) != Some(metadata.project_id.as_str())
        || result.get("batchId").and_then(Value::as_str) != Some(metadata.request_id.as_str())
        || !result
            .get("requestSha256")
            .and_then(Value::as_str)
            .is_some_and(|hash| hash.eq_ignore_ascii_case(&metadata.request_sha256))
        || result.get("purpose").and_then(Value::as_str) != Some("audition")
        || result.get("profileCount").and_then(Value::as_u64) != Some(4)
    {
        return Err(invalid());
    }
    let completed = result
        .get("completedProfileCount")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(invalid)?;
    let failed = result
        .get("failedProfileCount")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(invalid)?;
    let not_run = result
        .get("notRunProfileCount")
        .and_then(Value::as_u64)
        .and_then(|count| usize::try_from(count).ok())
        .ok_or_else(invalid)?;
    let status = result
        .get("status")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?;
    if completed + failed + not_run != 4
        || (status == "completed" && (completed != 4 || failed != 0 || not_run != 0))
        || (status == "partial"
            && (completed == 0 || completed >= 4 || failed != 1 || not_run != 3 - completed))
        || !matches!(status, "completed" | "partial")
    {
        return Err(invalid());
    }
    let profiles = result
        .get("profiles")
        .and_then(Value::as_array)
        .filter(|profiles| profiles.len() == metadata.profiles.len())
        .ok_or_else(invalid)?;
    let results = result
        .get("results")
        .and_then(Value::as_array)
        .filter(|results| results.len() == completed)
        .ok_or_else(invalid)?;
    let failures = result
        .get("failures")
        .and_then(Value::as_array)
        .filter(|failures| failures.len() == failed)
        .ok_or_else(invalid)?;
    let mut expected_flattened_artifacts = Vec::new();
    let mut artifacts = Vec::with_capacity(completed * 3);
    let mut expected_voice_id: Option<&str> = None;
    let mut expected_language: Option<&str> = None;
    for (index, (profile_status, expected)) in profiles.iter().zip(&metadata.profiles).enumerate() {
        let state = if index < completed {
            "completed"
        } else if index == completed && failed == 1 {
            "failed"
        } else {
            "not_run"
        };
        if profile_status.get("profile").and_then(Value::as_str) != Some(expected.profile.as_str())
            || profile_status.get("requestId").and_then(Value::as_str)
                != Some(expected.request_id.as_str())
            || profile_status.get("status").and_then(Value::as_str) != Some(state)
        {
            return Err(invalid());
        }
        if index >= completed {
            continue;
        }
        let profile_result = results.get(index).ok_or_else(invalid)?;
        let voice_id = profile_result
            .get("voiceId")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?;
        let language = profile_result
            .get("language")
            .and_then(Value::as_str)
            .ok_or_else(invalid)?;
        if expected_voice_id.is_some_and(|value| value != voice_id)
            || expected_language.is_some_and(|value| value != language)
        {
            return Err(invalid());
        }
        expected_voice_id = Some(voice_id);
        expected_language = Some(language);
        let inner = voice_tts_result_artifacts(
            profile_result,
            &metadata.project_id,
            &expected.request_id,
            &metadata.request_sha256,
            expected,
            &metadata.voice,
            &metadata.language,
            "audition",
            None,
            local_app_data,
            created_at_ms,
        )?;
        if let Some(items) = profile_result.get("artifacts").and_then(Value::as_array) {
            expected_flattened_artifacts.extend(items.iter().cloned());
        } else {
            return Err(invalid());
        }
        artifacts.extend(inner);
    }
    if status == "partial" {
        let failure = failures.first().ok_or_else(invalid)?;
        let failed_index = completed;
        let expected = metadata.profiles.get(failed_index).ok_or_else(invalid)?;
        if failure.get("profile").and_then(Value::as_str) != Some(expected.profile.as_str())
            || failure.get("requestId").and_then(Value::as_str)
                != Some(expected.request_id.as_str())
            || !failure
                .get("error")
                .and_then(Value::as_str)
                .is_some_and(|error| !error.trim().is_empty() && error.len() <= 1_000)
        {
            return Err(invalid());
        }
    }
    if result.get("artifacts") != Some(&Value::Array(expected_flattened_artifacts)) {
        return Err(invalid());
    }
    if expected_voice_id
        .is_some_and(|voice_id| result.get("voiceId").and_then(Value::as_str) != Some(voice_id))
        || expected_language.is_some_and(|language| {
            result.get("language").and_then(Value::as_str) != Some(language)
        })
    {
        return Err(invalid());
    }
    Ok(artifacts)
}

fn local_voice_sync_request(request_path: &str, expected_sha256: &str) -> Option<Value> {
    let local_app_data = crate::desktop_data::local_root_os().map(PathBuf::from)?;
    let input_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("agent-inputs")
        .canonicalize()
        .ok()?;
    let candidate = PathBuf::from(request_path);
    let info = std::fs::symlink_metadata(&candidate).ok()?;
    if !info.is_file()
        || info.file_type().is_symlink()
        || info.len() == 0
        || info.len() > 256 * 1024
    {
        return None;
    }
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(&input_root) {
        return None;
    }
    let bytes = std::fs::read(canonical).ok()?;
    let actual_sha256 = format!("{:x}", Sha256::digest(&bytes));
    if actual_sha256 != expected_sha256 {
        return None;
    }
    let request: Value = serde_json::from_slice(&bytes).ok()?;
    if request.get("schema_version").and_then(Value::as_u64) != Some(1)
        || request
            .get("project_id")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        || request
            .get("draft_id")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        || request
            .get("project_title")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        || request
            .get("expected_revision")
            .and_then(Value::as_i64)
            .is_none_or(|value| value < 1)
        || request
            .get("audio_artifact_id")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        || request
            .get("report_artifact_id")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        || request
            .get("operation_id")
            .and_then(Value::as_str)
            .is_none_or(|value| !value.starts_with("voice-sync-") || value.len() < 20)
        || request
            .get("offset_seconds")
            .and_then(Value::as_f64)
            .is_none_or(|value| !value.is_finite() || !(0.0..=86_400.0).contains(&value))
    {
        return None;
    }
    Some(request)
}

#[cfg(test)]
fn validate_desktop_artifact_path(
    desktop_root: &std::path::Path,
    storage_ref: &str,
) -> Result<PathBuf, String> {
    crate::artifact_access::validate_path(desktop_root, storage_ref)
}

#[cfg(test)]
mod artifact_path_tests {
    use super::*;
    use std::fs;

    #[test]
    fn script_outputs_are_parsed_only_from_structured_stdout() {
        let run = json!({"logs": [
            {"stream":"stderr", "message":"{\"format\":\"wrong\"}"},
            {"stream":"stdout", "message":"{\"format\":\"track-content-audacity-run-files-v1\",\"files\":[]}\n"}
        ]});
        assert_eq!(
            script_stdout_json(&run)
                .and_then(|value| value
                    .get("format")
                    .and_then(Value::as_str)
                    .map(str::to_owned))
                .as_deref(),
            Some("track-content-audacity-run-files-v1")
        );
    }

    #[test]
    fn compilation_artifact_results_are_isolated_by_project_and_tool() {
        let artifact = |artifact_id: &str, project_id: &str, tool_id: &str| ArtifactRecord {
            artifact_id: artifact_id.to_owned(),
            project_id: project_id.to_owned(),
            tool_id: tool_id.to_owned(),
            kind: "report".to_owned(),
            name: format!("{artifact_id}.json"),
            mime_type: "application/json".to_owned(),
            storage_ref: format!("C:/TrackContent/{artifact_id}.json"),
            sha256: "a".repeat(64),
            prompt: None,
            metadata: json!({}),
            created_at_ms: 1,
            updated_at_ms: 1,
        };
        let artifacts = [
            artifact("active-compilation", "project-active", "compilation"),
            artifact("other-project", "project-other", "compilation"),
            artifact("other-tool", "project-active", "motion"),
        ];

        let visible = project_tool_artifacts(&artifacts, "project-active", "compilation");

        assert_eq!(
            visible
                .iter()
                .map(|artifact| artifact.artifact_id.as_str())
                .collect::<Vec<_>>(),
            ["active-compilation"]
        );
    }

    #[test]
    fn artifact_image_preview_decodes_png_and_rejects_invalid_image_bytes() {
        let pose = &crate::stickman::POSES[0];
        let expected = image::load_from_memory(pose.png).unwrap();
        let preview = decode_desktop_image_bytes(pose.png).unwrap();
        assert_eq!(
            preview.size,
            [expected.width() as usize, expected.height() as usize]
        );
        assert!(decode_desktop_image_bytes(b"not an image").is_err());
    }

    #[test]
    fn frame_animation_results_require_an_owned_path_and_sha256() {
        let sha = "a".repeat(64);
        let result = json!({"kind":"image", "mimeType":"image/jpeg", "name":"capture.jpg",
            "projectId":"project-a", "storageRef":"C:/LocalAppData/TrackContent/Desktop/capture.jpg",
            "sha256":sha, "metadata":{"sourceTimestamp":1.25}});
        let artifact = frame_animation_artifact_record("project-a", &result).unwrap();
        assert_eq!(artifact.project_id, "project-a");
        assert_eq!(artifact.tool_id, "frame-animation");
        assert_eq!(artifact.sha256, sha);
        assert!(frame_animation_artifact_record("project-b", &result).is_err());
        let mut missing_hash = result.clone();
        missing_hash.as_object_mut().unwrap().remove("sha256");
        assert!(frame_animation_artifact_record("project-a", &missing_hash).is_err());
    }

    #[test]
    fn artifact_opening_is_limited_to_existing_files_inside_desktop_data() {
        let root =
            std::env::temp_dir().join(format!("track-content-artifact-{}", uuid::Uuid::new_v4()));
        let desktop = root.join("TrackContent").join("Desktop");
        fs::create_dir_all(&desktop).unwrap();
        let inside = desktop.join("result.json");
        let outside = root.join("outside.json");
        fs::write(&inside, "{}\n").unwrap();
        fs::write(&outside, "{}\n").unwrap();

        assert_eq!(
            validate_desktop_artifact_path(&desktop, inside.to_str().unwrap()).unwrap(),
            inside.canonicalize().unwrap()
        );
        assert!(validate_desktop_artifact_path(&desktop, outside.to_str().unwrap()).is_err());
        assert!(
            validate_desktop_artifact_path(
                &desktop,
                desktop.join("missing.json").to_str().unwrap()
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn voice_signature_binds_project_voice_language_profile_and_settings() {
        let audition = json!({
            "voiceId": "fr-FR-VivienneMultilingualNeural",
            "language": "fr",
            "profile": "natural",
            "settings": {"rate":2,"pitch":0,"volume":0,"bass":0,"presence":0,"brilliance":0}
        });
        let signature = voice_tts_signature("project-a", &audition).unwrap();
        assert_eq!(
            voice_tts_signature("project-a", &audition).as_deref(),
            Some(signature.as_str())
        );
        assert_ne!(
            voice_tts_signature("project-b", &audition).as_deref(),
            Some(signature.as_str())
        );
        let changed_voice = json!({"voiceId":"fr-FR-RemyMultilingualNeural","language":"fr","profile":"natural","settings":audition["settings"]});
        assert_ne!(
            voice_tts_signature("project-a", &changed_voice).as_deref(),
            Some(signature.as_str())
        );
        let changed_settings = json!({"voiceId":"fr-FR-VivienneMultilingualNeural","language":"fr","profile":"natural","settings":{"rate":4}});
        assert_ne!(
            voice_tts_signature("project-a", &changed_settings).as_deref(),
            Some(signature.as_str())
        );
    }
}

fn audacity_approval_matches_variant(
    selected_variant: &str,
    approved_variant: &str,
    audio_approved: bool,
    variant_ready: bool,
) -> bool {
    audio_approved
        && variant_ready
        && !selected_variant.is_empty()
        && selected_variant == approved_variant
}

fn audacity_approval_values(
    run: Option<&Value>,
    receipt_variant: &str,
    receipt_audio_approved: bool,
) -> (String, bool) {
    if let Some(approval) = run.and_then(|run| run.get("approval")) {
        return (
            approval
                .get("variantProfile")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            approval.get("audioApproved").and_then(Value::as_bool) == Some(true),
        );
    }

    (receipt_variant.to_owned(), receipt_audio_approved)
}

#[cfg(test)]
mod desktop_mode_tests {
    use super::{Screen, TrackContentApp};

    #[test]
    fn native_mode_returns_to_the_last_native_screen_and_rejects_other_surfaces() {
        assert!(TrackContentApp::is_native_mode_screen(Screen::Projects));
        assert!(!TrackContentApp::is_native_mode_screen(Screen::Tools));
        assert!(!TrackContentApp::is_native_mode_screen(Screen::Sites));
        assert!(TrackContentApp::native_mode_destination(Screen::Projects) == Screen::Projects);
        assert!(TrackContentApp::native_mode_destination(Screen::Tools) == Screen::Home);
        assert!(TrackContentApp::native_mode_destination(Screen::Sites) == Screen::Home);
    }
}

#[cfg(test)]
mod tools_status_panel_tests {
    use super::TrackContentApp;

    #[test]
    fn re_showing_tools_status_opens_the_common_panel() {
        let mut app = TrackContentApp::new();
        app.shell.layout_preferences = crate::layout::LayoutPreferences::default();
        app.workspaces.panel = crate::work_panel::Workspace::default();
        assert!(!app.shell.layout_preferences.panel_visible);
        assert!(app.workspaces.tools_web_workspace.header_visible());

        app.toggle_tools_status_panel();
        assert!(!app.workspaces.tools_web_workspace.header_visible());
        assert!(!app.shell.layout_preferences.panel_visible);

        app.toggle_tools_status_panel();
        assert!(app.workspaces.tools_web_workspace.header_visible());
        assert!(app.shell.layout_preferences.panel_visible);

        app.toggle_tools_status_panel();
        assert!(!app.workspaces.tools_web_workspace.header_visible());
        assert!(app.shell.layout_preferences.panel_visible);
    }
}

fn format_timestamp(timestamp_ms: i64) -> String {
    if timestamp_ms <= 0 {
        return "date inconnue".to_owned();
    }
    let seconds = timestamp_ms / 1_000;
    let days = seconds / 86_400;
    let day_seconds = seconds % 86_400;
    let hour = day_seconds / 3_600;
    let minute = day_seconds % 3_600 / 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

fn format_duration(duration_ms: u64) -> String {
    if duration_ms < 1_000 {
        format!("{duration_ms} ms")
    } else {
        format!("{:.2} s", duration_ms as f64 / 1_000.0)
    }
}

#[cfg(test)]
mod timestamp_tests {
    use super::*;

    #[test]
    fn parses_runner_iso_timestamps_to_epoch_milliseconds() {
        assert_eq!(
            parse_run_timestamp_ms(&json!("1970-01-01T00:00:00.000Z")),
            Some(0)
        );
        assert_eq!(
            parse_run_timestamp_ms(&json!("1970-01-01T00:00:01.005Z")),
            Some(1_005)
        );
        assert_eq!(
            parse_run_timestamp_ms(&json!("2024-02-29T12:34:56.789Z")),
            Some(1_709_210_096_789)
        );
        assert_eq!(parse_run_timestamp_ms(&json!("invalid")), None);
    }
}

#[cfg(test)]
mod audacity_variant_approval_tests {
    use super::{audacity_approval_matches_variant, audacity_approval_values};

    #[test]
    fn capcut_approval_requires_the_exact_persisted_ready_variant() {
        assert!(audacity_approval_matches_variant(
            "claire", "claire", true, true
        ));
        assert!(!audacity_approval_matches_variant(
            "naturelle",
            "claire",
            true,
            true
        ));
        assert!(!audacity_approval_matches_variant("claire", "", true, true));
        assert!(!audacity_approval_matches_variant("", "claire", true, true));
        assert!(!audacity_approval_matches_variant(
            "claire", "claire", true, false
        ));
        assert!(!audacity_approval_matches_variant(
            "claire", "claire", false, true
        ));
    }

    #[test]
    fn public_run_approval_is_authoritative_and_legacy_receipts_only_fill_missing_data() {
        let public_approval = serde_json::json!({
            "approval": {
                "variantProfile": "claire",
                "audioApproved": true,
                "transcriptionApproved": false
            }
        });
        assert_eq!(
            audacity_approval_values(Some(&public_approval), "naturelle", true),
            ("claire".to_owned(), true),
        );

        let mismatched_public_approval = serde_json::json!({
            "approval": {
                "variantProfile": "naturelle",
                "audioApproved": true
            }
        });
        let (variant, approved) =
            audacity_approval_values(Some(&mismatched_public_approval), "claire", true);
        assert_eq!(variant, "naturelle");
        assert!(approved);
        assert!(!audacity_approval_matches_variant(
            "claire", &variant, approved, true
        ));

        let explicit_empty_approval = serde_json::json!({ "approval": null });
        assert_eq!(
            audacity_approval_values(Some(&explicit_empty_approval), "claire", true),
            (String::new(), false),
            "une approbation publique explicitement vide ne doit pas réactiver un ancien reçu local",
        );
        assert_eq!(
            audacity_approval_values(Some(&serde_json::json!({})), "claire", true),
            ("claire".to_owned(), true),
            "les snapshots historiques sans champ approval gardent le repli sur le reçu Desktop",
        );
    }
}

#[cfg(test)]
mod speech_action_input_tests {
    use super::*;

    #[test]
    fn prepared_speech_request_survives_frames_and_expires_on_project_revision_change() {
        let mut app = TrackContentApp::new();
        app.shell.project_id = "speech-fixture".to_owned();
        app.project_catalog.projects.clear();
        app.project_catalog.projects.push(NativeProjectSummary {
            project_id: app.shell.project_id.clone(),
            title: "Speech fixture".to_owned(),
            current_revision: 1,
            source: "fixture".to_owned(),
            draft_id: Some("draft-fixture".to_owned()),
            capcut_title: Some("Speech fixture".to_owned()),
        });
        app.sync_speech_script_inputs();
        app.shell.module_action_id = "speech.separate-copy".to_owned();
        app.scripts.selected_id = app.shell.module_action_id.clone();
        app.speech.action_request_sha256 = "a".repeat(64);
        app.scripts.inputs.insert(
            "reviewRequestPath".to_owned(),
            "fixture-review.json".to_owned(),
        );
        app.scripts
            .inputs
            .insert("reviewRequestSha256".to_owned(), "a".repeat(64));
        app.scripts.plan = Some(json!({"fixture":true}));
        app.scripts.write_confirmed = true;
        app.sync_speech_script_inputs();
        app.sync_speech_script_inputs();
        assert_eq!(
            app.scripts
                .inputs
                .get("reviewRequestPath")
                .map(String::as_str),
            Some("fixture-review.json")
        );
        assert_eq!(
            app.scripts.inputs.get("reviewRequestSha256"),
            Some(&"a".repeat(64))
        );
        assert!(app.scripts.plan.is_some());
        app.project_catalog.projects[0].current_revision = 2;
        app.sync_speech_script_inputs();
        assert!(!app.scripts.inputs.contains_key("reviewRequestPath"));
        assert!(!app.scripts.inputs.contains_key("reviewRequestSha256"));
        assert!(app.scripts.plan.is_none());
        assert!(app.speech.action_request_sha256.is_empty());
        assert!(app.shell.module_action_id.is_empty());
    }
}

#[cfg(test)]
mod speech_preview_path_tests {
    use super::*;

    #[test]
    fn preview_files_must_be_uuid_named_and_scoped_to_the_active_project_cache() {
        let project_id = "speech-preview-fixture";
        let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()))[..24].to_owned();
        let desktop_root = std::env::temp_dir().join("TrackContent").join("Desktop");
        let preview = desktop_root
            .join("artifacts")
            .join("speech-preview")
            .join(&project_key);
        assert!(is_speech_preview_storage_path(
            &preview.join("speech-frame-123e4567-e89b-12d3-a456-426614174000.jpg"),
            project_id,
        ));
        assert!(!is_speech_preview_storage_path(
            &preview.join("speech-frame-123e4567-e89b-12d3-a456-426614174000.jpg"),
            "another-project",
        ));
        assert!(!is_speech_preview_storage_path(
            &preview.join("speech-frame-not-a-uuid.jpg"),
            project_id,
        ));
        assert!(!is_speech_preview_storage_path(
            &desktop_root
                .join("artifacts")
                .join("other-project")
                .join("frame.jpg"),
            project_id,
        ));
    }
}

struct MotionTemplateImportedAsset {
    asset_id: String,
    name: String,
    width: u32,
    height: u32,
}

fn copy_motion_template_asset(
    source: &std::path::Path,
    project_id: &str,
    kind: &str,
) -> Result<MotionTemplateImportedAsset, String> {
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mime_type = match (kind, extension.as_str()) {
        ("image", "png") => "image/png",
        ("image", "jpg" | "jpeg") => "image/jpeg",
        ("image", "webp") => "image/webp",
        ("video", "mp4") => "video/mp4",
        ("video", "webm") => "video/webm",
        ("audio", "mp3") => "audio/mpeg",
        ("audio", "wav") => "audio/wav",
        ("audio", "m4a") => "audio/x-m4a",
        ("audio", "ogg") => "audio/ogg",
        ("audio", "aac") => "audio/aac",
        _ => {
            return Err(format!(
                "Extension .{extension} non prise en charge comme média Motion {kind}."
            ));
        }
    };
    let source = source
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre le média source : {error}"))?;
    let source_info = std::fs::metadata(&source)
        .map_err(|error| format!("Impossible de lire les métadonnées du média : {error}"))?;
    if !source_info.is_file() || source_info.len() == 0 || source_info.len() > 10 * 1024 * 1024 {
        return Err(
            "Les médias Motion doivent être des fichiers ordinaires non vides de 10 Mio au plus."
                .to_owned(),
        );
    }
    let (width, height) = if kind == "image" {
        let dimensions = image::image_dimensions(&source)
            .map_err(|error| format!("L’image Motion ne peut pas être décodée : {error}"))?;
        if dimensions.0 == 0 || dimensions.1 == 0 || dimensions.0 > 16_384 || dimensions.1 > 16_384
        {
            return Err("Dimensions d’image Motion non prises en charge.".to_owned());
        }
        dimensions
    } else {
        (0, 0)
    };
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    std::fs::create_dir_all(&desktop_root)
        .map_err(|error| format!("Impossible de préparer la bibliothèque Desktop : {error}"))?;
    let media_root = desktop_root.join("motion-media");
    std::fs::create_dir_all(&media_root)
        .map_err(|error| format!("Impossible de préparer les médias Motion : {error}"))?;
    let root_canonical = desktop_root
        .canonicalize()
        .map_err(|error| format!("Bibliothèque Desktop inaccessible : {error}"))?;
    let media_canonical = media_root
        .canonicalize()
        .map_err(|error| format!("Bibliothèque de médias Motion inaccessible : {error}"))?;
    if !media_canonical.starts_with(&root_canonical) {
        return Err("La bibliothèque de médias Motion se trouve hors de Desktop.".to_owned());
    }
    let asset_id = format!("media-{}", uuid::Uuid::new_v4().simple());
    let data_path = media_canonical.join(format!("{asset_id}.bin"));
    let metadata_path = media_canonical.join(format!("{asset_id}.json"));
    let data_temp = media_canonical.join(format!(".{asset_id}.bin.part"));
    let metadata_temp = media_canonical.join(format!(".{asset_id}.json.part"));
    let mut data_temp_created = false;
    let result = (|| -> Result<String, String> {
        let mut input = std::fs::File::open(&source)
            .map_err(|error| format!("Impossible d’ouvrir le média : {error}"))?;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&data_temp)
            .map_err(|error| format!("Impossible de créer le média Desktop : {error}"))?;
        data_temp_created = true;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 1024 * 1024];
        loop {
            let read = input
                .read(&mut buffer)
                .map_err(|error| format!("Lecture du média échouée : {error}"))?;
            if read == 0 {
                break;
            }
            output
                .write_all(&buffer[..read])
                .map_err(|error| format!("Écriture du média échouée : {error}"))?;
            hash.update(&buffer[..read]);
        }
        output
            .sync_all()
            .map_err(|error| format!("Finalisation du média échouée : {error}"))?;
        Ok(format!("{:x}", hash.finalize()))
    })();
    let digest = match result {
        Ok(digest) => digest,
        Err(error) => {
            if !data_temp_created {
                return Err(error);
            }
            return Err(preserve_primary_with_cleanup(
                &error,
                &data_temp,
                "nettoyage du média temporaire",
                |path| std::fs::remove_file(path),
            ));
        }
    };
    let original_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("media");
    let safe_name: String = original_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let metadata = json!({
        "assetId": asset_id, "projectIdHash": format!("{:x}", Sha256::digest(project_id.as_bytes()))[..32].to_owned(),
        "fileName": safe_name, "mimeType": mime_type, "width": width, "height": height,
        "sha256": digest, "sizeBytes": source_info.len(),
        "createdAt": format!("unix-ms:{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis())
    });
    let metadata_bytes = match serde_json::to_vec(&metadata) {
        Ok(bytes) => bytes,
        Err(error) => {
            let primary = format!("Métadonnées du média invalides : {error}");
            return Err(preserve_primary_with_cleanup(
                &primary,
                &data_temp,
                "nettoyage du média temporaire",
                |path| std::fs::remove_file(path),
            ));
        }
    };
    let mut metadata_file = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&metadata_temp)
    {
        Ok(file) => file,
        Err(error) => {
            let primary = format!("Impossible de créer les métadonnées du média : {error}");
            return Err(preserve_primary_with_cleanup(
                &primary,
                &data_temp,
                "nettoyage du média temporaire",
                |path| std::fs::remove_file(path),
            ));
        }
    };
    if let Err(error) = metadata_file
        .write_all(&metadata_bytes)
        .and_then(|_| metadata_file.sync_all())
    {
        drop(metadata_file);
        let primary = format!("Impossible d’écrire les métadonnées du média : {error}");
        let diagnostic = preserve_primary_with_cleanup(
            &primary,
            &data_temp,
            "nettoyage du média temporaire",
            |path| std::fs::remove_file(path),
        );
        return Err(preserve_primary_with_cleanup(
            &diagnostic,
            &metadata_temp,
            "nettoyage des métadonnées temporaires",
            |path| std::fs::remove_file(path),
        ));
    }
    publish_motion_asset_pair_with(
        &data_temp,
        &data_path,
        &metadata_temp,
        &metadata_path,
        |source, destination| std::fs::rename(source, destination),
        |path| std::fs::remove_file(path),
    )?;
    Ok(MotionTemplateImportedAsset {
        asset_id,
        name: original_name.to_owned(),
        width,
        height,
    })
}

fn preserve_primary_with_cleanup(
    primary: &str,
    path: &Path,
    cleanup_label: &str,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> String {
    match remove(path) {
        Ok(()) => primary.to_owned(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => primary.to_owned(),
        Err(error) => format!(
            "{primary}; {cleanup_label} de {} impossible : {error}",
            path.display()
        ),
    }
}

fn publish_motion_asset_pair_with(
    data_temporary: &Path,
    data_path: &Path,
    metadata_temporary: &Path,
    metadata_path: &Path,
    mut rename: impl FnMut(&Path, &Path) -> std::io::Result<()>,
    remove: impl FnMut(&Path) -> std::io::Result<()>,
) -> Result<(), String> {
    let mut remove = remove;
    if let Err(error) = rename(data_temporary, data_path) {
        let primary = format!("Impossible de publier le média Desktop : {error}");
        let diagnostic = preserve_primary_with_cleanup(
            &primary,
            data_temporary,
            "nettoyage du média temporaire",
            |path| remove(path),
        );
        return Err(preserve_primary_with_cleanup(
            &diagnostic,
            metadata_temporary,
            "nettoyage des métadonnées temporaires",
            |path| remove(path),
        ));
    }
    if let Err(error) = rename(metadata_temporary, metadata_path) {
        let primary = format!("Impossible de publier les métadonnées du média : {error}");
        let diagnostic = preserve_primary_with_cleanup(
            &primary,
            data_path,
            "annulation de la publication du média",
            |path| remove(path),
        );
        let diagnostic = preserve_primary_with_cleanup(
            &diagnostic,
            data_temporary,
            "nettoyage du média temporaire",
            |path| remove(path),
        );
        return Err(preserve_primary_with_cleanup(
            &diagnostic,
            metadata_temporary,
            "nettoyage des métadonnées temporaires",
            |path| remove(path),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod motion_template_asset_publication_tests {
    use super::publish_motion_asset_pair_with;
    use std::path::Path;

    #[test]
    fn metadata_publication_failure_reports_failed_rollback_and_temporary_cleanup() {
        let data_temporary = Path::new(".media.bin.part");
        let data_path = Path::new("media.bin");
        let metadata_temporary = Path::new(".media.json.part");
        let metadata_path = Path::new("media.json");
        let mut rename_calls = 0;
        let mut remove_paths = Vec::new();

        let error = publish_motion_asset_pair_with(
            data_temporary,
            data_path,
            metadata_temporary,
            metadata_path,
            |source, destination| {
                rename_calls += 1;
                if rename_calls == 1 {
                    assert_eq!(source, data_temporary);
                    assert_eq!(destination, data_path);
                    Ok(())
                } else {
                    assert_eq!(source, metadata_temporary);
                    assert_eq!(destination, metadata_path);
                    Err(std::io::Error::other("metadata publication failed"))
                }
            },
            |path| {
                remove_paths.push(path.to_owned());
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    if path == data_path {
                        "asset rollback failed"
                    } else {
                        "temporary cleanup failed"
                    },
                ))
            },
        )
        .unwrap_err();

        assert_eq!(rename_calls, 2);
        assert_eq!(
            remove_paths,
            vec![
                data_path.to_owned(),
                data_temporary.to_owned(),
                metadata_temporary.to_owned()
            ]
        );
        assert!(error.contains("metadata publication failed"));
        assert!(error.contains("media.bin"));
        assert!(error.contains("asset rollback failed"));
        assert!(error.contains(".media.bin.part"));
        assert!(error.contains(".media.json.part"));
        assert!(error.contains("temporary cleanup failed"));
    }
}

fn copy_motion_asset(
    source: &std::path::Path,
    project_id: &str,
    kind: &str,
) -> Result<crate::motion::MotionAssetRef, String> {
    let allowed = match kind {
        "image" => ["png", "jpg", "jpeg", "webp"].as_slice(),
        "video" => ["mp4", "mov", "webm"].as_slice(),
        _ => ["mp3", "wav", "m4a", "flac"].as_slice(),
    };
    let extension = source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_lowercase();
    if !allowed.contains(&extension.as_str()) {
        return Err(format!(
            "Extension .{extension} non prise en charge comme média Motion {kind}."
        ));
    }
    let source = source
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre le média Motion source : {error}"))?;
    let metadata = std::fs::metadata(&source)
        .map_err(|error| format!("Impossible de lire les métadonnées du média : {error}"))?;
    if !metadata.is_file() {
        return Err("Le média Motion sélectionné n’est pas un fichier.".to_owned());
    }
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
    let target_dir = desktop_root.join("motion-media").join(&project_hash[..16]);
    std::fs::create_dir_all(&target_dir)
        .map_err(|error| format!("Impossible de préparer les médias Motion Desktop : {error}"))?;
    let original_name = source
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("media");
    let safe_name: String = original_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let temporary = target_dir.join(format!(".import-{}.part", uuid::Uuid::new_v4().simple()));
    let mut temporary_created = false;
    let copy_result = (|| -> Result<String, String> {
        let mut input = std::fs::File::open(&source)
            .map_err(|error| format!("Impossible d’ouvrir le média : {error}"))?;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| format!("Impossible de créer la copie Desktop : {error}"))?;
        temporary_created = true;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            let read = input
                .read(&mut buffer)
                .map_err(|error| format!("Erreur de lecture du média source : {error}"))?;
            if read == 0 {
                break;
            }
            output
                .write_all(&buffer[..read])
                .map_err(|error| format!("Erreur d’écriture du média Desktop : {error}"))?;
            hasher.update(&buffer[..read]);
        }
        output
            .sync_all()
            .map_err(|error| format!("Impossible de finaliser la copie du média : {error}"))?;
        Ok(format!("{:x}", hasher.finalize()))
    })();
    let digest = match copy_result {
        Ok(digest) => digest,
        Err(error) => {
            if !temporary_created {
                return Err(error);
            }
            return Err(preserve_primary_with_cleanup(
                &error,
                &temporary,
                "nettoyage du média temporaire",
                |path| std::fs::remove_file(path),
            ));
        }
    };
    let file_name = format!("{}-{}", &digest[..16], safe_name);
    let target = target_dir.join(&file_name);
    if target.exists() {
        let current = match std::fs::read(&target) {
            Ok(current) => current,
            Err(error) => {
                let primary = format!("Impossible de vérifier la copie existante : {error}");
                return Err(preserve_primary_with_cleanup(
                    &primary,
                    &temporary,
                    "nettoyage du média temporaire",
                    |path| std::fs::remove_file(path),
                ));
            }
        };
        if format!("{:x}", Sha256::digest(&current)) != digest {
            let primary = "Collision d’empreinte dans les médias Motion Desktop; la copie existante a été conservée.";
            return Err(preserve_primary_with_cleanup(
                primary,
                &temporary,
                "nettoyage du média temporaire",
                |path| std::fs::remove_file(path),
            ));
        }
        std::fs::remove_file(&temporary)
            .or_else(|error| {
                if error.kind() == std::io::ErrorKind::NotFound {
                    Ok(())
                } else {
                    Err(error)
                }
            })
            .map_err(|error| {
                format!(
                    "Le média Motion existant est vérifié, mais la copie temporaire {} n’a pas pu être supprimée : {error}",
                    temporary.display()
                )
            })?;
    } else if let Err(error) = std::fs::rename(&temporary, &target) {
        let primary = format!("Impossible de finaliser la copie du média Motion : {error}");
        return Err(preserve_primary_with_cleanup(
            &primary,
            &temporary,
            "nettoyage du média temporaire",
            |path| std::fs::remove_file(path),
        ));
    }
    let relative = target
        .strip_prefix(&desktop_root)
        .map_err(|_| "La copie Motion sort du dossier de données Desktop.".to_owned())?;
    Ok(crate::motion::MotionAssetRef {
        storage_ref: relative.to_string_lossy().replace('\\', "/"),
        name: original_name.to_owned(),
        sha256: digest,
        size_bytes: metadata.len(),
    })
}

fn paint_motion_preview(
    ui: &mut egui::Ui,
    sequence: &crate::motion::MotionSequence,
    draft: &crate::motion::MotionSceneDraft,
    format: &str,
    progress: f32,
) {
    let stage_width = ui.available_width().max(1.0);
    let stage_height = (stage_width * 0.34).clamp(260.0, 300.0);
    let (stage_rect, _) =
        ui.allocate_exact_size(egui::vec2(stage_width, stage_height), egui::Sense::hover());
    let stage_painter = ui.painter_at(stage_rect);
    stage_painter.rect_filled(stage_rect, 8.0, ui.visuals().faint_bg_color);
    let aspect_ratio = match format {
        "16:9" => 16.0 / 9.0,
        "1:1" => 1.0,
        _ => 9.0 / 16.0,
    };
    let bounds = stage_rect.shrink(10.0);
    let frame_height = bounds.height().min(bounds.width() / aspect_ratio);
    let frame_width = frame_height * aspect_ratio;
    let rect =
        egui::Rect::from_center_size(stage_rect.center(), egui::vec2(frame_width, frame_height));
    stage_painter.rect_stroke(
        rect,
        egui::CornerRadius::same(6),
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let painter = ui.painter_at(rect);
    let background =
        parse_hex_color(&draft.background_color).unwrap_or(egui::Color32::from_rgb(8, 10, 18));
    if draft.background_mode == "transparent" || draft.transparent {
        let tile = 16.0;
        for row in 0..((rect.height() / tile).ceil() as usize) {
            for column in 0..((rect.width() / tile).ceil() as usize) {
                let color = if (row + column) % 2 == 0 {
                    egui::Color32::from_gray(54)
                } else {
                    egui::Color32::from_gray(34)
                };
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(column as f32 * tile, row as f32 * tile),
                        egui::vec2(tile, tile),
                    ),
                    0.0,
                    color,
                );
            }
        }
    } else {
        painter.rect_filled(rect, 8.0, background);
        let glow_a = parse_hex_color(&draft.accent_color)
            .unwrap_or(egui::Color32::LIGHT_BLUE)
            .gamma_multiply(0.16);
        let glow_b = parse_hex_color(&draft.secondary_color)
            .unwrap_or(crate::ui_theme::success(ui))
            .gamma_multiply(0.12);
        painter.circle_filled(
            rect.min + egui::vec2(rect.width() * 0.25, rect.height() * 0.72),
            rect.width() * 0.22,
            glow_a,
        );
        painter.circle_filled(
            rect.min + egui::vec2(rect.width() * 0.78, rect.height() * 0.28),
            rect.width() * 0.26,
            glow_b,
        );
    }
    let accent =
        parse_hex_color(&draft.accent_color).unwrap_or(egui::Color32::from_rgb(255, 56, 92));
    let secondary = parse_hex_color(&draft.secondary_color).unwrap_or(egui::Color32::LIGHT_BLUE);
    let eased = match draft.animation_mode.as_str() {
        "snappy" => (progress * 1.7).min(1.0),
        "spring" => (progress * 1.2).min(1.0),
        _ => progress,
    };
    let alpha = (0.35 + progress * 1.2).min(1.0);
    let headline = draft
        .values
        .get("headline")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or(&sequence.title);
    let default_eyebrow = sequence.family.to_uppercase();
    let eyebrow = draft
        .values
        .get("eyebrow")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or(&default_eyebrow);
    let support = draft
        .values
        .get("support")
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or(&sequence.description);
    let center = rect.center() + egui::vec2(0.0, (1.0 - eased) * 10.0);
    painter.text(
        center - egui::vec2(0.0, rect.height() * 0.18),
        egui::Align2::CENTER_CENTER,
        eyebrow,
        egui::FontId::proportional(rect.height() * 0.055),
        accent.gamma_multiply(alpha),
    );
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        headline.chars().take(36).collect::<String>(),
        egui::FontId::new(
            rect.height() * (0.145 + (draft.style_variant as f32 - 1.0) * 0.005),
            egui::FontFamily::Proportional,
        ),
        egui::Color32::WHITE.gamma_multiply(alpha),
    );
    painter.text(
        center + egui::vec2(0.0, rect.height() * 0.15),
        egui::Align2::CENTER_CENTER,
        support.chars().take(68).collect::<String>(),
        egui::FontId::proportional(rect.height() * 0.05),
        egui::Color32::from_rgb(182, 187, 201).gamma_multiply(alpha),
    );
    let radius = rect.height() * 0.28;
    let steps = 48;
    let points = (0..=(steps as f32 * progress.clamp(0.0, 1.0)) as usize)
        .map(|index| {
            let angle =
                -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * index as f32 / steps as f32;
            rect.center() + egui::vec2(angle.cos() * radius, angle.sin() * radius)
        })
        .collect::<Vec<_>>();
    if points.len() > 1 {
        painter.add(egui::epaint::PathShape::line(
            points,
            egui::Stroke::new(2.5, secondary),
        ));
    }
    painter.text(
        rect.right_bottom() - egui::vec2(10.0, 8.0),
        egui::Align2::RIGHT_BOTTOM,
        format!("{} · style {}/6", sequence.key, draft.style_variant),
        egui::FontId::proportional(11.0),
        egui::Color32::GRAY,
    );
}

impl Drop for TrackContentApp {
    fn drop(&mut self) {
        #[cfg(windows)]
        self.workspaces.hyperframes_studio.stop_owned_previews();
        if let Err(error) = self.artifacts.audio_player.close() {
            eprintln!("Échec de fermeture de l’aperçu audio Desktop : {error}");
        }
        if let Some(path) = self.artifacts.audio_preview_wav_path.take() {
            let _ = std::fs::remove_file(path);
        }
        self.close_voice_comparison();
        if let Some(error) = &self.voice.comparison_error {
            eprintln!("Échec de fermeture des lecteurs vocaux Desktop : {error}");
        }
        self.close_audacity_comparison();
        if let Some(error) = self.audacity_comparison_error() {
            eprintln!("Échec de fermeture des lecteurs Audacity Desktop : {error}");
        }
    }
}

impl eframe::App for TrackContentApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.inject_agent_input(ctx, raw);
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.advance_studio_render(ctx);
        self.receive_agent_snapshot(ctx);
        self.poll_agent_runtime(ctx);
        self.shell.ui_appearance.apply(ctx);
        crate::ui_theme::configure(ctx, self.shell.ui_density);
        if self.shell.screen == Screen::EditingStudio {
            editing_studio_creative_system_ui::update_creative_proposal_state(
                ctx,
                &mut self.workspaces.editing_studio,
                &mut self.workspaces.editing_studio_ui,
            );
        }
        let screen_at_update_start = self.shell.screen;
        let tools_surface_at_update_start = self.tools_surface_active();
        let mut tools_departure_authorized = false;
        if let Some(ready) = self
            .workspaces
            .tools_web_workspace
            .take_surface_change_result()
        {
            if let Some(destination) = self.workspaces.pending_screen_after_tools.take() {
                let pending_browser_surface =
                    self.workspaces.pending_browser_surface_after_tools.take();
                if ready {
                    if let Some(index) = self.workspaces.pending_close_tab_after_tools.take() {
                        self.workspaces.pending_tab_after_tools = None;
                        self.close_tab_now(index);
                    } else if let Some(index) = self.workspaces.pending_tab_after_tools.take() {
                        if self.shell.open_tabs[index].screen == Screen::Browser {
                            if let Some(surface) = pending_browser_surface {
                                self.shell.open_tabs[index].browser_surface = surface;
                            }
                        }
                        self.activate_tab(index);
                    } else {
                        let target = pending_browser_surface
                            .map(WorkspaceTab::browser)
                            .unwrap_or_else(|| WorkspaceTab::for_screen(destination));
                        self.open_or_focus_tab(target);
                    }
                    if let Some(tab) = self.workspaces.panel.pending_tab.take() {
                        self.workspaces.panel.activate(tab);
                    }
                    tools_departure_authorized = true;
                } else {
                    self.restore_tools_surface(screen_at_update_start);
                    self.workspaces.panel.pending_tab = None;
                    self.workspaces.pending_tab_after_tools = None;
                    self.workspaces.pending_close_tab_after_tools = None;
                }
            }
        }
        if self.tools_surface_active()
            && self.workspaces.panel.active_tab == RightPanelTab::Browser
            && self.workspaces.panel.pending_tab != Some(RightPanelTab::Browser)
        {
            self.select_fallback_right_panel_tab();
        }
        if Self::is_native_mode_screen(self.shell.screen) {
            self.shell.last_native_screen = self.shell.screen;
        }
        if ctx.input(|input| input.viewport().close_requested())
            && !self
                .workspaces
                .tools_web_workspace
                .request_safe_close(&mut self.workspaces.webview_host)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.workspaces.tools_web_workspace.take_close_ready() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.workspaces.tools_web_workspace.needs_polling()
            || self.workspaces.pending_screen_after_tools.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.artifacts.video_preview_name.is_some()
            && self.artifacts.video_preview_project_id != self.shell.project_id
        {
            self.close_artifact_video_preview(ctx);
        }
        if self.artifacts.image_project != self.shell.project_id {
            self.artifacts.image_preview = None;
            self.artifacts.image_project.clear();
            self.artifacts.image_preview_artifact_id.clear();
            self.artifacts.image_preview_tool_id.clear();
        }
        self.poll_artifact_jobs(ctx);
        self.workspaces.panel.terminal.poll(ctx);
        self.workspaces.panel.utility_views.poll(ctx);
        self.poll_worker(ctx);
        self.poll_operations_refresh(ctx);
        self.poll_script_bridge();
        self.tick_project_registry_sync(ctx);
        self.poll_settings_io(ctx);
        self.poll_project_media_gallery(ctx);
        self.poll_voice_comparison(ctx);
        self.poll_audacity_comparison(ctx);
        self.poll_comparison_load(ctx);
        self.poll_comparison_file_dialog(ctx);
        self.poll_comparison_probe();
        self.poll_comparison_import();
        self.poll_comparison_io(ctx);
        self.poll_media_catalog_load(ctx);
        self.poll_dossier_import();
        if let Some(provider) = self
            .workspaces
            .sites_workspace
            .poll(ctx, &self.shell.project_id)
        {
            self.shell.screen = Screen::Sites;
            self.workspaces.sites_workspace.selected_provider = provider;
        }
        if let Some((project_id, operation_id)) =
            self.workspaces.sites_workspace.take_project_media_request()
        {
            self.open_project_media_gallery(&project_id, operation_id);
        }
        if self
            .workspaces
            .sites_workspace
            .take_project_selection_request()
        {
            #[cfg(windows)]
            {
                self.shell.project_panel_open = true;
                self.shell.project_panel_interaction = Default::default();
            }
            #[cfg(not(windows))]
            {
                self.shell.screen = Screen::Projects;
            }
        }
        self.tick_motion_preview(ctx);
        if let Some(project_id) = self.workspaces.sites_workspace.take_imported_project()
            && self.media.loaded_project_id == project_id
            && !self.media.dirty
        {
            self.media.loaded_project_id.clear();
        }
        if self.stickman.stickman_player.external_video_path.is_some()
            && self.stickman.stickman_player.playing
        {
            self.poll_stickman_player(ctx);
            ctx.request_repaint_after(Duration::from_millis(25));
        }
        if self.media_viewer.player.external_video_path.is_some()
            && self.media_viewer.player.playing
        {
            self.poll_media_viewer_player(ctx);
            ctx.request_repaint_after(Duration::from_millis(25));
        }
        if self.shell.selected_tool_id == "compilation" {
            self.poll_compilation_job(ctx);
        }
        let script_active = self
            .scripts
            .run
            .as_ref()
            .and_then(|run| run.get("status"))
            .and_then(Value::as_str)
            .is_some_and(|status| matches!(status, "queued" | "running"));
        if self.shell.worker_active
            || script_active
            || self.workspaces.comparison_tasks.probe_running.is_some()
            || self.workspaces.comparison_tasks.import_running.is_some()
            || self.dossier.import_busy
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if self.shell.screen == Screen::Home {
            ctx.request_repaint_after(Duration::from_secs(2));
        }
        self.sync_active_tab_from_screen();
        if !self.workspaces.panel.terminal.has_focus()
            && !ctx.wants_keyboard_input()
            && !self.shell.active_project_selector_popup_open
            && self.shell.screen != Screen::Browser
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::J))
        {
            self.toggle_work_panel_visibility(ctx);
        }
        #[cfg(windows)]
        {
            self.update_project_panel_responsive_state(ctx);
            tools_departure_authorized |= self.window_titlebar(ctx);
        }
        tools_departure_authorized |= self.top_toolbar(ctx);
        let pending_preview = self.workspaces.pending_studio_preview.is_some();
        let pending_full_render = self
            .workspaces
            .editing_studio
            .composition_render
            .has_pending_full_render();
        let render_status = self
            .workspaces
            .editing_studio
            .composition_render
            .status
            .clone();
        let render_active = self.workspaces.editing_studio.composition_render.running();
        let mut cancel_studio_render = false;
        if (self.shell.screen == Screen::EditingStudio || self.tools_surface_active())
            && (render_active || pending_preview)
        {
            egui::TopBottomPanel::top("studio-render-control")
                .frame(
                    egui::Frame::new()
                        .fill(ctx.style().visuals.panel_fill)
                        .inner_margin(egui::Margin::symmetric(12, 5)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            render_status
                                .as_ref()
                                .map(|status| status.message.as_str())
                                .unwrap_or("Préparation du preview Studio…"),
                        );
                        if render_status.as_ref().is_some_and(|status| status.running) {
                            ui.add(
                                egui::ProgressBar::new(
                                    render_status
                                        .as_ref()
                                        .map_or(0.0, |status| status.progress)
                                        .clamp(0.0, 1.0),
                                )
                                .desired_width(180.0)
                                .show_percentage(),
                            );
                        }
                        cancel_studio_render = ui.small_button("Annuler le rendu").clicked();
                    });
                });
        }
        if cancel_studio_render {
            if pending_preview || pending_full_render {
                self.cancel_deferred_studio_render(
                    "Le rendu a été annulé avant le démarrage du moteur.".into(),
                    ctx,
                );
            } else {
                self.workspaces.editing_studio.cancel_composition_render();
            }
        }
        let layout_save_error = self
            .shell
            .layout_feedback
            .as_ref()
            .and_then(|feedback| feedback.as_ref().err())
            .cloned();
        if let Some(message) = layout_save_error {
            let mut retry_layout_save = false;
            egui::TopBottomPanel::top("layout-save-warning")
                .frame(
                    egui::Frame::new()
                        .fill(if ctx.style().visuals.dark_mode {
                            egui::Color32::from_rgb(69, 10, 10)
                        } else {
                            egui::Color32::from_rgb(254, 242, 242)
                        })
                        .inner_margin(egui::Margin::symmetric(12, 5)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(crate::ui_theme::error(ui), message);
                        if ui.button("Enregistrer la disposition actuelle").clicked() {
                            retry_layout_save = true;
                        }
                    });
                });
            if retry_layout_save {
                self.mark_layout_preferences_dirty();
            }
        }
        if let Some(error) = self.project_catalog.registry_refresh_error.clone() {
            let mut retry_project_refresh = false;
            egui::TopBottomPanel::top("project-registry-refresh-warning")
                .frame(
                    egui::Frame::new()
                        .fill(if ctx.style().visuals.dark_mode {
                            egui::Color32::from_rgb(69, 10, 10)
                        } else {
                            egui::Color32::from_rgb(254, 242, 242)
                        })
                        .inner_margin(egui::Margin::symmetric(12, 5)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!(
                                "Relecture du registre projet échouée; les listes en cache restent visibles : {error}"
                            ),
                        );
                        if ui.button("Réessayer maintenant").clicked() {
                            retry_project_refresh = true;
                        }
                    });
                });
            if retry_project_refresh {
                self.refresh_projects();
            }
        }
        if self.workspaces.tools_web_workspace.needs_polling()
            || self.workspaces.pending_screen_after_tools.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.tools_surface_active()
            || (self.workspaces.panel.expanded
                && (!self.shell.layout_preferences.panel_visible
                    || !self.right_panel_has_content()))
        {
            self.workspaces.panel.expanded = false;
        }
        let effective_layout = self.effective_layout(ctx);
        tools_departure_authorized |= self.tab_bar(ctx);
        #[cfg(windows)]
        {
            tools_departure_authorized |= self.active_project_sidebar(ctx);
        }
        if !matches!(
            self.shell.screen,
            Screen::Tools | Screen::Browser | Screen::EditingStudio | Screen::HyperframesStudio
        ) {
            self.navigation_rail(ctx);
        }
        if !matches!(
            self.shell.screen,
            Screen::Tools | Screen::Browser | Screen::EditingStudio | Screen::HyperframesStudio
        ) && !self.tools_surface_active()
            && effective_layout.navigation_visible
        {
            if let Some(width) = self.sidebar(ctx, self.shell.layout_preferences.navigation_width) {
                if ctx.input(|input| input.pointer.button_down(egui::PointerButton::Primary)) {
                    self.shell.layout_preferences.navigation_width = width.clamp(220.0, 340.0);
                    self.mark_layout_preferences_dirty();
                }
            }
        }
        if self.artifacts.jobs.busy() || self.artifacts.job_status.is_some() {
            egui::TopBottomPanel::top("artifact-access-status").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.artifacts.jobs.busy() {
                        ctx.request_repaint_after(Duration::from_millis(100));
                        ui.spinner();
                        ui.label("Lecture ou copie du résultat en cours…");
                        if ui.button("Annuler").clicked() {
                            self.artifacts.jobs.cancel();
                            self.artifacts.job_status = Some(Ok("Annulation demandée.".into()));
                        }
                    } else if let Some(status) = &self.artifacts.job_status {
                        match status {
                            Ok(message) => {
                                ui.label(message);
                            }
                            Err(reason) => {
                                ui.colored_label(crate::ui_theme::error(ui), reason);
                            }
                        }
                        if ui.small_button("Fermer").clicked() {
                            self.artifacts.job_status = None;
                        }
                    }
                });
            });
        }
        if self.dossier.import_busy {
            egui::TopBottomPanel::top("dossier-import-status").show(ctx, |ui| {
                let control = self.dossier.import_control.clone();
                let mut cancel_requested = false;
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        self.dossier
                            .import_status
                            .as_deref()
                            .unwrap_or("Import des dossiers en arrière-plan…"),
                    );
                    if let Some(control) = &control {
                        let progress = control.progress();
                        if progress.total_bytes > 0 {
                            let fraction = (progress.completed_bytes as f32
                                / progress.total_bytes as f32)
                                .clamp(0.0, 1.0);
                            ui.add(
                                egui::ProgressBar::new(fraction)
                                    .desired_width(150.0)
                                    .show_percentage(),
                            );
                        }
                        if !progress.current_file.is_empty() {
                            let name = std::path::Path::new(&progress.current_file)
                                .file_name()
                                .and_then(|name| name.to_str())
                                .unwrap_or(&progress.current_file);
                            ui.small(format!("· {name}"));
                        }
                        if control.cancellation_requested() {
                            ui.small("Arrêt au prochain bloc vérifié…");
                        } else if ui.button("Annuler l’import").clicked() {
                            cancel_requested = true;
                        }
                    }
                });
                if cancel_requested {
                    if let Some(control) = control {
                        control.request_cancel();
                    }
                    self.dossier.import_status =
                        Some("Annulation demandée; le worker termine le bloc courant…".to_owned());
                }
            });
        }
        if self.shell.screen == Screen::Browser {
            self.workspaces.sites_workspace.browser_error_panel_ui(ctx);
        }
        let mut sites_browser_rect = None;
        let mut tools_browser_rect = None;
        let mut studio_player_rect = None;
        let mut hyperframes_browser_rect = None;
        let mut studio_project_picker_open = false;
        if self.shell.screen != Screen::Browser {
            if let Some(panel) = self.render_work_panel(ctx, &mut sites_browser_rect) {
                if let Some(width) = panel.resized_width {
                    if self.shell.screen == Screen::Sites {
                        self.shell.layout_preferences.set_sites_panel_width(width);
                    } else {
                        self.shell.layout_preferences.set_panel_width(width);
                    }
                    self.mark_layout_preferences_dirty();
                }
                if let Some(height) = panel.resized_height {
                    self.shell.layout_preferences.set_panel_height(height);
                    self.mark_layout_preferences_dirty();
                }
                if panel.open_history {
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::History));
                }
            }
        }
        let workspace_screen_before_render = self.shell.screen;
        if self.shell.screen == Screen::Browser || !self.workspaces.panel.expanded {
            let workspace_frame = match self.shell.screen {
                Screen::Browser => egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::ZERO),
                Screen::Tools => egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(16, 13)),
                Screen::EditingStudio => egui::Frame::new()
                    .fill(editing_studio_theme::STUDIO_CANVAS)
                    .inner_margin(8),
                _ => egui::Frame::central_panel(&ctx.style()),
            };
            egui::CentralPanel::default()
                .frame(workspace_frame)
                .show(ctx, |ui| match self.shell.screen {
                    Screen::Home => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.home_screen(ui));
                    }
                    Screen::Settings => self.settings_screen(ui),
                    Screen::Tools => {
                        tools_browser_rect = self
                            .workspaces
                            .tools_web_workspace
                            .ui(ui, &mut self.workspaces.webview_host);
                    }
                    Screen::Browser => {
                        (
                            sites_browser_rect,
                            tools_browser_rect,
                            hyperframes_browser_rect,
                        ) = self.browser_workspace_screen(ui, ctx);
                    }
                    Screen::EditingStudio => {
                        (studio_player_rect, studio_project_picker_open) =
                            self.editing_studio_screen(ui, ctx);
                    }
                    Screen::HyperframesStudio => {
                        hyperframes_browser_rect = self.workspaces.hyperframes_studio.ui(
                            ui,
                            &self.shell.project_id,
                            false,
                        );
                    }
                    Screen::Sites => {
                        self.workspaces
                            .sites_workspace
                            .ui(ui, &self.shell.project_id);
                        if self
                            .workspaces
                            .sites_workspace
                            .take_browser_screen_request()
                        {
                            // An explicit return to Browser wins over a stale Sites reroute.
                            let _ = self.workspaces.sites_workspace.take_sites_screen_request();
                            self.navigate_to_primary(Screen::Browser);
                        }
                    }
                    Screen::Projects => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.projects_screen(ui));
                    }
                    Screen::Production => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.production_screen(ui));
                    }
                    Screen::History => self.history_screen(ui),
                    Screen::Module => {
                        if self.shell.selected_tool_id == "scripts" {
                            self.module_screen(ui);
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt("module-screen-content")
                                .auto_shrink([false, false])
                                .show(ui, |ui| self.module_screen(ui));
                        }
                    }
                    Screen::Reference => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.reference_screen(ui));
                    }
                    Screen::Import => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.import_screen(ui));
                    }
                });
        }
        if self.workspaces.pending_screen_after_tools.is_none()
            && self.workspaces.sites_workspace.take_sites_screen_request()
            && self.shell.screen == workspace_screen_before_render
            && self.shell.screen != Screen::Sites
        {
            self.navigate_to_primary(Screen::Sites);
        }
        let desktop_root = crate::desktop_data::root().ok();
        let studio_active = self.shell.screen == Screen::EditingStudio;
        let workspace = &mut self.workspaces.editing_studio;
        let version = workspace.current_version().cloned();
        let template_preview_is_stale = self
            .workspaces
            .editing_studio_ui
            .text_motion_template_preview
            .as_ref()
            .is_some_and(|preview| {
                !studio_active
                    || self.workspaces.editing_studio_ui.view
                        != app_state::EditingStudioView::TextAudioWorkshop
                    || workspace.project_id != preview.project_id
                    || workspace.composition.edit_revision() != preview.source_edit_revision
                    || !workspace.composition.active.as_ref().is_some_and(|composition| {
                        composition.project_id == preview.project_id
                            && composition.composition_id == preview.composition_id
                            && composition.revision == preview.source_revision
                    })
            });
        if template_preview_is_stale {
            self.workspaces
                .editing_studio_ui
                .text_motion_template_preview = None;
            if self
                .workspaces
                .editing_studio_ui
                .creative_proposal_preview
                .is_none()
            {
                workspace.composition.proposal_preview_read_only = false;
                workspace.is_playing = false;
            }
        }
        #[cfg(feature = "gui-diagnostics")]
        let diagnostic_skip_composition_player = self.diagnostic_skip_composition_player;
        #[cfg(not(feature = "gui-diagnostics"))]
        let diagnostic_skip_composition_player = false;
        let editing_composition = studio_active
            && !self.workspaces.editing_studio_ui.design_board_open
            && !diagnostic_skip_composition_player
            && matches!(
                self.workspaces.editing_studio_ui.view,
                app_state::EditingStudioView::MontageVideo
                    | app_state::EditingStudioView::Timeline
                    | app_state::EditingStudioView::TextAudioWorkshop
            );
        workspace.composition_preview_active = editing_composition;
        let proposal_preview_composition = self
            .workspaces
            .editing_studio_ui
            .creative_proposal_preview
            .as_ref()
            .filter(|preview| {
                workspace.composition.proposal_preview_read_only
                    && workspace.project_id == preview.project_id
                    && workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| {
                            composition.project_id == preview.project_id
                                && composition.composition_id == preview.composition_id
                                && composition.revision == preview.playback_composition.revision
                        })
            })
            .map(|preview| &preview.playback_composition);
        let text_motion_template_preview_composition = self
            .workspaces
            .editing_studio_ui
            .text_motion_template_preview
            .as_ref()
            .filter(|preview| {
                workspace.composition.proposal_preview_read_only
                    && self.workspaces.editing_studio_ui.view
                        == app_state::EditingStudioView::TextAudioWorkshop
                    && workspace.project_id == preview.project_id
                    && workspace.composition.edit_revision() == preview.source_edit_revision
                    && workspace.composition.active.as_ref().is_some_and(|composition| {
                        composition.project_id == preview.project_id
                            && composition.composition_id == preview.composition_id
                            && composition.revision == preview.source_revision
                    })
            })
            .map(|preview| &preview.playback_composition);
        let media = if diagnostic_skip_composition_player
            || (studio_active
                && self.workspaces.editing_studio_ui.view
                    == app_state::EditingStudioView::ScriptVisuals)
        {
            None
        } else if editing_composition {
            text_motion_template_preview_composition
                .or(proposal_preview_composition)
                .or(workspace.composition.active.as_ref())
                .map(
                    |composition| crate::editing_studio::PlayerMedia::Composition {
                        composition,
                        edit_revision: workspace.composition.edit_revision(),
                        playhead_us: workspace.composition.playhead_us,
                        playing: workspace.is_playing,
                    },
                )
        } else {
            version
                .as_ref()
                .map(crate::editing_studio::PlayerMedia::Review)
        };
        workspace.player.sync(
            frame,
            studio_active,
            studio_project_picker_open,
            studio_player_rect,
            desktop_root.as_deref(),
            media,
        );
        if let Some(error) = workspace.player.error() {
            workspace.player_error = Some(error.to_owned());
        }
        if !studio_active || media.is_none() {
            // Clearing the media source invalidates pending player events, including pause.
            workspace.is_playing = false;
        }
        if studio_active && desktop_root.is_none() {
            workspace.player_error =
                Some("Le profil Desktop du Studio n’est pas accessible.".to_owned());
        }
        if studio_active {
            ctx.request_repaint_after(Duration::from_millis(if workspace.is_playing {
                33
            } else {
                500
            }));
        }
        if tools_surface_at_update_start && !self.tools_surface_active() {
            if tools_departure_authorized {
                // The pending destination was applied only after a positive Tools lifecycle receipt.
            } else if self.workspaces.pending_screen_after_tools.is_some() {
                self.restore_tools_surface(screen_at_update_start);
            } else if self
                .workspaces
                .tools_web_workspace
                .request_prepare_hide(&mut self.workspaces.webview_host)
            {
                // The departure is safe immediately when no Tools view exists.
            } else {
                self.workspaces.pending_screen_after_tools = Some(self.shell.screen);
                self.restore_tools_surface(screen_at_update_start);
            }
        }
        if self.workspaces.tools_web_workspace.needs_polling()
            || self.workspaces.pending_screen_after_tools.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        #[cfg(windows)]
        self.workspaces.tools_web_workspace.set_project_context(
            &self.shell.project_id,
            &self.shell.project_title,
            &self.shell.draft_id,
        );
        #[cfg(windows)]
        {
            // The project picker is a docked shell panel. It consumes layout
            // width instead of covering embedded page content.
            let overlay_open = false;
            self.workspaces
                .tools_web_workspace
                .set_overlay_open(overlay_open);
            self.workspaces
                .hyperframes_studio
                .set_overlay_open(overlay_open);
        }
        #[cfg(windows)]
        self.workspaces
            .hyperframes_studio
            .set_active_project(&self.shell.project_id, &mut self.workspaces.webview_host);
        self.workspaces.webview_host.poll_all_cef(ctx);
        #[cfg(windows)]
        self.poll_canvas_renderer_command(ctx);
        self.workspaces.hyperframes_studio.sync_browser(
            ctx,
            frame,
            (self.shell.screen == Screen::HyperframesStudio
                || (self.shell.screen == Screen::Browser
                    && self.shell.browser_surface == BrowserSurface::HyperframesStudio))
                && !self.workspaces.panel.expanded,
            hyperframes_browser_rect,
            &mut self.workspaces.panel.terminal,
            &mut self.workspaces.webview_host,
        );
        let browser_in_right_panel = self.shell.layout_preferences.panel_visible
            && self.workspaces.panel.active_tab == RightPanelTab::Browser
            && self.workspaces.panel.browser_open
            && self.workspaces.panel.is_tab_open(RightPanelTab::Browser)
            && !self.tools_surface_active()
            && self.shell.screen != Screen::Browser
            && self.shell.screen != Screen::HyperframesStudio;
        if browser_in_right_panel {
            self.workspaces.tools_web_workspace.sync_browser(
                ctx,
                frame,
                false,
                None,
                &mut self.workspaces.panel.terminal,
                &mut self.workspaces.webview_host,
            );
            self.workspaces.sites_workspace.sync_browser(
                ctx,
                frame,
                true,
                sites_browser_rect,
                self.shell.primary_section_popup_open
                    || self.shell.active_project_selector_popup_open,
                &mut self.workspaces.webview_host,
            );
        } else {
            let browser_full_screen = self.shell.screen == Screen::Browser
                && self.shell.browser_surface == BrowserSurface::Navigator;
            let browser_rect = if browser_full_screen {
                sites_browser_rect
            } else {
                None
            };
            self.workspaces.sites_workspace.sync_browser(
                ctx,
                frame,
                browser_full_screen,
                browser_rect,
                self.shell.primary_section_popup_open
                    || self.shell.active_project_selector_popup_open,
                &mut self.workspaces.webview_host,
            );
            self.workspaces.tools_web_workspace.sync_browser(
                ctx,
                frame,
                self.tools_surface_active(),
                tools_browser_rect,
                &mut self.workspaces.panel.terminal,
                &mut self.workspaces.webview_host,
            );
        }
        let tools_error_events = self
            .workspaces
            .tools_web_workspace
            .take_browser_error_feedback();
        let hyperframes_error_events = self
            .workspaces
            .hyperframes_studio
            .take_browser_error_feedback();
        let tools_state_errors = self
            .workspaces
            .tools_web_workspace
            .current_browser_state_errors();
        let hyperframes_state_errors = self
            .workspaces
            .hyperframes_studio
            .current_browser_state_errors();
        let sites_workspace = &mut self.workspaces.sites_workspace;
        let mut browser_feedback_changed = false;
        for message in tools_error_events {
            browser_feedback_changed |= sites_workspace.push_integrated_browser_error_event(
                crate::sites::IntegratedBrowserErrorSource::Tools,
                message,
            );
        }
        for message in hyperframes_error_events {
            browser_feedback_changed |= sites_workspace.push_integrated_browser_error_event(
                crate::sites::IntegratedBrowserErrorSource::HyperframesStudio,
                message,
            );
        }
        browser_feedback_changed |= sites_workspace.replace_integrated_browser_error_state(
            crate::sites::IntegratedBrowserErrorSource::Tools,
            tools_state_errors,
        );
        browser_feedback_changed |= sites_workspace.replace_integrated_browser_error_state(
            crate::sites::IntegratedBrowserErrorSource::HyperframesStudio,
            hyperframes_state_errors,
        );
        if browser_feedback_changed {
            ctx.request_repaint();
        }
        let audio_workspace_open = self.shell.screen == Screen::Module
            && self.shell.selected_tool_id == "audio"
            && self.shell.module_action_id == "audacity.run-files"
            && self.scripts.run.as_ref().is_some_and(|run| {
                run.get("scriptId").and_then(Value::as_str) == Some("audacity.run-files")
            });
        let comparison_workspace_open =
            self.shell.screen == Screen::Module && self.shell.selected_tool_id == "comparison";
        if self.shell.screen != Screen::History
            && !audio_workspace_open
            && !comparison_workspace_open
            && self.artifacts.audio_preview_name.is_some()
            && (self.artifacts.audio_preview_loading || self.artifacts.audio_player.is_open())
        {
            if let Err(error) = self.close_artifact_audio_preview() {
                eprintln!("Échec de fermeture de l’aperçu audio Desktop : {error}");
            }
        }
        if !audio_workspace_open && self.audacity.comparison.is_active() {
            self.clear_audacity_comparison_context();
        }
        let voice_module_open =
            self.shell.screen == Screen::Module && self.shell.selected_tool_id == "voice";
        if voice_module_open && self.voice.comparison_loading {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if !voice_module_open
            && (self.voice.comparison_loading || !self.voice.comparison_players.is_empty())
        {
            self.close_voice_comparison();
        }
        self.flush_layout_preferences(ctx);
        self.prepare_studio_render_surface(ctx, frame);
        self.sync_active_tab_from_screen();
    }
}

#[cfg(test)]
mod vectorize_preview_identity_tests {
    use super::vectorize_preview_matches_artifact;

    #[test]
    fn preview_is_shown_only_for_the_exact_vectorize_artifact() {
        assert!(vectorize_preview_matches_artifact(
            "vectorize",
            "vectorize-job-7-3",
            "vectorize-job-7-3",
        ));
        assert!(!vectorize_preview_matches_artifact(
            "another-tool",
            "vectorize-job-7-3",
            "vectorize-job-7-3",
        ));
        assert!(!vectorize_preview_matches_artifact(
            "vectorize",
            "vectorize-job-6-3",
            "vectorize-job-7-3",
        ));
        assert!(!vectorize_preview_matches_artifact(
            "vectorize",
            "",
            "vectorize-job-7-3"
        ));
    }
}
