#[path = "app/agent_audio_tts.rs"]
mod agent_audio_tts;
#[path = "app/agent_audio_analysis_live.rs"]
mod agent_audio_analysis_live;
#[path = "app/agent_context_share.rs"]
mod agent_context_share;
pub(crate) use agent_context_share::{
    ComparisonExampleTarget, ComparisonShareReceipt, share_comparison_bundle_sync,
    share_composition_selection_sync, share_review_instant_sync,
};
#[path = "app/agent_scripts/mod.rs"]
mod agent_scripts;
#[path = "app/agent_runtime_input.rs"]
mod agent_runtime_input;
#[path = "app/agent_runtime_state.rs"]
mod agent_runtime_state;
#[path = "app/agent_review_control.rs"]
mod agent_review_control;
#[path = "app/agent_video_capture_live.rs"]
mod agent_video_capture_live;
#[path = "app/agent_script_visuals_live.rs"]
mod agent_script_visuals_live;
#[path = "app/agent_render_control.rs"]
mod agent_render_control;
#[path = "app/agent_timeline_live.rs"]
mod agent_timeline_live;
#[path = "app/agent_chronology_live.rs"]
mod agent_chronology_live;
#[path = "app/agent_studio_panels.rs"]
mod agent_studio_panels;
#[path = "app/agent_snapshot.rs"]
mod agent_snapshot;
#[path = "app/agent_skills_live.rs"]
mod agent_skills_live;
#[path = "app/agent_capcut_live.rs"]
mod agent_capcut_live;
#[path = "app/agent_browser_control.rs"]
mod agent_browser_control;
#[path = "app/agent_shell_preferences.rs"]
mod agent_shell_preferences;
#[path = "app/agent_work_panel.rs"]
mod agent_work_panel;
#[path = "app/app_state.rs"]
mod app_state;
#[path = "app/application_shutdown.rs"]
mod application_shutdown;
#[path = "app/artifact_preview_ui.rs"]
mod artifact_preview_ui;
#[path = "app/audacity_sources_support.rs"]
pub(crate) mod audacity_sources_support;
#[path = "app/capcut_motion_templates_ui.rs"]
mod capcut_motion_templates_ui;
#[path = "app/capcut_support.rs"]
mod capcut_support;
#[path = "app/editing_studio_ab_ui.rs"]
mod editing_studio_ab_ui;
#[path = "app/editing_studio_audio_ui.rs"]
mod editing_studio_audio_ui;
#[path = "app/editing_studio_empty_timeline_ui.rs"]
mod editing_studio_empty_timeline_ui;
#[path = "app/editing_studio_broll_ui.rs"]
mod editing_studio_broll_ui;
#[path = "app/editing_studio_capcut_conversion.rs"]
mod editing_studio_capcut_conversion;
#[path = "app/editing_studio_capcut_ui.rs"]
mod editing_studio_capcut_ui;
#[path = "app/editing_studio_composition_ui.rs"]
mod editing_studio_composition_ui;
mod editing_studio_comparison_ui;
#[path = "app/editing_studio_creative_system_ui.rs"]
mod editing_studio_creative_system_ui;
#[path = "app/editing_studio_design_timeline_ui.rs"]
mod editing_studio_design_timeline_ui;
#[path = "app/editing_studio_design_ui.rs"]
mod editing_studio_design_ui;
#[path = "app/editing_studio_code_artefacts_ui.rs"]
mod editing_studio_code_artefacts_ui;
#[path = "app/editing_studio_editor_ui.rs"]
mod editing_studio_editor_ui;
#[path = "app/editing_studio_media_sourcing.rs"]
mod editing_studio_media_sourcing;
#[path = "app/editing_studio_pause_ui.rs"]
mod editing_studio_pause_ui;
#[path = "app/editing_studio_quiz_ui.rs"]
mod editing_studio_quiz_ui;
#[path = "app/editing_studio_recap_ui.rs"]
mod editing_studio_recap_ui;
#[path = "app/editing_studio_render_ui.rs"]
mod editing_studio_render_ui;
#[path = "app/editing_studio_rhythm_ui.rs"]
mod editing_studio_rhythm_ui;
#[path = "app/editing_studio_rush_ui.rs"]
mod editing_studio_rush_ui;
#[path = "app/editing_studio_script_visuals_ui.rs"]
mod editing_studio_script_visuals_ui;
#[path = "app/editing_studio_sequencer_ui.rs"]
mod editing_studio_sequencer_ui;
#[path = "app/editing_studio_skill_manager_ui.rs"]
mod editing_studio_skill_manager_ui;
#[path = "app/editing_studio_skills_ui.rs"]
pub(crate) mod editing_studio_skills_ui;
#[path = "app/editing_studio_speech_ui.rs"]
mod editing_studio_speech_ui;
#[path = "app/editing_studio_template_ui.rs"]
mod editing_studio_template_ui;
#[path = "app/editing_studio_text_audio_ui.rs"]
mod editing_studio_text_audio_ui;
#[path = "app/editing_studio_text_panel_ui.rs"]
mod editing_studio_text_panel_ui;
#[path = "app/editing_studio_tab_bar.rs"]
mod editing_studio_tab_bar;
#[path = "app/editing_studio_theme.rs"]
mod editing_studio_theme;
#[path = "app/editing_studio_timeline_chassis.rs"]
mod editing_studio_timeline_chassis;
#[path = "app/editing_studio_timeline_cursor.rs"]
mod editing_studio_timeline_cursor;
#[path = "app/editing_studio_ui.rs"]
mod editing_studio_ui;
#[path = "app/editing_studio_video_capture_ui.rs"]
mod editing_studio_video_capture_ui;
#[path = "app/google_drive_ui.rs"]
mod google_drive_ui;
#[path = "app/history_screen_ui.rs"]
mod history_screen_ui;
#[path = "app/home_dashboard_ui.rs"]
mod home_dashboard_ui;
#[path = "app/hyperframes_support.rs"]
mod hyperframes_support;
#[path = "app/media_viewer_ui.rs"]
mod media_viewer_ui;
#[path = "app/motion_support.rs"]
mod motion_support;
#[path = "app/native_titlebar.rs"]
mod native_titlebar;
#[path = "app/panel_resize.rs"]
mod panel_resize;
#[path = "app/production_ui.rs"]
mod production_ui;
#[path = "app/project_media_ui.rs"]
mod project_media_ui;
#[path = "app/project_selector_ui.rs"]
mod project_selector_ui;
#[path = "app/project_state.rs"]
mod project_state;
#[path = "app/run_state.rs"]
mod run_state;
#[path = "app/script_ui.rs"]
mod script_ui;
#[path = "app/shell_ui.rs"]
mod shell_ui;
#[path = "app/studio_message_center.rs"]
mod studio_message_center;
#[path = "app/studio_shell_theme.rs"]
mod studio_shell_theme;
#[path = "app/vectorize_support.rs"]
mod vectorize_support;
#[path = "app/voice_result_io.rs"]
mod voice_result_io;
#[path = "app/voice_tts.rs"]
mod voice_tts;
#[path = "app/work_panel_dossier_ui.rs"]
mod work_panel_dossier_ui;
#[path = "app/work_panel_ui.rs"]
mod work_panel_ui;
#[path = "app/workspace_screens_ui.rs"]
mod workspace_screens_ui;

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
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const VIDEO_PREVIEW_WIDTH: u32 = 270;
const VIDEO_PREVIEW_HEIGHT: u32 = 480;
const VIDEO_PREVIEW_FPS: u64 = 15;
const VIDEO_PREVIEW_DURATION_MS: u64 = 5_000;
#[cfg(test)]
const VIDEO_PREVIEW_LAST_FRAME_MS: u64 =
    VIDEO_PREVIEW_DURATION_MS - 1_000_u64.div_ceil(VIDEO_PREVIEW_FPS);

fn read_video_rgba_frame(reader: &mut impl Read, frame: &mut [u8]) -> std::io::Result<bool> {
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

enum VideoFrameMessage {
    Frame {
        generation: u64,
        index: usize,
        rgba: Vec<u8>,
    },
}

struct VideoPlaybackCompletion {
    generation: u64,
    result: Result<(), String>,
}

struct VideoPlaybackWorker {
    stop_tx: Sender<()>,
    frame_rx: Receiver<VideoFrameMessage>,
    completion_rx: Receiver<VideoPlaybackCompletion>,
    join: JoinHandle<()>,
}

struct VideoPlaybackReaper {
    join: JoinHandle<()>,
}

#[derive(Default)]
struct VideoPreviewPlayer {
    source_path: Option<PathBuf>,
    external_video_path: Option<PathBuf>,
    external_duration_ms: Option<u64>,
    duration_limit_ms: Option<u64>,
    generation: u64,
    worker: Option<VideoPlaybackWorker>,
    reapers: Vec<VideoPlaybackReaper>,
    texture: Option<(usize, egui::TextureHandle)>,
    frame_index: usize,
    playhead_ms: u64,
    playing: bool,
    error: Option<String>,
}

impl VideoPreviewPlayer {
    fn active_duration_ms(&self) -> u64 {
        let maximum = self.duration_limit_ms.unwrap_or(300_000);
        self.external_duration_ms
            .unwrap_or(VIDEO_PREVIEW_DURATION_MS)
            .clamp(1_000, maximum)
    }

    fn last_seek_ms(&self) -> u64 {
        self.active_duration_ms()
            .saturating_sub(1_000_u64.div_ceil(VIDEO_PREVIEW_FPS))
    }
}

impl Drop for VideoPreviewPlayer {
    fn drop(&mut self) {
        if let Some(path) = self.source_path.as_ref() {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod video_frame_reader_tests {
    use super::{
        VIDEO_PREVIEW_DURATION_MS, VIDEO_PREVIEW_LAST_FRAME_MS, VideoPreviewPlayer,
        read_video_rgba_frame,
    };
    use std::io::{Cursor, ErrorKind};

    #[test]
    fn raw_frame_reader_accepts_complete_frames_and_clean_eof() {
        let mut reader = Cursor::new(b"abcdefgh");
        let mut frame = [0u8; 4];
        assert!(read_video_rgba_frame(&mut reader, &mut frame).unwrap());
        assert_eq!(&frame, b"abcd");
        assert!(read_video_rgba_frame(&mut reader, &mut frame).unwrap());
        assert_eq!(&frame, b"efgh");
        assert!(!read_video_rgba_frame(&mut reader, &mut frame).unwrap());
    }

    #[test]
    fn raw_frame_reader_rejects_a_truncated_frame() {
        let mut reader = Cursor::new(b"abc");
        let mut frame = [0u8; 4];
        assert_eq!(
            read_video_rgba_frame(&mut reader, &mut frame)
                .unwrap_err()
                .kind(),
            ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn seek_limit_points_to_the_last_frame_before_video_end() {
        assert_eq!(VIDEO_PREVIEW_LAST_FRAME_MS, 4_933);
        assert!(VIDEO_PREVIEW_LAST_FRAME_MS < VIDEO_PREVIEW_DURATION_MS);
    }

    #[test]
    fn artifact_video_preview_uses_duration_metadata_with_a_five_minute_limit() {
        let mut player = VideoPreviewPlayer::default();
        assert_eq!(player.active_duration_ms(), VIDEO_PREVIEW_DURATION_MS);
        player.external_duration_ms = Some(500_000);
        assert_eq!(player.active_duration_ms(), 300_000);
        assert_eq!(player.last_seek_ms(), 299_933);
        player.external_duration_ms = Some(200);
        assert_eq!(player.active_duration_ms(), 1_000);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Home,
    AgentScripts,
    Settings,
    Browser,
    EditingStudio,
    Motion,
    HyperframesStudio,
    Production,
    Projects,
    Import,
}

pub(crate) use crate::sites::BrowserSurface;

fn sites_browser_surface_is_visible(
    screen: Screen,
    browser_surface: BrowserSurface,
    browser_rect_available: bool,
) -> bool {
    browser_rect_available
        && screen == Screen::Browser
        && browser_surface == BrowserSurface::Navigator
}

#[derive(Clone, Debug)]
struct WorkspaceTab {
    screen: Screen,
    browser_surface: BrowserSurface,
}

impl WorkspaceTab {
    fn for_screen(screen: Screen) -> Self {
        let (screen, browser_surface) = match screen {
            Screen::HyperframesStudio => (Screen::Browser, BrowserSurface::HyperframesStudio),
            screen => (screen, BrowserSurface::Navigator),
        };
        Self {
            screen,
            browser_surface,
        }
    }

    fn browser(surface: BrowserSurface) -> Self {
        Self {
            screen: Screen::Browser,
            browser_surface: surface,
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

/// Étape de la modale de création : le format et le profil sont choisis avant
/// que le titre ne déclenche l'aperçu du gestionnaire de dossiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ProjectCreationStep {
    #[default]
    Format,
    Details,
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

pub struct TrackContentApp {
    shell: app_state::ShellUiState,
    dossier: app_state::DossierUiState,
    project_catalog: app_state::ProjectCatalogUiState,
    artifacts: app_state::ArtifactUiState,
    media_viewer: app_state::MediaViewerUiState,
    scripts: app_state::ScriptUiState,
    agent_scripts: agent_scripts::AgentScriptsWorkspaceState,
    capture: app_state::CaptureUiState,
    capcut: app_state::CapCutUiState,
    hyperframes: app_state::HyperFramesUiState,
    voice: app_state::VoiceTtsState,
    audacity: app_state::AudacityUiState,
    vectorize: app_state::VectorizeUiState,
    workspaces: app_state::WorkspaceUiState,
    operations_refresh: run_state::OperationsRefreshState,
    #[cfg(feature = "gui-diagnostics")]
    diagnostic_open_project_picker: bool,
    #[cfg(feature = "gui-diagnostics")]
    diagnostic_skip_composition_player: bool,
    #[cfg(feature = "gui-diagnostics")]
    diagnostic_studio_view_override: Option<app_state::EditingStudioView>,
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

/// Voix Edge TTS appliquée quand aucune voix n'est précisée : `female` vaut
/// `fr-FR-VivienneMultilingualNeural` en français. Règle et portée dans
/// `memory/agents/03-video-capcut-medias.md` (« Voix de synthèse »), défaut
/// technique partagé avec `TTS_DEFAULT_VOICE_KEY` de
/// `tools/tts-voice-catalog.mjs`.
const VOICE_TTS_DEFAULT_VOICE: &str = "female";

fn voice_tts_default_settings() -> BTreeMap<String, i32> {
    voice_tts_profile_settings("natural")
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
            // Read legacy auditions already recorded before native batch support was removed.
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
    settings: BTreeMap<String, i32>,
}

#[derive(Clone, Debug)]
struct LocalVoiceTtsRequestMetadata {
    request_id: String,
    project_id: String,
    voice: String,
    language: String,
    purpose: String,
    candidate_mode: bool,
    approved_audition_id: Option<String>,
    request_sha256: String,
    profile: LocalVoiceTtsProfile,
    profiles: Vec<LocalVoiceTtsProfile>,
    profile_request_ids: Vec<String>,
    batch: bool,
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
    if schema_version == 2 {
        return local_voice_batch_request_metadata(&value, &bytes);
    }
    if schema_version != 1 {
        return None;
    }
    let project_id = value.get("project_id").and_then(Value::as_str)?.to_owned();
    let voice = value.get("voice").and_then(Value::as_str)?.to_owned();
    let language = value.get("language").and_then(Value::as_str)?.to_owned();
    if project_id.trim().is_empty()
        || !matches!(
            voice.as_str(),
            "male" | "female" | "denise" | "ariane" | "charline"
        )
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
    if value
        .get("candidate_mode")
        .is_some_and(|candidate_mode| !candidate_mode.is_boolean())
    {
        return None;
    }
    let candidate_mode = value
        .get("candidate_mode")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if candidate_mode && purpose != "narration" {
        return None;
    }
    let approved_audition_id = value
        .get("approved_audition_request_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if (purpose == "audition" && approved_audition_id.is_some())
        || (purpose == "narration" && !candidate_mode && approved_audition_id.is_none())
        || approved_audition_id
            .as_deref()
            .is_some_and(|id| !is_uuid_v4_identifier(id))
    {
        return None;
    }
    let request_id = value.get("request_id").and_then(Value::as_str)?.to_owned();
    let profile_name = value.get("profile").and_then(Value::as_str)?.to_owned();
    let settings = local_voice_tts_settings(value.get("settings")?)?;
    if !is_uuid_v4_identifier(&request_id)
        || !matches!(
            profile_name.as_str(),
            "natural" | "warm" | "clear" | "dynamic"
        )
    {
        return None;
    }
    let profile = LocalVoiceTtsProfile {
        profile: profile_name,
        settings,
    };
    let request_sha256 = format!("{:x}", sha2::Sha256::digest(&bytes));
    Some(LocalVoiceTtsRequestMetadata {
        request_id: request_id.clone(),
        project_id,
        voice,
        language,
        purpose: purpose.to_owned(),
        candidate_mode,
        approved_audition_id,
        request_sha256,
        profile_request_ids: vec![request_id.clone()],
        profile: profile.clone(),
        profiles: vec![profile.clone()],
        batch: false,
    })
}

fn local_voice_batch_request_metadata(
    value: &Value,
    bytes: &[u8],
) -> Option<LocalVoiceTtsRequestMetadata> {
    let request_id = value.get("batch_id").and_then(Value::as_str)?.to_owned();
    let project_id = value.get("project_id").and_then(Value::as_str)?.to_owned();
    let voice = value.get("voice").and_then(Value::as_str)?.to_owned();
    let language = value.get("language").and_then(Value::as_str)?.to_owned();
    if !is_uuid_v4_identifier(&request_id)
        || project_id.trim().is_empty()
        || !matches!(
            voice.as_str(),
            "male" | "female" | "denise" | "ariane" | "charline"
        )
        || !matches!(
            language.as_str(),
            "auto" | "fr" | "en" | "es" | "it" | "de" | "pt"
        )
        || value.get("purpose").and_then(Value::as_str) != Some("audition")
        || value
            .get("text")
            .and_then(Value::as_str)
            .is_none_or(|text| text.trim().is_empty() || text.chars().count() > 1_500)
    {
        return None;
    }
    let entries = value.get("profiles")?.as_array()?;
    let expected_profiles = ["natural", "warm", "clear", "dynamic"];
    if entries.len() != expected_profiles.len() {
        return None;
    }
    let mut request_ids = BTreeSet::new();
    let mut profile_request_ids = Vec::with_capacity(entries.len());
    let mut profiles = Vec::with_capacity(entries.len());
    for (entry, expected_profile) in entries.iter().zip(expected_profiles) {
        let profile_name = entry.get("profile").and_then(Value::as_str)?;
        let profile_request_id = entry.get("request_id").and_then(Value::as_str)?;
        if profile_name != expected_profile
            || !is_uuid_v4_identifier(profile_request_id)
            || profile_request_id == request_id
            || !request_ids.insert(profile_request_id.to_owned())
        {
            return None;
        }
        profile_request_ids.push(profile_request_id.to_owned());
        profiles.push(LocalVoiceTtsProfile {
            profile: profile_name.to_owned(),
            settings: local_voice_tts_settings(entry.get("settings")?)?,
        });
    }
    let profile = profiles.first()?.clone();
    Some(LocalVoiceTtsRequestMetadata {
        request_id,
        project_id,
        voice,
        language,
        purpose: "audition".to_owned(),
        candidate_mode: false,
        approved_audition_id: None,
        request_sha256: format!("{:x}", sha2::Sha256::digest(bytes)),
        profile,
        profiles,
        profile_request_ids,
        batch: true,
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
    if metadata.batch {
        let Some(profiles) = preflight.get("profiles").and_then(Value::as_array) else {
            return false;
        };
        return preflight.get("format").and_then(Value::as_str)
            == Some("track-content-voice-tts-batch-preflight-v1")
            && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
            && preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str) == Some(project_id)
            && metadata.project_id == project_id
            && preflight.get("batchId").and_then(Value::as_str)
                == Some(metadata.request_id.as_str())
            && preflight.get("requestSha256").and_then(Value::as_str)
                == Some(metadata.request_sha256.as_str())
            && preflight.get("purpose").and_then(Value::as_str) == Some("audition")
            && metadata.purpose == "audition"
            && profiles.len() == metadata.profiles.len()
            && profiles
                .iter()
                .zip(&metadata.profiles)
                .zip(&metadata.profile_request_ids)
                .all(|((item, profile), request_id)| {
                    let Some(individual) = item.get("preflight") else {
                        return false;
                    };
                    item.get("profile").and_then(Value::as_str) == Some(profile.profile.as_str())
                        && item.get("requestId").and_then(Value::as_str)
                            == Some(request_id.as_str())
                        && individual.get("format").and_then(Value::as_str)
                            == Some("track-content-voice-tts-preflight-v1")
                        && individual.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                        && individual.get("ready").and_then(Value::as_bool) == Some(true)
                        && individual.get("projectId").and_then(Value::as_str) == Some(project_id)
                        && individual.get("requestId").and_then(Value::as_str)
                            == Some(request_id.as_str())
                        && individual.get("requestSha256").and_then(Value::as_str)
                            == Some(metadata.request_sha256.as_str())
                        && individual.get("purpose").and_then(Value::as_str) == Some("audition")
                        && individual
                            .get("candidateMode")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                            == metadata.candidate_mode
                        && individual.get("profile").and_then(Value::as_str)
                            == Some(profile.profile.as_str())
                        && individual.get("settings") == Some(&json!(profile.settings))
                });
    }
    preflight.get("format").and_then(Value::as_str) == Some("track-content-voice-tts-preflight-v1")
        && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
        && preflight.get("ready").and_then(Value::as_bool) == Some(true)
        && preflight.get("projectId").and_then(Value::as_str) == Some(project_id)
        && metadata.project_id == project_id
        && preflight.get("requestId").and_then(Value::as_str) == Some(metadata.request_id.as_str())
        && preflight.get("requestSha256").and_then(Value::as_str)
            == Some(metadata.request_sha256.as_str())
        && preflight.get("purpose").and_then(Value::as_str) == Some(metadata.purpose.as_str())
        && preflight
            .get("candidateMode")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            == metadata.candidate_mode
        && preflight
            .get("approvedAuditionRequestId")
            .and_then(Value::as_str)
            == metadata.approved_audition_id.as_deref()
        && preflight.get("profile").and_then(Value::as_str)
            == Some(metadata.profile.profile.as_str())
        && preflight.get("settings") == Some(&json!(metadata.profile.settings))
}

fn voice_tts_batch_result_artifacts(
    receipt: &Value,
    metadata: &LocalVoiceTtsRequestMetadata,
    local_app_data: &std::path::Path,
    created_at_ms: i64,
) -> Result<Vec<ArtifactRecord>, String> {
    let results = receipt
        .get("results")
        .and_then(Value::as_array)
        .filter(|results| results.len() == metadata.profiles.len())
        .ok_or("Le reçu groupé doit contenir les quatre auditions.")?;
    if receipt.get("format").and_then(Value::as_str)
        != Some("track-content-voice-tts-batch-result-v1")
        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || receipt.get("status").and_then(Value::as_str) != Some("completed")
        || receipt.get("projectId").and_then(Value::as_str) != Some(metadata.project_id.as_str())
        || receipt.get("batchId").and_then(Value::as_str) != Some(metadata.request_id.as_str())
        || !receipt
            .get("requestSha256")
            .and_then(Value::as_str)
            .is_some_and(|hash| hash.eq_ignore_ascii_case(&metadata.request_sha256))
        || receipt.get("purpose").and_then(Value::as_str) != Some("audition")
        || metadata.purpose != "audition"
        || metadata.candidate_mode
        || metadata.approved_audition_id.is_some()
        || results.len() != metadata.profile_request_ids.len()
    {
        return Err(
            "Le reçu Edge TTS groupé ne correspond pas à la demande v2 approuvée.".to_owned(),
        );
    }
    let mut artifacts = Vec::with_capacity(results.len() * 3);
    for ((result, profile), request_id) in results
        .iter()
        .zip(&metadata.profiles)
        .zip(&metadata.profile_request_ids)
    {
        if result.get("profile").and_then(Value::as_str) != Some(profile.profile.as_str())
            || result.get("requestId").and_then(Value::as_str) != Some(request_id.as_str())
        {
            return Err(
                "Les reçus individuels ne respectent pas les profils et identifiants demandés."
                    .to_owned(),
            );
        }
        artifacts.extend(voice_tts_result_artifacts(
            result,
            &metadata.project_id,
            request_id,
            &metadata.request_sha256,
            profile,
            &metadata.voice,
            &metadata.language,
            "audition",
            false,
            None,
            local_app_data,
            created_at_ms,
        )?);
    }
    Ok(artifacts)
}

#[allow(clippy::too_many_arguments)]
fn voice_tts_result_artifacts(
    result: &Value,
    project_id: &str,
    request_id: &str,
    request_sha256: &str,
    expected_profile: &LocalVoiceTtsProfile,
    expected_voice: &str,
    expected_language: &str,
    purpose: &str,
    candidate_mode: bool,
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
            .get("candidateMode")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            != candidate_mode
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
        assert!(!TrackContentApp::is_native_mode_screen(Screen::Projects));
        assert!(
            TrackContentApp::native_mode_destination(Screen::Projects) == Screen::EditingStudio
        );
    }
}

#[cfg(test)]
mod sites_browser_visibility_tests {
    use super::{BrowserSurface, Screen, sites_browser_surface_is_visible};

    #[test]
    fn navigator_cef_is_visible_only_on_its_browser_screen_with_a_dock_rect() {
        assert!(sites_browser_surface_is_visible(
            Screen::Browser,
            BrowserSurface::Navigator,
            true,
        ));
        assert!(!sites_browser_surface_is_visible(
            Screen::Browser,
            BrowserSurface::Navigator,
            false,
        ));
        for screen in [
            Screen::Home,
            Screen::EditingStudio,
            Screen::HyperframesStudio,
            Screen::Projects,
            Screen::Settings,
        ] {
            assert!(!sites_browser_surface_is_visible(
                screen,
                BrowserSurface::Navigator,
                true,
            ));
        }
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
        self.stop_artifact_video_player();
        self.stop_media_viewer_player();
        #[cfg(windows)]
        self.workspaces.hyperframes_studio.stop_owned_previews();
        if let Err(error) = self.artifacts.audio_player.close() {
            eprintln!("Échec de fermeture de l’aperçu audio Desktop : {error}");
        }
        if let Some(path) = self.artifacts.audio_preview_wav_path.take() {
            let _ = std::fs::remove_file(path);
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
        editing_studio_comparison_ui::poll_pending_frame_capture(
            &mut self.workspaces.editing_studio_ui,
            ctx,
        );
        #[cfg(feature = "gui-diagnostics")]
        if let Some(view) = self.diagnostic_studio_view_override {
            self.workspaces.editing_studio_ui.view = view;
        }
        self.shell.ui_appearance.apply(ctx);
        crate::ui_theme::configure(ctx, self.shell.ui_density);
        self.poll_desktop_path_open(ctx);
        if self.shell.screen == Screen::EditingStudio {
            editing_studio_creative_system_ui::update_creative_proposal_state(
                ctx,
                &mut self.workspaces.editing_studio,
                &mut self.workspaces.editing_studio_ui,
            );
        }
        if Self::is_native_mode_screen(self.shell.screen) {
            self.shell.last_native_screen = self.shell.screen;
        }
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if close_requested {
            self.request_application_close(ctx);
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
        if self.artifacts.io.audio_project_mismatch(&self.shell.project_id)
            && let Err(error) = self.close_artifact_audio_preview() {
                self.artifacts.audio_preview_name = None;
                self.artifacts.audio_preview_error = Some(format!(
                    "Aperçu audio du projet précédent fermé : {error}"
                ));
            }
        if self.shell.screen != Screen::EditingStudio
            || self.workspaces.editing_studio_ui.view != app_state::EditingStudioView::AudioWorkshop
        {
            self.workspaces
                .editing_studio_ui
                .gemini_voiceover_ui
                .suspend_preview();
        }
        self.poll_artifact_jobs(ctx);
        self.workspaces.panel.terminal.poll(ctx);
        self.workspaces.panel.utility_views.poll(ctx);
        self.poll_worker(ctx);
        self.poll_operations_refresh(ctx);
        self.poll_script_bridge(ctx);
        self.refresh_hyperframes_progress(ctx);
        self.poll_hyperframes_ui_io(ctx);
        self.poll_capcut_io(ctx);
        self.poll_vectorize_ui_io(ctx);
        self.tick_project_registry_sync(ctx);
        self.poll_settings_io(ctx);
        self.poll_google_drive_io(ctx);
        self.poll_project_media_gallery(ctx);
        self.poll_voice_io(ctx);
        self.poll_voice_result_io(ctx);
        if let Some(provider) = self
            .workspaces
            .sites_workspace
            .poll(ctx, &self.shell.project_id)
        {
            self.shell.screen = Screen::Home;
            home_dashboard_ui::request_unified_zone_focus(
                ctx,
                home_dashboard_ui::UnifiedZone::Sites,
            );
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
                self.open_project_sidebar();
            }
        }
        self.tick_motion_preview(ctx);
        let _ = self.workspaces.sites_workspace.take_imported_project();
        self.poll_artifact_video_player(ctx);
        self.poll_media_viewer_project_context(ctx);
        self.poll_media_viewer_player(ctx);
        self.poll_pending_video_shutdown(ctx);
        let script_active = self
            .scripts
            .run
            .as_ref()
            .and_then(|run| run.get("status"))
            .and_then(Value::as_str)
            .is_some_and(|status| matches!(status, "queued" | "running"));
        if self.shell.worker_active || script_active {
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
            self.window_titlebar(ctx);
        }
        self.top_toolbar(ctx);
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
        if self.shell.screen == Screen::EditingStudio && (render_active || pending_preview) {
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
        if self.workspaces.panel.expanded
            && (!self.shell.layout_preferences.panel_visible || !self.right_panel_has_content())
        {
            self.workspaces.panel.expanded = false;
        }
        if self.shell.screen == Screen::Projects {
            self.open_project_sidebar();
            #[cfg(windows)]
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
        }
        #[cfg(windows)]
        {
            self.active_project_sidebar(ctx);
        }
        #[cfg(not(windows))]
        if !matches!(
            self.shell.screen,
            Screen::Browser | Screen::EditingStudio | Screen::HyperframesStudio
        ) {
            self.navigation_rail(ctx);
        }
        if self.artifacts.jobs.busy() || self.artifacts.job_status.is_some() {
            egui::TopBottomPanel::top("artifact-access-status")
                .frame(
                    egui::Frame::new()
                        .fill(ctx.style().visuals.panel_fill)
                        .inner_margin(egui::Margin::symmetric(
                            crate::ui_theme::SHELL_OUTER_MARGIN_X,
                            5,
                        )),
                )
                .show(ctx, |ui| {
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
        if self.shell.screen == Screen::Browser {
            self.workspaces.sites_workspace.browser_error_panel_ui(ctx);
        }
        let mut sites_browser_rect = None;
        let mut studio_player_rect = None;
        let mut hyperframes_browser_rect = None;
        let mut studio_project_picker_open = false;
        if self.shell.screen != Screen::Browser
            && let Some(panel) = self.render_work_panel(ctx, &mut sites_browser_rect) {
                if let Some(width) = panel.resized_width {
                    self.shell.layout_preferences.set_panel_width(width);
                    self.mark_layout_preferences_dirty();
                }
                if let Some(height) = panel.resized_height {
                    self.shell.layout_preferences.set_panel_height(height);
                    self.mark_layout_preferences_dirty();
                }
                if panel.open_history {
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Home));
                    home_dashboard_ui::request_unified_zone_focus(
                        ctx,
                        home_dashboard_ui::UnifiedZone::Operations,
                    );
                    self.refresh_operations();
                }
            }
        if self.shell.screen == Screen::Browser || !self.workspaces.panel.expanded {
            let workspace_frame = match self.shell.screen {
                Screen::Browser => egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(crate::ui_theme::studio_workspace_margin()),
                Screen::EditingStudio | Screen::Projects => egui::Frame::new()
                    .fill(editing_studio_theme::APP_BG())
                    .inner_margin(crate::ui_theme::studio_workspace_margin()),
                _ => egui::Frame::central_panel(&ctx.style())
                    .inner_margin(crate::ui_theme::shell_workspace_margin()),
            };
            egui::CentralPanel::default()
                .frame(workspace_frame)
                .show(ctx, |ui| match self.shell.screen {
                    Screen::Home => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.home_screen(ui));
                    }
                    Screen::AgentScripts => self.agent_scripts_screen(ui),
                    Screen::Settings => self.settings_screen(ui),
                    Screen::Browser => {
                        (sites_browser_rect, hyperframes_browser_rect) =
                            self.browser_workspace_screen(ui, ctx);
                    }
                    Screen::EditingStudio => {
                        (studio_player_rect, studio_project_picker_open) =
                            self.editing_studio_screen(ui, ctx);
                    }
                    Screen::Motion => self.motion_module_screen(ui),
                    Screen::HyperframesStudio => {
                        hyperframes_browser_rect = self.workspaces.hyperframes_studio.ui(
                            ui,
                            &self.shell.project_id,
                            false,
                        );
                    }
                    Screen::Projects => {
                        (studio_player_rect, studio_project_picker_open) =
                            self.editing_studio_screen(ui, ctx);
                    }
                    Screen::Production => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.production_screen(ui));
                    }
                    Screen::Import => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.import_screen(ui));
                    }
                });
        }
        if self.project_catalog.creation_open {
            self.projects_creation_modal_ui(ctx);
        }
        if !self.project_catalog.gallery_project_id.is_empty() {
            self.project_media_gallery_ui(ctx);
        }
        let browser_screen_requested = self
            .workspaces
            .sites_workspace
            .take_browser_screen_request();
        if browser_screen_requested {
            let _ = self.workspaces.sites_workspace.take_sites_screen_request();
            self.navigate_to_primary(Screen::Browser);
        } else if self.workspaces.sites_workspace.take_sites_screen_request() {
            home_dashboard_ui::request_unified_zone_focus(
                ctx,
                home_dashboard_ui::UnifiedZone::Sites,
            );
            self.navigate_to_primary(Screen::Home);
        }
        let ffmpeg = Self::ffmpeg_executable().ok();
        let studio_active = self.shell.screen == Screen::EditingStudio;
        let workspace = &mut self.workspaces.editing_studio;
        let editor_ui = &self.workspaces.editing_studio_ui;
        let version = workspace.current_version().cloned();
        #[cfg(feature = "gui-diagnostics")]
        let diagnostic_skip_composition_player = self.diagnostic_skip_composition_player;
        #[cfg(not(feature = "gui-diagnostics"))]
        let diagnostic_skip_composition_player = false;
        let editing_composition = studio_active
            && !self.workspaces.editing_studio_ui.design_board_open
            && !diagnostic_skip_composition_player
            && self
                .workspaces
                .editing_studio_ui
                .view
                .uses_composition_player();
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
        let stale_subrender = workspace.subrender_preview.as_ref().is_some_and(|asset| {
            workspace.project_id != asset.project_id
                || workspace
                    .composition
                    .active
                    .as_ref()
                    .is_none_or(|composition| {
                        composition.composition_id != asset.composition_id
                            || composition.revision != asset.revision
                            || workspace.composition.edit_revision() != asset.edit_revision
                    })
        });
        if stale_subrender {
            workspace.stop_subrender_preview();
        }
        let media = if diagnostic_skip_composition_player {
            None
        } else if editing_composition {
            if proposal_preview_composition.is_none()
                && let Some(asset) = workspace.subrender_preview.as_ref().filter(|asset| {
                    workspace.project_id == asset.project_id
                        && workspace
                            .composition
                            .active
                            .as_ref()
                            .is_some_and(|composition| {
                                composition.composition_id == asset.composition_id
                                    && composition.revision == asset.revision
                                    && workspace.composition.edit_revision() == asset.edit_revision
                            })
                })
            {
                let preview_playhead_us =
                    (workspace.current_time_seconds * 1_000_000.0).round() as i64 - asset.start_us;
                Some(crate::editing_studio::PlayerMedia::CompositionPreview {
                    asset,
                    playhead_us: preview_playhead_us.clamp(0, asset.duration_us()),
                    playing: workspace.is_playing,
                })
            } else {
                proposal_preview_composition
                    .or(workspace.composition.active.as_ref())
                    .map(
                        |composition| crate::editing_studio::PlayerMedia::Composition {
                            composition,
                            edit_revision: workspace.composition.edit_revision(),
                            playhead_us: workspace.composition.playhead_us,
                            playing: workspace.is_playing,
                            solo_track_id: workspace.composition.temporary_solo_track_id(),
                        },
                    )
            }
        } else {
            version
                .as_ref()
                .map(|version| crate::editing_studio::PlayerMedia::Review {
                    version,
                    playhead_us: (workspace.current_time_seconds.max(0.0) * 1_000_000.0).round()
                        as i64,
                    playing: workspace.is_playing,
                })
        };
        workspace.player.sync(
            ctx,
            studio_active,
            studio_project_picker_open,
            studio_player_rect,
            ffmpeg.as_deref(),
            media,
        );
        let comparison_active = studio_active
            && !editor_ui.design_board_open
            && editor_ui.view == crate::app::app_state::EditingStudioView::ReferenceComparison;
        workspace.reference_players.poll_slots_playback(
            ctx,
            ffmpeg.as_deref(),
            comparison_active,
            studio_project_picker_open,
        );
        if comparison_active {
            let slot_rects = editor_ui.reference_comparison.slot_rects;
            for (slot_index, rect) in slot_rects.into_iter().enumerate() {
                workspace.reference_players.sync_slot_player(
                    slot_index,
                    ctx,
                    rect,
                    ffmpeg.as_deref(),
                    true,
                    studio_project_picker_open,
                );
            }
            if workspace
                .reference_players
                .visible_slots()
                .any(|slot| slot.playing)
            {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        } else {
            workspace.reference_players.pause_all_slots();
            workspace
                .reference_players
                .restore_montage_mute_override(&mut workspace.player);
            for slot_index in 0..crate::editing_studio::MAX_REFERENCE_SLOTS {
                workspace.reference_players.sync_slot_player(
                    slot_index,
                    ctx,
                    None,
                    ffmpeg.as_deref(),
                    false,
                    studio_project_picker_open,
                );
            }
        }
        if !studio_active || media.is_none() {
            // Clearing the media source invalidates pending player events, including pause.
            workspace.is_playing = false;
        }
        workspace.player_error = workspace.player.error().map(str::to_owned);
        if studio_active {
            ctx.request_repaint_after(Duration::from_millis(if workspace.is_playing {
                33
            } else {
                500
            }));
        }
        #[cfg(windows)]
        self.workspaces.hyperframes_studio.set_overlay_open(false);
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
        let sites_browser_visible = sites_browser_surface_is_visible(
            self.shell.screen,
            self.shell.browser_surface,
            sites_browser_rect.is_some(),
        );
        let browser_rect = sites_browser_visible
            .then_some(sites_browser_rect)
            .flatten();
        self.workspaces.sites_workspace.sync_browser(
            ctx,
            frame,
            sites_browser_visible,
            browser_rect,
            self.shell.primary_section_popup_open || self.shell.active_project_selector_popup_open,
            &mut self.workspaces.webview_host,
        );
        let hyperframes_error_events = self
            .workspaces
            .hyperframes_studio
            .take_browser_error_feedback();
        let hyperframes_state_errors = self
            .workspaces
            .hyperframes_studio
            .current_browser_state_errors();
        let sites_workspace = &mut self.workspaces.sites_workspace;
        let mut browser_feedback_changed = false;
        for message in hyperframes_error_events {
            browser_feedback_changed |= sites_workspace.push_integrated_browser_error_event(
                crate::sites::IntegratedBrowserErrorSource::HyperframesStudio,
                message,
            );
        }
        browser_feedback_changed |= sites_workspace.replace_integrated_browser_error_state(
            crate::sites::IntegratedBrowserErrorSource::HyperframesStudio,
            hyperframes_state_errors,
        );
        if browser_feedback_changed {
            ctx.request_repaint();
        }
        let audio_workspace_open = self.shell.screen == Screen::EditingStudio
            && self.workspaces.editing_studio_ui.view
                == app_state::EditingStudioView::AudioWorkshop;
        if self.shell.screen != Screen::Home
            && !audio_workspace_open
            && self.artifacts.audio_preview_name.is_some()
            && (self.artifacts.audio_preview_loading || self.artifacts.audio_player.is_open())
            && let Err(error) = self.close_artifact_audio_preview() {
                eprintln!("Échec de fermeture de l’aperçu audio Desktop : {error}");
            }
        self.flush_layout_preferences(ctx);
        self.prepare_studio_render_surface(ctx, frame);
        self.sync_active_tab_from_screen();
    }
}
