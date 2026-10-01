use crate::catalog;
use crate::domain::{RecipeManifest, RunPlan, RunSummary};
use crate::{planner, storage::{ArtifactRecord, Database, NativeProjectSummary, OperationRecord}, worker};
use eframe::egui;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ComparisonProbeTarget { SourceA, SourceB, Audio, Intro }

impl ComparisonProbeTarget {
    fn key(self) -> &'static str {
        match self { Self::SourceA => "source-a", Self::SourceB => "source-b", Self::Audio => "audio", Self::Intro => "intro" }
    }
    fn label(self) -> &'static str {
        match self { Self::SourceA => "source A", Self::SourceB => "source B", Self::Audio => "audio", Self::Intro => "intro motion" }
    }
}

enum ComparisonProbeMessage {
    Progress { read_bytes: u64, total_bytes: u64 },
    Finished((String, ComparisonProbeTarget, String, PathBuf, i64, Result<(worker::MediaProbe, String, u64), String>)),
}

const STICKMAN_PREVIEW_WIDTH: u32 = 270;
const STICKMAN_PREVIEW_HEIGHT: u32 = 480;
const STICKMAN_PREVIEW_FPS: u64 = 15;
const STICKMAN_PREVIEW_DURATION_MS: u64 = 5_000;
const STICKMAN_PREVIEW_LAST_FRAME_MS: u64 = STICKMAN_PREVIEW_DURATION_MS - (1_000 + STICKMAN_PREVIEW_FPS - 1) / STICKMAN_PREVIEW_FPS;

fn read_stickman_rgba_frame(reader: &mut impl Read, frame: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0;
    while filled < frame.len() {
        match reader.read(&mut frame[filled..]) {
            Ok(0) if filled == 0 => return Ok(false),
            Ok(0) => return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "incomplete RGBA frame")),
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
    child: Option<Child>,
    frame_rx: Option<Receiver<StickmanFrameMessage>>,
    texture: Option<(usize, egui::TextureHandle)>,
    frame_index: usize,
    playhead_ms: u64,
    playing: bool,
    error: Option<String>,
}

impl StickmanPlayer {
    fn active_duration_ms(&self) -> u64 {
        self.external_duration_ms.unwrap_or(STICKMAN_PREVIEW_DURATION_MS).clamp(1_000, 300_000)
    }

    fn last_seek_ms(&self) -> u64 {
        self.active_duration_ms().saturating_sub((1_000 + STICKMAN_PREVIEW_FPS - 1) / STICKMAN_PREVIEW_FPS)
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
    use super::{read_stickman_rgba_frame, StickmanPlayer, STICKMAN_PREVIEW_LAST_FRAME_MS, STICKMAN_PREVIEW_DURATION_MS};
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
        assert_eq!(read_stickman_rgba_frame(&mut reader, &mut frame).unwrap_err().kind(), ErrorKind::UnexpectedEof);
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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Production,
    History,
    Projects,
    Module,
    Reference,
    Import,
}

pub struct TrackContentApp {
    recipes: Vec<RecipeManifest>,
    selected_recipe: usize,
    screen: Screen,
    selected_tool_id: String,
    selected_reference_id: String,
    module_search: String,
    module_action_id: String,
    project_id: String,
    draft_id: String,
    dossier_store: Option<crate::dossiers::DossierStore>,
    dossier_initialized: bool,
    dossier_entries: Vec<crate::dossiers::DossierSummary>,
    dossier_selected_id: String,
    dossier_view: Option<std::sync::Arc<crate::dossiers::DossierView>>,
    dossier_active_document: String,
    dossier_users_draft: String,
    dossier_export_path: String,
    dossier_conflict: Option<(String, String)>,
    dossier_search: String,
    dossier_group_by_type: bool,
    dossier_import_path: String,
    dossier_import_preview: Option<crate::dossiers::DossierImportPreview>,
    dossier_import_report: Option<crate::dossiers::DossierImportReport>,
    dossier_create_preview: Option<crate::dossiers::DossierCreatePreview>,
    dossier_reference_name: String,
    dossier_reference_content: String,
    dossier_error: Option<String>,
    dossier_notice: Option<String>,
    projects: Vec<NativeProjectSummary>,
    d1_source_path: String,
    d1_preview: Option<crate::migration::D1ImportPreview>,
    d1_report: Option<crate::migration::D1ImportReport>,
    browser_export_path: String,
    browser_preview: Option<crate::migration::BrowserImportPreview>,
    browser_report: Option<crate::migration::BrowserImportReport>,
    selected_pose_index: u8,
    selected_stickman_preset: usize,
    pose_texture: Option<(u8, egui::TextureHandle)>,
    stickman_player: StickmanPlayer,
    artifact_video_preview_name: Option<String>,
    artifact_image_preview: Option<(String, egui::TextureHandle)>,
    artifact_audio_preview_name: Option<String>,
    artifact_audio_preview_loading: bool,
    artifact_audio_preview_receiver: Option<Receiver<Result<PathBuf, String>>>,
    artifact_audio_preview_wav_path: Option<PathBuf>,
    artifact_audio_preview_error: Option<String>,
    artifact_audio_preview_notice: Option<String>,
    artifact_audio_player: crate::audio_preview::AudioPlayer,
    exported_resource_path: Option<String>,
    project_title: String,
    brief: String,
    input_values: BTreeMap<String, String>,
    review_notes: BTreeMap<String, String>,
    current_plan: Option<RunPlan>,
    history: Vec<RunSummary>,
    operations_search: String,
    operations_status: String,
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
    error: Option<String>,
    notice: Option<String>,
    worker_rx: Option<Receiver<Result<RunPlan, String>>>,
    worker_active: bool,
    script_bridge: Option<crate::script_bridge::ScriptBridge>,
    script_catalog: Vec<Value>,
    script_history: Vec<Value>,
    script_search: String,
    script_selected_id: String,
    script_inputs: BTreeMap<String, String>,
    script_plan: Option<Value>,
    script_run: Option<Value>,
    script_pending_approval: Option<Value>,
    script_write_confirmed: bool,
    script_catalog_requested: bool,
    script_next_status_poll: Instant,
    capture_sources_report: Option<Value>,
    capture_sources_loaded_project_id: String,
    capture_sources_selected_media_id: String,
    capture_sources_loading: bool,
    capcut_audit_report: Option<Value>,
    capcut_audit_report_path: Option<PathBuf>,
    capcut_audit_loading: bool,
    capcut_audit_started_at: Option<Instant>,
    capcut_audit_requested_context: Option<(String, String, String)>,
    capcut_audit_error: Option<String>,
    capcut_audit_notice: Option<String>,
    capcut_history_search: String,
    capcut_templates: Vec<crate::capcut_workspace::CapcutTransitionTemplate>,
    capcut_templates_loaded: bool,
    capcut_template_name: String,
    capcut_template_steps: Vec<String>,
    capcut_editing_template_id: String,
    capcut_pending_template_delete: String,
    capcut_cut_selected: u64,
    capcut_cut_note: String,
    capcut_cut_notes: BTreeMap<u64, String>,
    capcut_notes_scope: String,
    capcut_preview_loading: bool,
    capcut_preview_started_at: Option<(Instant, i64)>,
    capcut_preview_context: Option<(String, String, String, u64)>,
    capcut_preview_paths: Option<(u64, PathBuf, PathBuf)>,
    capcut_preview_textures: Option<(u64, egui::TextureHandle, egui::TextureHandle)>,
    capcut_preview_error: Option<String>,
    capture_report: Option<Value>,
    capture_report_path: Option<PathBuf>,
    capture_loaded_run_id: String,
    capture_selected_sheet: usize,
    capture_preview: Option<(usize, egui::TextureHandle)>,
    capture_result_error: Option<String>,
    capture_result_notice: Option<String>,
    caption_conversion_result: Option<Value>,
    caption_conversion_report_path: Option<PathBuf>,
    caption_conversion_backup_path: Option<PathBuf>,
    caption_conversion_loaded_run_id: String,
    caption_conversion_result_error: Option<String>,
    dynamic_text_draft: crate::dynamic_text::Draft,
    dynamic_text_loaded_project_id: String,
    dynamic_text_error: Option<String>,
    dynamic_text_notice: Option<String>,
    dynamic_text_artifacts: Vec<ArtifactRecord>,
    dynamic_text_quality: String,
    dynamic_text_request_path: Option<PathBuf>,
    dynamic_text_request_id: String,
    dynamic_text_preflight: Option<Value>,
    dynamic_text_registered_run_id: String,
    quiz_video_draft: crate::quiz_video::Draft,
    quiz_video_loaded_project_id: String,
    quiz_video_error: Option<String>,
    quiz_video_notice: Option<String>,
    quiz_video_artifacts: Vec<ArtifactRecord>,
    quiz_video_render_loaded_run_id: String,
    visual_variation_report: Option<Value>,
    visual_variation_preflight: Option<Value>,
    visual_variation_selected_ids: BTreeSet<String>,
    visual_variation_loaded_project_id: String,
    visual_variation_registered_run_id: String,
    visual_variation_pending_copy: Option<Value>,
    visual_variation_error: Option<String>,
    visual_variation_notice: Option<String>,
    frame_animation_loaded_project_id: String,
    frame_animation_report: Option<Value>,
    frame_animation_preflight: Option<Value>,
    frame_animation_selected_ids: BTreeSet<String>,
    frame_animation_session: Option<Value>,
    frame_animation_render: Option<Value>,
    frame_animation_insert_result: Option<Value>,
    frame_animation_templates: Vec<crate::frame_animation::FrameAnimationTemplate>,
    frame_animation_template: crate::frame_animation::FrameAnimationTemplate,
    frame_animation_mode: String,
    frame_animation_capture_density: String,
    frame_animation_capture_count: u32,
    frame_animation_duration: u32,
    frame_animation_audio: bool,
    frame_animation_insert_at: String,
    frame_animation_insert_time: f64,
    frame_animation_output_title: String,
    frame_animation_selected_capture: usize,
    frame_animation_capture_artifacts: Vec<Value>,
    frame_animation_registered_run_id: String,
    frame_animation_pending_copy: Option<Value>,
    frame_animation_error: Option<String>,
    frame_animation_notice: Option<String>,
    frame_animation_import_path: String,
    frame_animation_export_path: String,
    frame_animation_save_path: String,
    frame_animation_preview: Option<(String, egui::TextureHandle)>,
    compilation_loaded_project_id: String,
    compilation_report: Option<Value>,
    compilation_preflight: Option<Value>,
    compilation_selected_ids: Vec<String>,
    compilation_templates: Vec<Value>,
    compilation_template: Value,
    compilation_duration: u32,
    compilation_output_title: String,
    compilation_job: Option<Value>,
    compilation_job_poll_at: Instant,
    compilation_registered_run_id: String,
    compilation_pending_copy: Option<Value>,
    compilation_error: Option<String>,
    compilation_notice: Option<String>,
    hyperframes_registered_run_id: String,
    hyperframes_error: Option<String>,
    hyperframes_notice: Option<String>,
    hyperframes_progress: Option<Value>,
    hyperframes_progress_poll_at: Instant,
    voice_tts_text: String,
    voice_tts_purpose: String,
    voice_tts_approved_audition_request_id: Option<String>,
    voice_tts_language: String,
    voice_tts_voice: String,
    voice_tts_profile: String,
    voice_tts_settings: BTreeMap<String, i32>,
    voice_tts_loaded_project_id: String,
    voice_tts_request_path: Option<PathBuf>,
    voice_tts_request_id: String,
    voice_tts_request_sha256: String,
    voice_tts_request_stale: bool,
    voice_tts_preflight: Option<Value>,
    voice_tts_result: Option<Value>,
    voice_tts_audition_result: Option<Value>,
    voice_tts_audition_opened_request_id: Option<String>,
    voice_tts_approved_signature: Option<String>,
    voice_tts_registered_runs: BTreeSet<String>,
    voice_tts_artifacts: Vec<ArtifactRecord>,
    voice_tts_error: Option<String>,
    voice_tts_notice: Option<String>,
    voice_tts_export_path: String,
    speech_review: crate::speech::ReviewRequest,
    speech_import_path: String,
    speech_search: String,
    speech_error: Option<String>,
    speech_notice: Option<String>,
    speech_sources: Vec<Value>,
    speech_selected_media_id: String,
    speech_loaded_context: String,
    speech_preflight: Option<Value>,
    speech_registered_runs: BTreeSet<String>,
    media_records: Vec<crate::media::ContentMediaRecord>,
    media_loaded_project_id: String,
    media_loaded_revision: i64,
    media_dirty: bool,
    media_error: Option<String>,
    media_notice: Option<String>,
    media_origin_filter: String,
    media_classification_filter: String,
    media_detail_filter: String,
    media_surface_filter: String,
    media_treatment_filter: String,
    vectorize_sources_report: Option<Value>,
    vectorize_loaded_project_id: String,
    vectorize_selected_media_id: String,
    vectorize_profile: String,
    vectorize_prompt: String,
    vectorize_preview: Option<(String, egui::TextureHandle)>,
    vectorize_error: Option<String>,
    vectorize_notice: Option<String>,
    vectorize_loading: bool,
    vectorize_request_started_at: Option<Instant>,
    vectorize_preflight: Option<Value>,
    vectorize_job_id: String,
    vectorize_result: Option<Value>,
    vectorize_registered_runs: BTreeSet<String>,
    vectorize_progress: Option<Value>,
    vectorize_progress_poll_at: Instant,
    comparison: crate::comparison::Workspace,
    comparison_probe_rx: Option<Receiver<ComparisonProbeMessage>>,
    comparison_probe_running: Option<(String, ComparisonProbeTarget, String, PathBuf, i64)>,
    comparison_probe_cancel: Option<Arc<AtomicBool>>,
    comparison_probe_progress: Option<(u64, u64)>,
    motion_workspace: crate::motion::Workspace,
}

fn parse_run_timestamp_ms(value: &Value) -> Option<i64> {
    let text = value.as_str()?;
    let (date, time) = text.split_once('T')?;
    if date.len() != 10 || !time.ends_with('Z') { return None; }
    let year: i64 = date.get(0..4)?.parse().ok()?;
    let month: i64 = date.get(5..7)?.parse().ok()?;
    let day: i64 = date.get(8..10)?.parse().ok()?;
    if date.as_bytes().get(4) != Some(&b'-') || date.as_bytes().get(7) != Some(&b'-')
        || !(1..=12).contains(&month) || !(1..=31).contains(&day) { return None; }
    let clock = time.strip_suffix('Z')?;
    let (whole_seconds, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    if whole_seconds.len() != 8 || whole_seconds.as_bytes().get(2) != Some(&b':') || whole_seconds.as_bytes().get(5) != Some(&b':') { return None; }
    let hour: i64 = whole_seconds.get(0..2)?.parse().ok()?;
    let minute: i64 = whole_seconds.get(3..5)?.parse().ok()?;
    let second: i64 = whole_seconds.get(6..8)?.parse().ok()?;
    if hour > 23 || minute > 59 || second > 59 || fraction.len() > 9 || !fraction.bytes().all(|byte| byte.is_ascii_digit()) { return None; }
    let fraction_ms = if fraction.is_empty() { 0 } else {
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

fn comparison_text_row(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label);
        changed |= ui.add(egui::TextEdit::singleline(value).desired_width(360.0)).changed();
    });
    changed
}

fn comparison_text_area(ui: &mut egui::Ui, label: &str, value: &mut String, height: f32) -> bool {
    ui.label(label);
    ui.add(egui::TextEdit::multiline(value).desired_width(f32::INFINITY).desired_rows((height / 20.0).max(2.0) as usize)).changed()
}

fn comparison_pick_file(title: &str, filter: &str, extensions: &[&str]) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).add_filter(filter, extensions).pick_file()
}

fn apply_probe_to_source(source: &mut crate::comparison::Source, probe: &worker::MediaProbe, details: Value, sha256: &str, file_size_bytes: u64) {
    if let Some(duration) = probe.duration_seconds { source.duration_seconds = Some(duration); }
    if let Some(width) = probe.width { source.width = Some(width); }
    if let Some(height) = probe.height { source.height = Some(height); }
    source.frame_rate = probe.frame_rate;
    source.sha256 = sha256.to_owned();
    source.file_size_bytes = Some(file_size_bytes);
    source.container_format = probe.container.clone();
    source.video_codec = probe.video_codec.clone();
    source.extra.insert("desktopMediaProbe".to_owned(), details);
}

fn comparison_probe_summary(details: &Value) -> String {
    let mut values = Vec::new();
    if let Some(duration) = details.get("durationSeconds").and_then(Value::as_f64) { values.push(format!("{duration:.3} s")); }
    if let (Some(width), Some(height)) = (details.get("width").and_then(Value::as_u64), details.get("height").and_then(Value::as_u64)) {
        values.push(format!("{width}×{height}"));
    }
    if let Some(rate) = details.get("frameRate").and_then(Value::as_f64) { values.push(format!("{rate:.3} i/s")); }
    if let Some(codec) = details.get("videoCodec").and_then(Value::as_str) { values.push(format!("vidéo {codec}")); }
    if let Some(codecs) = details.get("audioCodecs").and_then(Value::as_array).filter(|items| !items.is_empty()) {
        values.push(format!("audio {}", codecs.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")));
    }
    if let Some(container) = details.get("container").and_then(Value::as_str) { values.push(container.to_owned()); }
    values.join(" · ")
}

fn comparison_source_editor(ui: &mut egui::Ui, role: &str, source: &mut crate::comparison::Source) -> (bool, bool) {
    let mut changed = false;
    let mut duration_changed = false;
    ui.group(|ui| {
        ui.heading(format!("Source {role}"));
        changed |= comparison_text_row(ui, "Libellé", &mut source.label);
        changed |= comparison_text_row(ui, "Chemin local", &mut source.local_path);
        changed |= comparison_text_row(ui, "Nom de fichier", &mut source.file_name);
        changed |= comparison_text_row(ui, "URL canonique", &mut source.canonical_url);
        changed |= comparison_text_row(ui, "Identifiant vidéo", &mut source.video_id);
        changed |= comparison_text_row(ui, "Créateur", &mut source.creator);
        changed |= comparison_text_row(ui, "Titre source", &mut source.title);
        changed |= comparison_text_row(ui, "SHA-256", &mut source.sha256);
        ui.horizontal_wrapped(|ui| {
            ui.label("Plateforme");
            egui::ComboBox::from_id_salt(format!("comparison-platform-{role}"))
                .selected_text(&source.platform).show_ui(ui, |ui| {
                    for option in ["TikTok", "Autre"] { changed |= ui.selectable_value(&mut source.platform, option.to_owned(), option).changed(); }
                });
            ui.label("Position");
            egui::ComboBox::from_id_salt(format!("comparison-placement-{role}"))
                .selected_text(if source.placement == "top" { "Haut" } else { "Bas" }).show_ui(ui, |ui| {
                    changed |= ui.selectable_value(&mut source.placement, "top".to_owned(), "Haut").changed();
                    changed |= ui.selectable_value(&mut source.placement, "bottom".to_owned(), "Bas").changed();
                });
            ui.label("Statut");
            egui::ComboBox::from_id_salt(format!("comparison-status-{role}"))
                .selected_text(&source.usage_status).show_ui(ui, |ui| {
                    for option in ["à étudier", "étudiée", "utilisée", "publiée"] { changed |= ui.selectable_value(&mut source.usage_status, option.to_owned(), option).changed(); }
                });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Durée source (s)");
            let mut duration = source.duration_seconds.unwrap_or(0.0);
            if ui.add(egui::DragValue::new(&mut duration).speed(0.1).range(0.0..=86400.0)).changed() {
                source.duration_seconds = (duration > 0.0).then_some(duration);
                duration_changed = true;
                changed = true;
            }
            ui.label("Largeur");
            let mut width = source.width.unwrap_or_default();
            if ui.add(egui::DragValue::new(&mut width).range(0..=16384)).changed() { source.width = (width > 0).then_some(width); changed = true; }
            ui.label("Hauteur");
            let mut height = source.height.unwrap_or_default();
            if ui.add(egui::DragValue::new(&mut height).range(0..=16384)).changed() { source.height = (height > 0).then_some(height); changed = true; }
        });
        if let Some(details) = source.extra.get("desktopMediaProbe") { ui.small(format!("Mesure FFprobe : {}", comparison_probe_summary(details))); }
        if let Some(bytes) = source.file_size_bytes { ui.small(format!("Empreinte SHA-256 calculée · {:.2} Mio · {}", bytes as f64 / 1_048_576.0, &source.sha256[..source.sha256.len().min(12)])); }
        changed |= comparison_text_area(ui, "Notes de la source", &mut source.notes, 60.0);
    });
    (changed, duration_changed)
}

fn comparison_price_editor(ui: &mut egui::Ui, role: &str, price: &mut crate::comparison::Price) -> bool {
    let mut changed = false;
    ui.group(|ui| {
        ui.heading(format!("Donnée comparative {role}"));
        ui.horizontal_wrapped(|ui| {
            ui.label("Minimum");
            let mut has_min = price.min.is_some();
            if ui.checkbox(&mut has_min, "défini").changed() { price.min = has_min.then_some(0.0); changed = true; }
            if let Some(value) = &mut price.min { changed |= ui.add(egui::DragValue::new(value).speed(1.0).range(0.0..=1_000_000_000.0)).changed(); }
            ui.label("Maximum");
            let mut has_max = price.max.is_some();
            if ui.checkbox(&mut has_max, "défini").changed() { price.max = has_max.then_some(price.min.unwrap_or(0.0)); changed = true; }
            if let Some(value) = &mut price.max { changed |= ui.add(egui::DragValue::new(value).speed(1.0).range(0.0..=1_000_000_000.0)).changed(); }
        });
        changed |= comparison_text_row(ui, "Devise", &mut price.currency);
        changed |= comparison_text_row(ui, "Région", &mut price.region);
        ui.horizontal(|ui| {
            ui.label("Confiance");
            egui::ComboBox::from_id_salt(format!("comparison-confidence-{role}"))
                .selected_text(&price.confidence).show_ui(ui, |ui| {
                    for option in ["inconnue", "faible", "moyenne", "élevée"] { changed |= ui.selectable_value(&mut price.confidence, option.to_owned(), option).changed(); }
                });
        });
        changed |= comparison_text_area(ui, "Hypothèses", &mut price.assumptions, 56.0);
        changed |= comparison_text_area(ui, "Inclus", &mut price.includes, 48.0);
        changed |= comparison_text_area(ui, "Exclus", &mut price.excludes, 48.0);
    });
    changed
}

fn comparison_audio_editor(ui: &mut egui::Ui, label: &str, enabled: &mut bool, path: &mut String,
    file_name: &mut String, duration: &mut Option<f64>, start: Option<&mut f64>, volume: Option<&mut f64>,
    fade_in: Option<&mut f64>, fade_out: Option<&mut f64>, notes: &mut String) -> bool {
    let mut changed = false;
    ui.group(|ui| {
        ui.horizontal(|ui| { ui.heading(label); changed |= ui.checkbox(enabled, "Actif").changed(); });
        changed |= comparison_text_row(ui, "Chemin local", path);
        changed |= comparison_text_row(ui, "Nom de fichier", file_name);
        ui.horizontal_wrapped(|ui| {
            ui.label("Durée (s)");
            let mut seconds = duration.unwrap_or(0.0);
            if ui.add(egui::DragValue::new(&mut seconds).speed(0.1).range(0.0..=86400.0)).changed() {
                *duration = (seconds > 0.0).then_some(seconds); changed = true;
            }
            if let Some(value) = start { ui.label("Début"); changed |= ui.add(egui::DragValue::new(value).speed(0.1).range(0.0..=86400.0)).changed(); }
            if let Some(value) = volume { ui.label("Volume"); changed |= ui.add(egui::DragValue::new(value).speed(0.01).range(0.0..=2.0)).changed(); }
            if let Some(value) = fade_in { ui.label("Fondu entrée"); changed |= ui.add(egui::DragValue::new(value).speed(0.05).range(0.0..=30.0)).changed(); }
            if let Some(value) = fade_out { ui.label("Fondu sortie"); changed |= ui.add(egui::DragValue::new(value).speed(0.05).range(0.0..=30.0)).changed(); }
        });
        changed |= comparison_text_area(ui, "Notes", notes, 56.0);
    });
    changed
}

fn parse_hex_color(value: &str) -> Option<egui::Color32> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 { return None; }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(egui::Color32::from_rgb(red, green, blue))
}

fn media_filter_combo(ui: &mut egui::Ui, label: &str, selected: &mut String, options: &[(&str, &str)]) {
    let selected_label = options.iter().find(|(value, _)| *value == selected).map(|(_, label)| *label).unwrap_or("Tous");
    egui::ComboBox::from_label(label).selected_text(selected_label).show_ui(ui, |ui| {
        for (value, option_label) in options {
            ui.selectable_value(selected, (*value).to_owned(), *option_label);
        }
    });
}

fn media_detail_label(value: &str) -> &'static str {
    match value {
        "brut" => "Brut", "reposte" => "Reposté", "compilation" => "Compilation",
        "spiral-hypnose" => "Spiral / hypnose", "histoire" => "Histoire",
        "trouvee-ailleurs" => "Trouvée ailleurs", "creee-par-toi" => "Créée par toi", _ => "Détail inconnu",
    }
}

fn builtin_compilation_templates() -> Vec<Value> {
    vec![
        json!({"version":1,"id":"quick-cuts","name":"Coupes rapides","kind":"quick-cuts","clipSeconds":1.15,"rhythm":"alternating","transition":"cut"}),
        json!({"version":1,"id":"dynamic-pulse","name":"Rythme dynamique","kind":"dynamic-pulse","clipSeconds":1.65,"rhythm":"build","transition":"flash"}),
        json!({"version":1,"id":"clean-cards","name":"Cartes propres","kind":"clean-cards","clipSeconds":2.25,"rhythm":"steady","transition":"border"}),
    ]
}

fn voice_tts_default_settings() -> BTreeMap<String, i32> {
    voice_tts_profile_settings("natural")
}

fn voice_tts_profile_settings(profile: &str) -> BTreeMap<String, i32> {
    let values = match profile {
        "warm" => [("rate", 0), ("pitch", -4), ("volume", 0), ("bass", 3), ("presence", -1), ("brilliance", -2)],
        "clear" => [("rate", 2), ("pitch", 2), ("volume", 0), ("bass", -1), ("presence", 3), ("brilliance", 2)],
        "dynamic" => [("rate", 8), ("pitch", 3), ("volume", 2), ("bass", 0), ("presence", 2), ("brilliance", 1)],
        _ => [("rate", 2), ("pitch", 0), ("volume", 0), ("bass", 0), ("presence", 0), ("brilliance", 0)],
    };
    values
        .into_iter().map(|(key, value)| (key.to_owned(), value)).collect()
}

fn voice_tts_signature(project_id: &str, result: &Value) -> Option<String> {
    let signature = json!({
        "projectId": project_id,
        "voiceId": result.get("voiceId")?.as_str()?,
        "language": result.get("language")?.as_str()?,
        "profile": result.get("profile")?.as_str()?,
        "settings": result.get("settings")?,
    });
    Some(format!("{:x}", sha2::Sha256::digest(serde_json::to_vec(&signature).ok()?)))
}

fn local_desktop_artifact_path(storage_ref: &str) -> Result<PathBuf, String> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA est absent; impossible de vérifier cet artefact.".to_owned())?;
    validate_desktop_artifact_path(&local_app_data.join("TrackContent").join("Desktop"), storage_ref)
}

fn decode_desktop_artifact_image(storage_ref: &str, expected_sha256: &str) -> Result<(PathBuf, egui::ColorImage), String> {
    const MAX_IMAGE_BYTES: u64 = 20 * 1024 * 1024;
    let path = local_desktop_artifact_path(storage_ref)?;
    let metadata = std::fs::metadata(&path).map_err(|error| format!("Impossible de lire l’image Desktop : {error}"))?;
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio; ouvre le fichier depuis son dossier Desktop.".to_owned());
    }
    let file = std::fs::File::open(&path).map_err(|error| format!("Impossible d’ouvrir l’image Desktop : {error}"))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_IMAGE_BYTES) as usize);
    file.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de charger l’image Desktop : {error}"))?;
    if bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio.".to_owned());
    }
    if !expected_sha256.is_empty() {
        let actual_sha256 = format!("{:x}", Sha256::digest(&bytes));
        if actual_sha256 != expected_sha256 {
            return Err("L’empreinte de l’image ne correspond plus au résultat enregistré.".to_owned());
        }
    }
    Ok((path, decode_desktop_image_bytes(&bytes)?))
}

fn decode_desktop_image_bytes(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;
    const MAX_IMAGE_PIXELS: u64 = 24_000_000;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 20 Mio.".to_owned());
    }
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
        .map_err(|error| format!("Type d’image impossible à détecter : {error}"))?;
    let (width, height) = reader.into_dimensions()
        .map_err(|error| format!("Dimensions d’image illisibles : {error}"))?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MAX_IMAGE_PIXELS {
        return Err("L’image dépasse la limite d’aperçu de 24 mégapixels.".to_owned());
    }
    let decoded = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()
        .map_err(|error| format!("Type d’image impossible à détecter : {error}"))?
        .decode().map_err(|error| format!("Format d’image non pris en charge par l’aperçu natif : {error}"))?;
    let rgba = decoded.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

fn script_stdout_json(run: &Value) -> Option<Value> {
    run.get("logs")?.as_array()?.iter().rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| entry.get("message").and_then(Value::as_str)
            .and_then(|message| serde_json::from_str::<Value>(message.trim()).ok()))
}

fn local_voice_request_metadata(request_path: &str) -> Option<(String, String, Option<String>, String)> {
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    let input_root = local_app_data.join("TrackContent").join("Desktop").join("agent-inputs").canonicalize().ok()?;
    let candidate = PathBuf::from(request_path);
    let info = std::fs::symlink_metadata(&candidate).ok()?;
    if !info.is_file() || info.file_type().is_symlink() || info.len() > 512 * 1024 { return None; }
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(&input_root) { return None; }
    let bytes = std::fs::read(canonical).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let request_id = value.get("request_id").and_then(Value::as_str)?.to_owned();
    let purpose = value.get("purpose").and_then(Value::as_str).unwrap_or("audition");
    if !matches!(purpose, "audition" | "narration") { return None; }
    let approved_audition_id = value.get("approved_audition_request_id").and_then(Value::as_str).map(str::to_owned);
    if (purpose == "narration") != approved_audition_id.is_some() { return None; }
    let request_sha256 = format!("{:x}", sha2::Sha256::digest(&bytes));
    Some((request_id, purpose.to_owned(), approved_audition_id, request_sha256))
}

fn validate_desktop_artifact_path(desktop_root: &std::path::Path, storage_ref: &str) -> Result<PathBuf, String> {
    let desktop_root = desktop_root.canonicalize()
        .map_err(|error| format!("Le dossier Desktop n’est pas accessible : {error}"))?;
    let path = PathBuf::from(storage_ref);
    if !path.is_absolute() {
        return Err("La référence d’artefact n’est pas un chemin absolu.".to_owned());
    }
    let resolved = path.canonicalize()
        .map_err(|error| format!("Le fichier d’artefact est absent ou inaccessible : {error}"))?;
    if !resolved.starts_with(&desktop_root) || !resolved.is_file() {
        return Err("L’artefact doit être un fichier existant dans les données Desktop de Track Content.".to_owned());
    }
    Ok(resolved)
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
        assert_eq!(script_stdout_json(&run).and_then(|value| value.get("format").and_then(Value::as_str).map(str::to_owned)).as_deref(), Some("track-content-audacity-run-files-v1"));
    }

    #[test]
    fn artifact_image_preview_decodes_png_and_rejects_invalid_image_bytes() {
        let pose = &crate::stickman::POSES[0];
        let expected = image::load_from_memory(pose.png).unwrap();
        let preview = decode_desktop_image_bytes(pose.png).unwrap();
        assert_eq!(preview.size, [expected.width() as usize, expected.height() as usize]);
        assert!(decode_desktop_image_bytes(b"not an image").is_err());
    }

    #[test]
    fn artifact_opening_is_limited_to_existing_files_inside_desktop_data() {
        let root = std::env::temp_dir().join(format!("track-content-artifact-{}", uuid::Uuid::new_v4()));
        let desktop = root.join("TrackContent").join("Desktop");
        fs::create_dir_all(&desktop).unwrap();
        let inside = desktop.join("result.json");
        let outside = root.join("outside.json");
        fs::write(&inside, "{}\n").unwrap();
        fs::write(&outside, "{}\n").unwrap();

        assert_eq!(validate_desktop_artifact_path(&desktop, inside.to_str().unwrap()).unwrap(), inside.canonicalize().unwrap());
        assert!(validate_desktop_artifact_path(&desktop, outside.to_str().unwrap()).is_err());
        assert!(validate_desktop_artifact_path(&desktop, desktop.join("missing.json").to_str().unwrap()).is_err());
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
        assert_eq!(voice_tts_signature("project-a", &audition).as_deref(), Some(signature.as_str()));
        assert_ne!(voice_tts_signature("project-b", &audition).as_deref(), Some(signature.as_str()));
        let changed_voice = json!({"voiceId":"fr-FR-RemyMultilingualNeural","language":"fr","profile":"natural","settings":audition["settings"]});
        assert_ne!(voice_tts_signature("project-a", &changed_voice).as_deref(), Some(signature.as_str()));
        let changed_settings = json!({"voiceId":"fr-FR-VivienneMultilingualNeural","language":"fr","profile":"natural","settings":{"rate":4}});
        assert_ne!(voice_tts_signature("project-a", &changed_settings).as_deref(), Some(signature.as_str()));
    }
}

impl TrackContentApp {
    pub fn new() -> Self {
        let mut app = match catalog::load_recipes() {
            Ok(recipes) => Self {
                recipes, selected_recipe: 0, screen: Screen::Home,
                selected_tool_id: "speech".to_owned(), selected_reference_id: "stickman-mocap".to_owned(),
                module_search: String::new(), module_action_id: String::new(), project_id: String::new(), draft_id: String::new(),
                dossier_store: None, dossier_initialized: false, dossier_entries: Vec::new(), dossier_selected_id: String::new(),
                dossier_view: None, dossier_active_document: "Info.md".to_owned(), dossier_users_draft: String::new(),
                dossier_export_path: String::new(), dossier_conflict: None, dossier_search: String::new(), dossier_group_by_type: false,
                dossier_import_path: String::new(), dossier_import_preview: None, dossier_import_report: None, dossier_create_preview: None,
                dossier_reference_name: String::new(), dossier_reference_content: String::new(),
                dossier_error: None, dossier_notice: None,
                projects: Vec::new(),
                d1_source_path: String::new(), d1_preview: None, d1_report: None,
                browser_export_path: String::new(), browser_preview: None, browser_report: None,
                selected_pose_index: 1, selected_stickman_preset: 0, pose_texture: None, stickman_player: StickmanPlayer::default(), artifact_video_preview_name: None, artifact_image_preview: None,
                artifact_audio_preview_name: None, artifact_audio_preview_loading: false, artifact_audio_preview_receiver: None,
                artifact_audio_preview_wav_path: None, artifact_audio_preview_error: None, artifact_audio_preview_notice: None,
                artifact_audio_player: crate::audio_preview::AudioPlayer::default(), exported_resource_path: None,
                project_title: String::new(), brief: String::new(), input_values: BTreeMap::new(),
                review_notes: BTreeMap::new(),
                current_plan: None, history: Vec::new(), operations_search: String::new(), operations_status: "Tous".to_owned(), operations: Vec::new(), artifacts: Vec::new(), error: None, notice: None,
                worker_rx: None, worker_active: false,
                script_bridge: None, script_catalog: Vec::new(), script_history: Vec::new(), script_search: String::new(), script_selected_id: String::new(),
                script_inputs: BTreeMap::new(), script_plan: None, script_run: None, script_pending_approval: None, script_write_confirmed: false,
                script_catalog_requested: false, script_next_status_poll: Instant::now(),
                capture_sources_report: None, capture_sources_loaded_project_id: String::new(),
                capture_sources_selected_media_id: String::new(), capture_sources_loading: false,
                capcut_audit_report: None, capcut_audit_report_path: None, capcut_audit_loading: false,
                capcut_audit_started_at: None, capcut_audit_requested_context: None,
                capcut_audit_error: None, capcut_audit_notice: None,
                capcut_history_search: String::new(),
                capcut_templates: Vec::new(), capcut_templates_loaded: false,
                capcut_template_name: String::new(), capcut_template_steps: vec!["fondu-panneau".to_owned()],
                capcut_editing_template_id: String::new(), capcut_pending_template_delete: String::new(),
                capcut_cut_selected: 1, capcut_cut_note: String::new(), capcut_cut_notes: BTreeMap::new(), capcut_notes_scope: String::new(),
                capcut_preview_loading: false, capcut_preview_started_at: None, capcut_preview_context: None,
                capcut_preview_paths: None, capcut_preview_textures: None, capcut_preview_error: None,
                capture_report: None, capture_report_path: None, capture_loaded_run_id: String::new(), capture_selected_sheet: 0,
                capture_preview: None, capture_result_error: None,
                capture_result_notice: None,
                caption_conversion_result: None, caption_conversion_report_path: None,
                caption_conversion_backup_path: None, caption_conversion_loaded_run_id: String::new(),
                caption_conversion_result_error: None,
                dynamic_text_draft: crate::dynamic_text::Draft::default(), dynamic_text_loaded_project_id: String::new(),
                dynamic_text_error: None, dynamic_text_notice: None, dynamic_text_artifacts: Vec::new(),
                dynamic_text_quality: "preview".to_owned(), dynamic_text_request_path: None,
                dynamic_text_request_id: String::new(), dynamic_text_preflight: None, dynamic_text_registered_run_id: String::new(),
                quiz_video_draft: crate::quiz_video::Draft::default(), quiz_video_loaded_project_id: String::new(),
                quiz_video_error: None, quiz_video_notice: None, quiz_video_artifacts: Vec::new(), quiz_video_render_loaded_run_id: String::new(),
                visual_variation_report: None, visual_variation_preflight: None, visual_variation_selected_ids: BTreeSet::new(),
                visual_variation_loaded_project_id: String::new(), visual_variation_registered_run_id: String::new(),
                visual_variation_pending_copy: None, visual_variation_error: None, visual_variation_notice: None,
                frame_animation_loaded_project_id: String::new(), frame_animation_report: None, frame_animation_preflight: None,
                frame_animation_selected_ids: BTreeSet::new(), frame_animation_session: None, frame_animation_render: None,
                frame_animation_insert_result: None, frame_animation_templates: crate::frame_animation::FrameAnimationTemplate::builtins(),
                frame_animation_template: crate::frame_animation::FrameAnimationTemplate::builtins()[0].clone(),
                frame_animation_mode: "single".to_owned(), frame_animation_capture_density: "auto".to_owned(),
                frame_animation_capture_count: 30, frame_animation_duration: 5, frame_animation_audio: false,
                frame_animation_insert_at: "end".to_owned(), frame_animation_insert_time: 0.0,
                frame_animation_output_title: String::new(), frame_animation_selected_capture: 0,
                frame_animation_capture_artifacts: Vec::new(), frame_animation_registered_run_id: String::new(),
                frame_animation_pending_copy: None, frame_animation_error: None, frame_animation_notice: None,
                frame_animation_import_path: String::new(), frame_animation_export_path: String::new(),
                frame_animation_save_path: String::new(), frame_animation_preview: None,
                compilation_loaded_project_id: String::new(), compilation_report: None, compilation_preflight: None,
                compilation_selected_ids: Vec::new(), compilation_templates: builtin_compilation_templates(),
                compilation_template: builtin_compilation_templates()[0].clone(), compilation_duration: 30,
                compilation_output_title: String::new(), compilation_job: None, compilation_job_poll_at: Instant::now(), compilation_registered_run_id: String::new(),
                compilation_pending_copy: None, compilation_error: None, compilation_notice: None,
                hyperframes_registered_run_id: String::new(), hyperframes_error: None, hyperframes_notice: None,
                hyperframes_progress: None, hyperframes_progress_poll_at: Instant::now(),
                voice_tts_text: String::new(), voice_tts_purpose: "audition".to_owned(), voice_tts_approved_audition_request_id: None,
                voice_tts_language: "auto".to_owned(), voice_tts_voice: "male".to_owned(),
                voice_tts_profile: "natural".to_owned(), voice_tts_settings: voice_tts_default_settings(),
                voice_tts_loaded_project_id: String::new(), voice_tts_request_path: None, voice_tts_request_id: String::new(), voice_tts_request_sha256: String::new(),
                voice_tts_request_stale: false,
                voice_tts_preflight: None, voice_tts_result: None, voice_tts_audition_result: None,
                voice_tts_audition_opened_request_id: None, voice_tts_approved_signature: None, voice_tts_registered_runs: BTreeSet::new(),
                voice_tts_artifacts: Vec::new(), voice_tts_error: None, voice_tts_notice: None, voice_tts_export_path: String::new(),
                speech_review: crate::speech::ReviewRequest::empty(), speech_import_path: String::new(), speech_search: String::new(), speech_error: None, speech_notice: None,
                speech_sources: Vec::new(), speech_selected_media_id: String::new(), speech_loaded_context: String::new(), speech_preflight: None, speech_registered_runs: BTreeSet::new(),
                media_records: Vec::new(), media_loaded_project_id: String::new(), media_loaded_revision: 0,
                media_dirty: false, media_error: None, media_notice: None,
                media_origin_filter: "all".to_owned(), media_classification_filter: "all".to_owned(),
                media_detail_filter: "all".to_owned(), media_surface_filter: "all".to_owned(), media_treatment_filter: "all".to_owned(),
                vectorize_sources_report: None, vectorize_loaded_project_id: String::new(), vectorize_selected_media_id: String::new(),
                vectorize_profile: "illustration-couleur".to_owned(), vectorize_prompt: String::new(),
                vectorize_preview: None, vectorize_error: None, vectorize_notice: None, vectorize_loading: false, vectorize_request_started_at: None,
                vectorize_preflight: None,
                vectorize_job_id: String::new(), vectorize_result: None, vectorize_registered_runs: BTreeSet::new(),
                vectorize_progress: None, vectorize_progress_poll_at: Instant::now(),
                comparison: crate::comparison::Workspace::default(),
                comparison_probe_rx: None, comparison_probe_running: None,
                comparison_probe_cancel: None, comparison_probe_progress: None,
                motion_workspace: crate::motion::Workspace::default(),
            },
            Err(error) => Self {
                recipes: Vec::new(), selected_recipe: 0, screen: Screen::Home,
                selected_tool_id: "speech".to_owned(), selected_reference_id: "stickman-mocap".to_owned(),
                module_search: String::new(), module_action_id: String::new(), project_id: String::new(), draft_id: String::new(),
                dossier_store: None, dossier_initialized: false, dossier_entries: Vec::new(), dossier_selected_id: String::new(),
                dossier_view: None, dossier_active_document: "Info.md".to_owned(), dossier_users_draft: String::new(),
                dossier_export_path: String::new(), dossier_conflict: None, dossier_search: String::new(), dossier_group_by_type: false,
                dossier_import_path: String::new(), dossier_import_preview: None, dossier_import_report: None, dossier_create_preview: None,
                dossier_reference_name: String::new(), dossier_reference_content: String::new(),
                dossier_error: None, dossier_notice: None,
                projects: Vec::new(),
                d1_source_path: String::new(), d1_preview: None, d1_report: None,
                browser_export_path: String::new(), browser_preview: None, browser_report: None,
                selected_pose_index: 1, selected_stickman_preset: 0, pose_texture: None, stickman_player: StickmanPlayer::default(), artifact_video_preview_name: None, artifact_image_preview: None,
                artifact_audio_preview_name: None, artifact_audio_preview_loading: false, artifact_audio_preview_receiver: None,
                artifact_audio_preview_wav_path: None, artifact_audio_preview_error: None, artifact_audio_preview_notice: None,
                artifact_audio_player: crate::audio_preview::AudioPlayer::default(), exported_resource_path: None,
                project_title: String::new(), brief: String::new(), input_values: BTreeMap::new(),
                review_notes: BTreeMap::new(),
                current_plan: None, history: Vec::new(), operations_search: String::new(), operations_status: "Tous".to_owned(), operations: Vec::new(), artifacts: Vec::new(), error: Some(error), notice: None,
                worker_rx: None, worker_active: false,
                script_bridge: None, script_catalog: Vec::new(), script_history: Vec::new(), script_search: String::new(), script_selected_id: String::new(),
                script_inputs: BTreeMap::new(), script_plan: None, script_run: None, script_pending_approval: None, script_write_confirmed: false,
                script_catalog_requested: false, script_next_status_poll: Instant::now(),
                capture_sources_report: None, capture_sources_loaded_project_id: String::new(),
                capture_sources_selected_media_id: String::new(), capture_sources_loading: false,
                capcut_audit_report: None, capcut_audit_report_path: None, capcut_audit_loading: false,
                capcut_audit_started_at: None, capcut_audit_requested_context: None,
                capcut_audit_error: None, capcut_audit_notice: None,
                capcut_history_search: String::new(),
                capcut_templates: Vec::new(), capcut_templates_loaded: false,
                capcut_template_name: String::new(), capcut_template_steps: vec!["fondu-panneau".to_owned()],
                capcut_editing_template_id: String::new(), capcut_pending_template_delete: String::new(),
                capcut_cut_selected: 1, capcut_cut_note: String::new(), capcut_cut_notes: BTreeMap::new(), capcut_notes_scope: String::new(),
                capcut_preview_loading: false, capcut_preview_started_at: None, capcut_preview_context: None,
                capcut_preview_paths: None, capcut_preview_textures: None, capcut_preview_error: None,
                capture_report: None, capture_report_path: None, capture_loaded_run_id: String::new(), capture_selected_sheet: 0,
                capture_preview: None, capture_result_error: None,
                capture_result_notice: None,
                caption_conversion_result: None, caption_conversion_report_path: None,
                caption_conversion_backup_path: None, caption_conversion_loaded_run_id: String::new(),
                caption_conversion_result_error: None,
                dynamic_text_draft: crate::dynamic_text::Draft::default(), dynamic_text_loaded_project_id: String::new(),
                dynamic_text_error: None, dynamic_text_notice: None, dynamic_text_artifacts: Vec::new(),
                dynamic_text_quality: "preview".to_owned(), dynamic_text_request_path: None,
                dynamic_text_request_id: String::new(), dynamic_text_preflight: None, dynamic_text_registered_run_id: String::new(),
                quiz_video_draft: crate::quiz_video::Draft::default(), quiz_video_loaded_project_id: String::new(),
                quiz_video_error: None, quiz_video_notice: None, quiz_video_artifacts: Vec::new(), quiz_video_render_loaded_run_id: String::new(),
                visual_variation_report: None, visual_variation_preflight: None, visual_variation_selected_ids: BTreeSet::new(),
                visual_variation_loaded_project_id: String::new(), visual_variation_registered_run_id: String::new(),
                visual_variation_pending_copy: None, visual_variation_error: None, visual_variation_notice: None,
                frame_animation_loaded_project_id: String::new(), frame_animation_report: None, frame_animation_preflight: None,
                frame_animation_selected_ids: BTreeSet::new(), frame_animation_session: None, frame_animation_render: None,
                frame_animation_insert_result: None, frame_animation_templates: crate::frame_animation::FrameAnimationTemplate::builtins(),
                frame_animation_template: crate::frame_animation::FrameAnimationTemplate::builtins()[0].clone(),
                frame_animation_mode: "single".to_owned(), frame_animation_capture_density: "auto".to_owned(),
                frame_animation_capture_count: 30, frame_animation_duration: 5, frame_animation_audio: false,
                frame_animation_insert_at: "end".to_owned(), frame_animation_insert_time: 0.0,
                frame_animation_output_title: String::new(), frame_animation_selected_capture: 0,
                frame_animation_capture_artifacts: Vec::new(), frame_animation_registered_run_id: String::new(),
                frame_animation_pending_copy: None, frame_animation_error: None, frame_animation_notice: None,
                frame_animation_import_path: String::new(), frame_animation_export_path: String::new(),
                frame_animation_save_path: String::new(), frame_animation_preview: None,
                compilation_loaded_project_id: String::new(), compilation_report: None, compilation_preflight: None,
                compilation_selected_ids: Vec::new(), compilation_templates: builtin_compilation_templates(),
                compilation_template: builtin_compilation_templates()[0].clone(), compilation_duration: 30,
                compilation_output_title: String::new(), compilation_job: None, compilation_job_poll_at: Instant::now(), compilation_registered_run_id: String::new(),
                compilation_pending_copy: None, compilation_error: None, compilation_notice: None,
                hyperframes_registered_run_id: String::new(), hyperframes_error: None, hyperframes_notice: None,
                hyperframes_progress: None, hyperframes_progress_poll_at: Instant::now(),
                voice_tts_text: String::new(), voice_tts_purpose: "audition".to_owned(), voice_tts_approved_audition_request_id: None,
                voice_tts_language: "auto".to_owned(), voice_tts_voice: "male".to_owned(),
                voice_tts_profile: "natural".to_owned(), voice_tts_settings: voice_tts_default_settings(),
                voice_tts_loaded_project_id: String::new(), voice_tts_request_path: None, voice_tts_request_id: String::new(), voice_tts_request_sha256: String::new(),
                voice_tts_request_stale: false,
                voice_tts_preflight: None, voice_tts_result: None, voice_tts_audition_result: None,
                voice_tts_audition_opened_request_id: None, voice_tts_approved_signature: None, voice_tts_registered_runs: BTreeSet::new(),
                voice_tts_artifacts: Vec::new(), voice_tts_error: None, voice_tts_notice: None, voice_tts_export_path: String::new(),
                speech_review: crate::speech::ReviewRequest::empty(), speech_import_path: String::new(), speech_search: String::new(), speech_error: None, speech_notice: None,
                speech_sources: Vec::new(), speech_selected_media_id: String::new(), speech_loaded_context: String::new(), speech_preflight: None, speech_registered_runs: BTreeSet::new(),
                media_records: Vec::new(), media_loaded_project_id: String::new(), media_loaded_revision: 0,
                media_dirty: false, media_error: None, media_notice: None,
                media_origin_filter: "all".to_owned(), media_classification_filter: "all".to_owned(),
                media_detail_filter: "all".to_owned(), media_surface_filter: "all".to_owned(), media_treatment_filter: "all".to_owned(),
                vectorize_sources_report: None, vectorize_loaded_project_id: String::new(), vectorize_selected_media_id: String::new(),
                vectorize_profile: "illustration-couleur".to_owned(), vectorize_prompt: String::new(),
                vectorize_preview: None, vectorize_error: None, vectorize_notice: None, vectorize_loading: false, vectorize_request_started_at: None,
                vectorize_preflight: None,
                vectorize_job_id: String::new(), vectorize_result: None, vectorize_registered_runs: BTreeSet::new(),
                vectorize_progress: None, vectorize_progress_poll_at: Instant::now(),
                comparison: crate::comparison::Workspace::default(),
                comparison_probe_rx: None, comparison_probe_running: None,
                comparison_probe_cancel: None, comparison_probe_progress: None,
                motion_workspace: crate::motion::Workspace::default(),
            },
        };
        match Database::open().and_then(|mut database| database.recover_interrupted()) {
            Ok(0) => {}
            Ok(count) => app.notice = Some(format!("{count} exécution(s) interrompue(s) récupérée(s). Relance les contrôles pour les reprendre.")),
            Err(error) if app.error.is_none() => app.error = Some(error),
            Err(_) => {}
        }
        match Database::open() {
            Ok(database) => {
                match database.list_projects() {
                    Ok(projects) => app.projects = projects,
                    Err(error) if app.error.is_none() => app.error = Some(error),
                    Err(_) => {}
                }
                match database.setting_text("active_project_id") {
                    Ok(Some(project_id)) => {
                        if let Some(project) = app.projects.iter().find(|item| item.project_id == project_id) {
                            app.project_id = project.project_id.clone();
                            app.draft_id = project.draft_id.clone().unwrap_or_default();
                            app.project_title = project.title.clone();
                        }
                    }
                    Ok(None) => {}
                    Err(error) if app.error.is_none() => app.error = Some(error),
                    Err(_) => {}
                }
            }
            Err(error) if app.error.is_none() => app.error = Some(error),
            Err(_) => {}
        }
        match crate::script_bridge::ScriptBridge::start() {
            Ok(bridge) => {
                app.script_bridge = Some(bridge);
            }
            Err(error) => app.notice = Some(format!("Le registre des scripts agents n’est pas disponible : {error}")),
        }
        app
    }

    fn selected_recipe(&self) -> Option<RecipeManifest> {
        self.recipes.get(self.selected_recipe).cloned()
    }

    fn create_plan(&mut self) {
        self.error = None;
        self.notice = None;
        let Some(recipe) = self.selected_recipe() else {
            self.error = Some("Le catalogue ne contient aucune recette.".to_owned());
            return;
        };
        match planner::build_plan(&recipe, &self.project_title, &self.brief, &self.input_values) {
            Ok(plan) => match Database::open().and_then(|mut database| database.save_plan(&plan)) {
                Ok(()) => {
                    self.notice = Some("Le plan a été enregistré sur cet ordinateur.".to_owned());
                    self.current_plan = Some(plan);
                    self.review_notes.clear();
                }
                Err(error) => self.error = Some(error),
            },
            Err(error) => self.error = Some(error),
        }
    }

    fn start_checks(&mut self) {
        self.error = None;
        self.notice = None;
        let Some(plan) = self.current_plan.clone() else {
            self.error = Some("Construis ou ouvre un plan avant de lancer les contrôles.".to_owned());
            return;
        };
        if !plan.tasks.iter().any(|task| task.local_operation.is_some()) {
            self.notice = Some("Cette recette ne contient pas encore d’opération locale automatisée.".to_owned());
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.worker_rx = Some(receiver);
        self.worker_active = true;
        self.notice = Some("Les contrôles locaux en lecture seule sont en cours…".to_owned());
        std::thread::spawn(move || {
            let result = worker::execute_local_checks(plan);
            let _ = sender.send(result);
        });
    }

    fn poll_worker(&mut self) {
        let Some(receiver) = self.worker_rx.take() else { return; };
        match receiver.try_recv() {
            Ok(Ok(plan)) => {
                let failed = plan.status == "checks_failed";
                self.current_plan = Some(plan);
                self.worker_active = false;
                self.notice = Some(if failed {
                    "Les contrôles sont terminés avec au moins une étape en échec; consulte le détail sous chaque tâche.".to_owned()
                } else {
                    "Les contrôles locaux sont terminés. Les étapes nécessitant un agent restent en attente.".to_owned()
                });
            }
            Ok(Err(error)) => {
                self.worker_active = false;
                self.error = Some(error);
            }
            Err(TryRecvError::Empty) => self.worker_rx = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.worker_active = false;
                self.error = Some("Le worker s’est arrêté avant de transmettre son état.".to_owned());
            }
        }
    }

    fn refresh_history(&mut self) {
        self.error = None;
        match Database::open().and_then(|database| database.recent_runs()) {
            Ok(history) => self.history = history,
            Err(error) => self.error = Some(error),
        }
    }

    fn refresh_operations(&mut self) {
        self.refresh_history();
        self.script_history.clear();
        if self.project_id.trim().is_empty() {
            self.operations.clear();
            self.artifacts.clear();
        } else {
            match Database::open().and_then(|database| Ok((
                database.list_operations(&self.project_id)?,
                database.list_artifacts(&self.project_id)?,
            ))) {
                Ok((operations, artifacts)) => {
                    self.operations = operations;
                    self.artifacts = artifacts;
                }
                Err(error) => self.error = Some(error),
            }
        }
        self.send_script_request("scripts.history", "runs", json!({
            "project_id": if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() }
        }));
    }

    fn refresh_projects(&mut self) {
        match Database::open().and_then(|database| database.list_projects()) {
            Ok(projects) => {
                self.projects = projects;
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn activate_project(&mut self, project: &NativeProjectSummary) {
        let project_id = project.project_id.clone();
        let draft_id = project.draft_id.clone().unwrap_or_default();
        match Database::open().and_then(|mut database| database.set_setting_text("active_project_id", &project_id)) {
            Ok(()) => {
                self.project_id = project_id;
                self.draft_id = draft_id;
                self.project_title = project.title.clone();
                self.notice = Some(format!("Projet actif : {} · liaison CapCut {}.", project.title, if self.draft_id.is_empty() { "absente" } else { "vérifiée" }));
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn preview_d1_import(&mut self) {
        self.error = None;
        self.d1_report = None;
        if self.d1_source_path.trim().is_empty() {
            self.error = Some("Choisis le fichier de la base D1 locale.".to_owned());
            self.d1_preview = None;
            return;
        }
        let source_path = PathBuf::from(self.d1_source_path.trim());
        match Database::open().and_then(|database| database.preview_d1_import(&source_path)) {
            Ok(preview) => {
                self.notice = Some(format!("Aperçu prêt : {} projets, {} nouveaux, {} divergences, {} liaisons CapCut bloquées.", preview.project_count, preview.new_projects, preview.local_conflicts, preview.blocked_links));
                self.d1_preview = Some(preview);
            }
            Err(error) => { self.d1_preview = None; self.error = Some(error); }
        }
    }

    fn apply_d1_import(&mut self) {
        let Some(preview) = self.d1_preview.clone() else { return; };
        self.error = None;
        let source_path = PathBuf::from(self.d1_source_path.trim());
        match Database::open().and_then(|mut database| database.apply_d1_import(&source_path, &preview.source_fingerprint)) {
            Ok(report) => {
                self.notice = Some(format!("Décision d’import enregistrée : {} projets, {} révisions, {} liaisons.", report.projects_imported, report.revisions_added, report.links_added));
                self.d1_report = Some(report);
                self.d1_preview = None;
                self.refresh_projects();
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn preview_browser_import(&mut self) {
        self.error = None;
        self.browser_report = None;
        if self.browser_export_path.trim().is_empty() {
            self.error = Some("Choisis le JSON exporté depuis l’ancien /tools.".to_owned());
            self.browser_preview = None;
            return;
        }
        let path = PathBuf::from(self.browser_export_path.trim());
        match Database::open().and_then(|database| database.preview_browser_import(&path)) {
            Ok(preview) => {
                self.notice = Some(format!("Export prêt à examiner : {} clés localStorage, {} enregistrements IndexedDB, {} versions projet.", preview.local_storage_key_count, preview.indexed_record_count, preview.project_versions_found));
                self.browser_preview = Some(preview);
            }
            Err(error) => { self.browser_preview = None; self.error = Some(error); }
        }
    }

    fn apply_browser_import(&mut self) {
        let Some(preview) = self.browser_preview.clone() else { return; };
        self.error = None;
        let path = PathBuf::from(self.browser_export_path.trim());
        match Database::open().and_then(|mut database| database.apply_browser_import(&path, &preview.source_fingerprint)) {
            Ok(report) => {
                self.notice = Some(format!("Archive navigateur conservée dans Desktop : {} entrées, {} exécutions intégrées, {} exécutions à vérifier, {} fichiers médias.", report.storage_entries_imported, report.tool_runs_imported, report.blocked_tool_runs, report.binary_files_imported));
                self.browser_report = Some(report);
                self.browser_preview = None;
                self.refresh_projects();
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn decide_review(&mut self, task_id: &str, approved: bool) {
        let Some(run_id) = self.current_plan.as_ref().map(|plan| plan.run_id.clone()) else { return; };
        let note = self.review_notes.get(task_id).cloned().unwrap_or_default();
        match Database::open().and_then(|mut database| database.decide_human_review(&run_id, task_id, approved, &note)) {
            Ok(plan) => {
                self.current_plan = Some(plan);
                self.notice = Some(if approved {
                    "Plan approuvé et décision enregistrée. Aucun montage n’a été exécuté.".to_owned()
                } else {
                    "Cette version est refusée et le plan est bloqué. La note a été enregistrée.".to_owned()
                });
                self.error = None;
                self.refresh_history();
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn open_run(&mut self, run_id: &str) {
        match Database::open().and_then(|database| database.load_plan(run_id)) {
            Ok(plan) => {
                self.project_title = plan.project_title.clone();
                self.brief = plan.brief.clone();
                if let Some(index) = self.recipes.iter().position(|recipe| recipe.id == plan.recipe_id) {
                    self.selected_recipe = index;
                }
                self.input_values = plan.inputs.clone();
                self.review_notes.clear();
                self.current_plan = Some(plan);
                self.screen = Screen::Production;
                self.error = None;
                self.notice = Some("Plan chargé depuis l’historique.".to_owned());
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn reload_current_run(&mut self, run_id: &str) {
        match Database::open().and_then(|database| database.load_plan(run_id)) {
            Ok(plan) => {
                self.current_plan = Some(plan);
                self.error = None;
                self.notice = Some("Plan rechargé depuis la base locale.".to_owned());
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("navigation").exact_width(236.0).resizable(false).show(ctx, |ui| {
            ui.add_space(12.0);
            ui.heading("TRACK CONTENT");
            ui.label("Desktop · production locale");
            ui.add_space(16.0);
            if ui.selectable_label(self.screen == Screen::Home, "Accueil agents").clicked() {
                self.screen = Screen::Home;
            }
            if ui.selectable_label(self.screen == Screen::Projects, "Projets et import").clicked() {
                self.screen = Screen::Projects;
                self.refresh_projects();
            }
            if ui.selectable_label(self.screen == Screen::Import, "Importer les projets").clicked() {
                self.screen = Screen::Import;
            }
            if ui.selectable_label(self.screen == Screen::Production, "Nouvelle production").clicked() {
                self.screen = Screen::Production;
            }
            if ui.selectable_label(self.screen == Screen::History, "Opérations et résultats").clicked() {
                self.screen = Screen::History;
                self.refresh_operations();
            }
            ui.add_space(10.0);
            ui.separator();
            ui.small("MODULES · /TOOLS");
            egui::ScrollArea::vertical().max_height(390.0).show(ui, |ui| {
                for module in crate::tool_catalog::MODULES {
                    let selected = self.screen == Screen::Module && self.selected_tool_id == module.id;
                    if ui.selectable_label(selected, module.title).clicked() {
                        self.selected_tool_id = module.id.to_owned();
                        self.screen = Screen::Module;
                    }
                }
                ui.separator();
                ui.small("RESSOURCES STICKMAN");
                for page in crate::tool_catalog::REFERENCE_PAGES {
                    let selected = self.screen == Screen::Reference && self.selected_reference_id == page.id;
                    if ui.selectable_label(selected, page.title).clicked() {
                        self.selected_reference_id = page.id.to_owned();
                        self.screen = Screen::Reference;
                    }
                }
            });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                if let Some(active) = self.projects.iter().find(|project| project.project_id == self.project_id) {
                    ui.small(format!("Projet actif · {}", active.title));
                } else {
                    ui.small("Aucun projet actif");
                }
                ui.small("Rust · egui · SQLite");
            });
        });
    }

    fn home_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Espace de production des agents");
        ui.label("Prépare les plans, garde le contexte projet visible et retrouve directement chaque module de production.");
        ui.add_space(12.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte actif").strong());
            if let Some(active) = self.projects.iter().find(|project| project.project_id == self.project_id) {
                ui.label(format!("{} · projectId {}", active.title, active.project_id));
                ui.label(format!("draftId CapCut : {}", active.draft_id.as_deref().unwrap_or("aucune liaison")));
            } else {
                ui.label("Aucun projet importé ou sélectionné.");
                if ui.button("Importer ou sélectionner un projet →").clicked() { self.screen = Screen::Projects; }
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Projets et import").clicked() { self.screen = Screen::Projects; }
            if ui.button("Créer un plan agent").clicked() { self.screen = Screen::Production; }
            if ui.button("Voir les exécutions").clicked() { self.screen = Screen::History; self.refresh_operations(); }
            if ui.button("Consulter les ressources stickman").clicked() { self.screen = Screen::Reference; }
        });
        ui.add_space(14.0);
        ui.heading("Catalogue des modules");
        ui.add(egui::TextEdit::singleline(&mut self.module_search)
            .desired_width(ui.available_width())
            .hint_text("Rechercher un module, un réglage ou un moteur…"));
        let query = self.module_search.trim().to_lowercase();
        let modules = crate::tool_catalog::MODULES.iter().filter(|module| {
            query.is_empty()
                || module.id.contains(&query)
                || module.title.to_lowercase().contains(&query)
                || module.category.to_lowercase().contains(&query)
                || module.summary.to_lowercase().contains(&query)
                || module.source_component.to_lowercase().contains(&query)
                || module.settings.iter().any(|item| item.to_lowercase().contains(&query))
                || module.preflight.iter().any(|item| item.to_lowercase().contains(&query))
                || module.actions.iter().any(|item| item.to_lowercase().contains(&query))
                || module.outputs.iter().any(|item| item.to_lowercase().contains(&query))
                || module.history_and_errors.iter().any(|item| item.to_lowercase().contains(&query))
                || module.engine.to_lowercase().contains(&query)
        }).collect::<Vec<_>>();
        egui::Grid::new("native-tool-catalog").striped(true).num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            for pair in modules.chunks(2) {
                for module in pair {
                    ui.allocate_ui_with_layout(egui::vec2((ui.available_width() - 12.0) / 2.0, 112.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(module.title);
                                ui.small(module.category);
                            });
                            ui.label(module.summary);
                            if ui.button("Consulter le module →").clicked() {
                                self.selected_tool_id = module.id.to_owned();
                                self.screen = Screen::Module;
                            }
                        });
                    });
                }
                if pair.len() == 1 { ui.label(""); }
                ui.end_row();
            }
        });
        if modules.is_empty() { ui.label("Aucun module ne correspond à la recherche."); }
        ui.add_space(14.0);
        ui.heading("Ressources complémentaires");
        ui.horizontal_wrapped(|ui| {
            for page in crate::tool_catalog::REFERENCE_PAGES {
                if ui.button(format!("{} →", page.title)).clicked() {
                    self.selected_reference_id = page.id.to_owned();
                    self.screen = Screen::Reference;
                }
            }
        });
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("État du portage").strong());
            ui.label("Les recettes éditoriales et la CLI de plans fonctionnent déjà. Le catalogue confirme le périmètre des modules; leurs interfaces, réglages et moteurs restent à porter et à valider avant de pouvoir annoncer la parité complète.");
        });
    }

    fn send_script_request(&mut self, id: &str, command: &str, mut payload: Value) {
        let Some(bridge) = &self.script_bridge else {
            self.error = Some("Le moteur des scripts agents n’est pas disponible dans cette installation.".to_owned());
            return;
        };
        if !payload.is_object() { payload = json!({}); }
        if matches!(command, "plan" | "approve" | "run")
            && matches!(payload.get("script_id").and_then(Value::as_str), Some("capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"))
        {
            let requested_draft = payload.pointer("/inputs/draftId").and_then(Value::as_str).unwrap_or_default();
            let linked_project = self.projects.iter().find(|project| project.project_id == self.project_id);
            let valid = linked_project.is_some_and(|project| {
                project.capcut_title.as_deref() == Some(project.title.as_str())
                    && project.draft_id.as_deref() == Some(requested_draft)
                    && !requested_draft.is_empty()
            });
            if !valid {
                self.error = Some("Action bloquée : le draftId doit être celui de la liaison CapCut exacte du projet actif, avec des titres Studio et CapCut identiques.".to_owned());
                return;
            }
        }
        if matches!(command, "plan" | "approve" | "run")
            && payload.get("script_id").and_then(Value::as_str).is_some_and(|script_id| script_id.starts_with("capcut.visual-variation-"))
        {
            let requested_project = payload.pointer("/inputs/projectId").and_then(Value::as_str).unwrap_or_default();
            let requested_draft = payload.pointer("/inputs/draftId").and_then(Value::as_str).unwrap_or_default();
            let requested_title = payload.pointer("/inputs/projectTitle").and_then(Value::as_str).unwrap_or_default();
            let linked_project = self.projects.iter().find(|project| project.project_id == self.project_id);
            let valid = requested_project == self.project_id && linked_project.is_some_and(|project| {
                project.capcut_title.as_deref() == Some(project.title.as_str())
                    && project.title == requested_title
                    && project.draft_id.as_deref() == Some(requested_draft)
                    && !requested_draft.is_empty()
            });
            if !valid {
                self.visual_variation_error = Some("Action bloquée : choisis un projet natif lié au draftId CapCut exact, avec des titres Studio et CapCut identiques.".to_owned());
                return;
            }
        }
        if matches!(command, "plan" | "approve" | "run")
            && payload.get("script_id").and_then(Value::as_str).is_some_and(|script_id| script_id.starts_with("capcut.compilation-"))
        {
            let requested_project = payload.pointer("/inputs/projectId").and_then(Value::as_str).unwrap_or_default();
            let requested_draft = payload.pointer("/inputs/draftId").and_then(Value::as_str).unwrap_or_default();
            let requested_title = payload.pointer("/inputs/projectTitle").and_then(Value::as_str).unwrap_or_default();
            let linked_project = self.projects.iter().find(|project| project.project_id == self.project_id);
            let valid = requested_project == self.project_id && linked_project.is_some_and(|project| {
                project.capcut_title.as_deref() == Some(project.title.as_str())
                    && project.title == requested_title
                    && project.draft_id.as_deref() == Some(requested_draft)
                    && !requested_draft.is_empty()
            });
            if !valid {
                self.compilation_error = Some("Action bloquée : sélectionne le projectId natif actif et son draftId lié exact avec les titres Studio/CapCut identiques.".to_owned());
                return;
            }
        }
        if matches!(command, "plan" | "approve" | "run")
            && matches!(payload.get("script_id").and_then(Value::as_str), Some("video.dynamic-text-preflight" | "video.dynamic-text-render"))
            && self.projects.iter().all(|project| project.project_id != self.project_id)
        {
            self.dynamic_text_error = Some("Choisis un projet natif existant avant de précontrôler ou rendre un texte dynamique.".to_owned());
            return;
        }
        let object = payload.as_object_mut().expect("objet JSON créé ci-dessus");
        object.insert("id".to_owned(), json!(id));
        object.insert("command".to_owned(), json!(command));
        if matches!(command, "plan" | "approve" | "run") {
            object.insert("project_id".to_owned(), json!(if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() }));
        }
        if matches!(command, "status" | "cancel") && !object.contains_key("project_id") {
            object.insert("project_id".to_owned(), json!(if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() }));
        }
        if let Err(error) = bridge.send(payload) { self.error = Some(error); }
    }

    fn poll_script_bridge(&mut self) {
        let mut responses = Vec::new();
        if let Some(bridge) = &self.script_bridge {
            loop {
                match bridge.try_recv() {
                    Ok(Some(response)) => responses.push(response),
                    Ok(None) => break,
                    Err(error) => { self.error = Some(error); break; }
                }
            }
        }
        for response in responses {
            let id = response.get("id").and_then(Value::as_str).unwrap_or_default();
            if let Some(error) = response.get("error").and_then(Value::as_str) {
                if id == "capcut.audit" {
                    self.capcut_audit_loading = false;
                    let duration_ms = self.capcut_audit_started_at.take()
                        .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                        .unwrap_or_default();
                    let context = self.capcut_audit_requested_context.take();
                    self.capcut_audit_error = Some(error.to_owned());
                    if let Some(context) = context { self.record_capcut_audit_failure(&context, error, duration_ms); }
                    continue;
                }
                if id == "capcut.cut.preview" {
                    self.capcut_preview_loading = false;
                    let context = self.capcut_preview_context.take();
                    let started = self.capcut_preview_started_at.take();
                    self.capcut_preview_error = Some(error.to_owned());
                    if let (Some(context), Some((_, started_at_ms))) = (context, started) {
                        self.record_capcut_preview_failure(&context, error, started_at_ms);
                    }
                    continue;
                }
                if id == "vectorize.sources" {
                    self.vectorize_loading = false;
                    self.vectorize_request_started_at = None;
                    self.vectorize_error = Some(error.to_owned());
                    continue;
                }
                if id == "captures.sources" {
                    self.capture_sources_loading = false;
                    self.capture_result_error = Some(error.to_owned());
                    continue;
                }
                self.error = Some(error.to_owned());
                continue;
            }
            let Some(result) = response.get("result") else { continue };
            match id {
                "capcut.audit" => {
                    self.capcut_audit_loading = false;
                    let duration_ms = self.capcut_audit_started_at.take()
                        .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                        .unwrap_or_default();
                    let context = self.capcut_audit_requested_context.take();
                    let matches_request = context.as_ref().is_some_and(|(project_id, draft_id, title)| {
                        result.get("format").and_then(Value::as_str) == Some("track-content-capcut-control-audit-v1")
                            && result.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
                            && result.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                            && result.get("projectTitle").and_then(Value::as_str) == Some(title.as_str())
                    });
                    if !matches_request {
                        let error = "Le reçu d’audit ne correspond pas au contexte CapCut demandé.";
                        self.capcut_audit_error = Some(error.to_owned());
                        if let Some(context) = context { self.record_capcut_audit_failure(&context, error, duration_ms); }
                        continue;
                    }
                    self.capcut_audit_report = Some(result.clone());
                    self.capcut_audit_error = None;
                    self.record_capcut_audit_operation(result, duration_ms);
                }
                "capcut.cut.preview" => self.record_capcut_preview_result(result),
                "captures.sources" => {
                    self.capture_sources_loading = false;
                    let active = self.projects.iter().find(|project| project.project_id == self.project_id);
                    let result_matches_active = active.is_some_and(|project| {
                        project.capcut_title.as_deref() == Some(project.title.as_str())
                            && project.draft_id.as_deref() == result.get("draftId").and_then(Value::as_str)
                            && project.title == result.get("name").and_then(Value::as_str).unwrap_or_default()
                            && project.project_id == result.get("projectId").and_then(Value::as_str).unwrap_or_default()
                            && self.draft_id == project.draft_id.as_deref().unwrap_or_default()
                    });
                    if !result_matches_active {
                        self.capture_result_error = Some("Résultat ignoré : le projet ou sa liaison CapCut a changé pendant l’inspection.".to_owned());
                        continue;
                    }
                    self.capture_sources_loaded_project_id = format!("{}\u{1f}{}\u{1f}{}", self.project_id,
                        result.get("draftId").and_then(Value::as_str).unwrap_or_default(),
                        result.get("projectTitle").and_then(Value::as_str).unwrap_or_default());
                    self.capture_sources_report = Some(result.clone());
                    let first_available = result.get("media").and_then(Value::as_array).into_iter().flatten()
                        .find(|item| item.get("available").and_then(Value::as_bool) == Some(true))
                        .and_then(|item| item.get("mediaId")).and_then(Value::as_str).map(str::to_owned);
                    self.capture_sources_selected_media_id = first_available.unwrap_or_default();
                    self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
                    self.script_inputs.insert("mediaId".to_owned(), self.capture_sources_selected_media_id.clone());
                    self.capture_preview = None;
                    self.capture_result_error = None;
                    self.capture_result_notice = Some(format!(
                        "{} vidéo(s) CapCut trouvée(s), dont {} exploitable(s).",
                        result.get("media").and_then(Value::as_array).map_or(0, Vec::len),
                        result.get("media").and_then(Value::as_array).into_iter().flatten()
                            .filter(|item| item.get("available").and_then(Value::as_bool) == Some(true)).count()
                    ));
                }
                "vectorize.sources" => {
                    self.vectorize_loading = false;
                    let request_started = self.vectorize_request_started_at.take();
                    let active = self.projects.iter().find(|project| project.project_id == self.project_id);
                    let result_matches_active = active.is_some_and(|project| {
                        project.capcut_title.as_deref() == Some(project.title.as_str())
                            && project.draft_id.as_deref() == result.get("draftId").and_then(Value::as_str)
                            && project.title == result.get("name").and_then(Value::as_str).unwrap_or_default()
                            && project.project_id == result.get("projectId").and_then(Value::as_str).unwrap_or_default()
                            && self.draft_id == project.draft_id.as_deref().unwrap_or_default()
                    });
                    if !result_matches_active {
                        self.vectorize_error = Some("Résultat ignoré : la liaison CapCut ou le projet actif a changé pendant l’inspection.".to_owned());
                        continue;
                    }
                    self.vectorize_sources_report = Some(result.clone());
                    self.vectorize_error = None;
                    let first_photo = result.get("images").and_then(Value::as_array).into_iter().flatten()
                        .find(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
                        .and_then(|image| image.get("mediaId")).and_then(Value::as_str).map(str::to_owned);
                    self.vectorize_selected_media_id = first_photo.unwrap_or_default();
                    self.vectorize_preview = None;
                    self.vectorize_preflight = None;
                    self.script_plan = None;
                    self.script_write_confirmed = false;
                    self.vectorize_notice = Some(format!(
                        "{} image(s) recensée(s) dans le brouillon CapCut lié.",
                        result.get("images").and_then(Value::as_array).into_iter().flatten()
                            .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo")).count()
                    ));
                    if let Some(started) = request_started {
                        self.record_vectorize_sources_operation(result, started.elapsed().as_millis().min(i64::MAX as u128) as i64);
                    }
                }
                "scripts.catalog" => {
                    self.script_catalog = result.get("scripts").and_then(Value::as_array).cloned().unwrap_or_default();
                    if self.script_selected_id.is_empty() {
                        self.script_selected_id = self.script_catalog.first().and_then(|script| script.get("id")).and_then(Value::as_str).unwrap_or_default().to_owned();
                    }
                }
                "scripts.history" => {
                    self.script_history = result.as_array().cloned().unwrap_or_default();
                    for run in self.script_history.clone() {
                        self.process_audacity_script_result(&run);
                        self.process_capcut_transition_script_result(&run);
                    }
                }
                "scripts.plan" | "module-action.plan" => { self.script_plan = Some(result.clone()); self.error = None; }
                "scripts.approve" | "module-action.approve" => {
                    if let Some(mut payload) = self.script_pending_approval.take() {
                        if let Some(approval_id) = result.get("approval_id").cloned() {
                            payload.as_object_mut().expect("la charge utile en attente est un objet").insert("approval_id".to_owned(), approval_id);
                            self.send_script_request("scripts.run", "run", payload);
                        } else {
                            self.error = Some("Le moteur n’a pas produit de reçu de confirmation.".to_owned());
                        }
                    }
                }
                "scripts.run" | "module-action.run" => {
                    self.script_run = Some(result.clone()); self.script_plan = None; self.error = None; self.script_next_status_poll = Instant::now();
                    self.process_dynamic_text_script_result(result);
                    self.process_visual_variation_script_result(result);
                    self.process_compilation_script_result(result);
                    self.process_frame_animation_script_result(result);
                    self.process_voice_tts_script_result(result);
                    self.process_hyperframes_script_result(result);
                    self.process_speech_script_result(result);
                    self.process_vectorize_script_result(result);
                    self.process_audacity_script_result(result);
                    self.process_capcut_transition_script_result(result);
                }
                "scripts.status" | "scripts.cancel" | "module-action.status" | "module-action.cancel" => {
                    if !result.is_null() { self.script_run = Some(result.clone()); }
                    if matches!(id, "scripts.status" | "module-action.status") && result.get("status").and_then(Value::as_str).is_some_and(|status| !matches!(status, "queued" | "running")) {
                        self.process_dynamic_text_script_result(result);
                        self.process_visual_variation_script_result(result);
                        self.process_compilation_script_result(result);
                        self.process_frame_animation_script_result(result);
                        self.process_voice_tts_script_result(result);
                        self.process_hyperframes_script_result(result);
                        self.process_speech_script_result(result);
                        self.process_vectorize_script_result(result);
                        self.process_audacity_script_result(result);
                        self.process_capcut_transition_script_result(result);
                        let project_id = result.get("projectId").and_then(Value::as_str).unwrap_or("desktop-global");
                        self.send_script_request("scripts.history", "runs", json!({"project_id": project_id}));
                    }
                    if matches!(id, "scripts.cancel" | "module-action.cancel") { self.notice = Some("Annulation demandée au moteur. Le processus termine son nettoyage.".to_owned()); }
                }
                _ => {}
            }
        }

        let active_run = self.script_run.as_ref().and_then(|run| {
            let status = run.get("status")?.as_str()?;
            if matches!(status, "queued" | "running") {
                Some((run.get("runId")?.as_str()?.to_owned(), run.get("projectId")?.as_str()?.to_owned()))
            } else { None }
        });
        if let Some((run_id, project_id)) = active_run {
            if Instant::now() >= self.script_next_status_poll {
                self.send_script_request("scripts.status", "status", json!({"run_id": run_id, "project_id": project_id}));
                self.script_next_status_poll = Instant::now() + Duration::from_millis(800);
            }
        }
    }

    fn script_module_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Scripts agents");
        ui.label("Catalogue allowlisté, paramètres déclarés et même ordonnanceur partagé que les commandes du projet.");
        ui.small(format!("projectId actif : {} · aucun shell libre", if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }));
        if !self.script_catalog_requested {
            self.script_catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }}));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(egui::TextEdit::singleline(&mut self.script_search).hint_text("nom, famille, commande…").desired_width(360.0));
            if ui.button("Actualiser le registre").clicked() { self.send_script_request("scripts.catalog", "catalog", json!({})); }
        });
        let search = self.script_search.trim().to_lowercase();
        let filtered: Vec<Value> = self.script_catalog.iter().filter(|script| {
            search.is_empty() || ["id", "name", "family", "description", "entrypoint"].iter().filter_map(|key| script.get(*key).and_then(Value::as_str)).any(|value| value.to_lowercase().contains(&search))
        }).take(100).cloned().collect();
        ui.group(|ui| {
            ui.label(egui::RichText::new(format!("Registre · {} résultat(s)", filtered.len())).strong());
            egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                for script in &filtered {
                    let id = script.get("id").and_then(Value::as_str).unwrap_or_default();
                    let name = script.get("name").and_then(Value::as_str).unwrap_or(id);
                    let family = script.get("family").and_then(Value::as_str).unwrap_or("");
                    let risk = script.get("risk").and_then(Value::as_str).unwrap_or("unknown");
                    if ui.selectable_label(self.script_selected_id == id, format!("{name}  ·  {family}  ·  {risk}  ·  {id}")).clicked() && self.script_selected_id != id {
                        self.script_selected_id = id.to_owned();
                        self.script_inputs.clear();
                        self.script_plan = None;
                        self.script_write_confirmed = false;
                    }
                }
            });
        });

        let selected = self.script_catalog.iter().find(|script| script.get("id").and_then(Value::as_str) == Some(self.script_selected_id.as_str())).cloned();
        if let Some(script) = selected {
            let name = script.get("name").and_then(Value::as_str).unwrap_or(&self.script_selected_id).to_owned();
            let risk = script.get("risk").and_then(Value::as_str).unwrap_or("unknown").to_owned();
            ui.add_space(8.0);
            ui.heading(name);
            if let Some(description) = script.get("description").and_then(Value::as_str) { ui.label(description); }
            ui.small(format!("{} · risque {} · durée estimée {} s · réversible : {}", script.get("language").and_then(Value::as_str).unwrap_or("runtime"), risk, script.get("estimatedDurationSeconds").and_then(Value::as_u64).unwrap_or(0), script.get("reversible").and_then(Value::as_bool).unwrap_or(false)));
            if let Some(resources) = script.get("resources") { ui.small(format!("Ressources demandées : {}", resources)); }
            ui.add_space(6.0);

            if let Some(inputs) = script.get("inputs").and_then(Value::as_array) {
                ui.label(egui::RichText::new("Paramètres").strong());
                for definition in inputs {
                    let id = definition.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
                    if id.is_empty() { continue; }
                    let label = definition.get("label").and_then(Value::as_str).unwrap_or(&id).to_owned();
                    let required = definition.get("required").and_then(Value::as_bool).unwrap_or(false);
                    let placeholder = definition.get("placeholder").and_then(Value::as_str).unwrap_or("").to_owned();
                    let input_type = definition.get("type").and_then(Value::as_str).unwrap_or("text").to_owned();
                    let locked_draft = (id == "draftId" && matches!(self.script_selected_id.as_str(), "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"))
                        .then(|| self.draft_id.clone());
                    let initial_value = locked_draft.clone().unwrap_or_else(|| if input_type == "choice" { placeholder.clone() } else { String::new() });
                    let value = self.script_inputs.entry(id.clone()).or_insert(initial_value);
                    if let Some(linked_draft) = locked_draft {
                        *value = linked_draft.clone();
                        ui.horizontal(|ui| {
                            ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                            ui.monospace(if linked_draft.is_empty() { "Aucune liaison CapCut".to_owned() } else { linked_draft });
                        });
                        ui.small("Cette cible est verrouillée sur le draftId CapCut lié au projet natif actif.");
                    } else if let Some(choices) = definition.get("choices").and_then(Value::as_array) {
                        let choices: Vec<String> = choices.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                        ui.horizontal(|ui| {
                            ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                        egui::ComboBox::from_id_salt(("script-choice", id.clone()))
                            .selected_text(if value.is_empty() { "Choisir une valeur…" } else { value.as_str() })
                            .show_ui(ui, |ui| {
                                for choice in choices { ui.selectable_value(value, choice.clone(), choice); }
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                            if input_type == "textarea" || input_type == "multiline" {
                                ui.add(egui::TextEdit::multiline(value).hint_text(&placeholder).desired_rows(3).desired_width(380.0));
                            } else {
                                ui.add(egui::TextEdit::singleline(value).hint_text(&placeholder).desired_width(380.0));
                            }
                        });
                    }
                    if let Some(minimum) = definition.get("minimum") { ui.small(format!("Minimum déclaré : {minimum}")); }
                    if let Some(maximum) = definition.get("maximum") { ui.small(format!("Maximum déclaré : {maximum}")); }
                }
                if inputs.is_empty() { ui.small("Aucun paramètre à renseigner."); }
            }
            if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
                ui.label(egui::RichText::new("Sorties annoncées").strong());
                for output in outputs.iter().filter_map(Value::as_str) { ui.label(format!("• {output}")); }
            }
            let current_inputs = json!(self.script_inputs);
            let plan_matches_inputs = self.script_plan.as_ref().is_some_and(|plan| plan.get("resolved_inputs") == Some(&current_inputs));
            let requires_approval = self.script_plan.as_ref().and_then(|plan| plan.get("requires_human_approval")).and_then(Value::as_bool).unwrap_or(risk != "read");
            if !plan_matches_inputs { self.script_write_confirmed = false; }
            ui.horizontal(|ui| {
                if ui.button("Précontrôler et afficher le plan").clicked() {
                    let values = self.script_inputs.iter().map(|(key, value)| (key.clone(), json!(value))).collect::<serde_json::Map<_, _>>();
                    self.send_script_request("scripts.plan", "plan", json!({"script_id": self.script_selected_id, "inputs": values}));
                }
                let active = self.script_run.as_ref().and_then(|run| run.get("status")).and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"));
                if requires_approval {
                    ui.checkbox(&mut self.script_write_confirmed, "Confirmer l’action avec écriture ou rendu");
                }
                let can_run = !active && (requires_approval == false || self.script_write_confirmed) && plan_matches_inputs;
                if ui.add_enabled(can_run, egui::Button::new(if requires_approval { "Confirmer et démarrer" } else { "Démarrer le script" })).clicked() {
                    let values = self.script_inputs.iter().map(|(key, value)| (key.clone(), json!(value))).collect::<serde_json::Map<_, _>>();
                    let payload = json!({"script_id": self.script_selected_id, "project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }, "inputs": values});
                    if requires_approval {
                        self.script_pending_approval = Some(payload.clone());
                        self.send_script_request("scripts.approve", "approve", payload);
                    } else {
                        self.send_script_request("scripts.run", "run", payload);
                    }
                    self.script_write_confirmed = false;
                }
                if active && ui.button("Annuler l’exécution").clicked() {
                    if let Some(run) = &self.script_run {
                        self.send_script_request("scripts.cancel", "cancel", json!({"run_id": run.get("runId"), "project_id": run.get("projectId")}));
                    }
                }
            });
            if let Some(plan) = &self.script_plan {
                ui.group(|ui| {
                    ui.label(egui::RichText::new("Précontrôle et commandes résolues").strong());
                    if !plan_matches_inputs { ui.colored_label(egui::Color32::YELLOW, "Les paramètres ont changé depuis ce précontrôle. Relance-le avant de démarrer."); }
                    if let Some(commands) = plan.get("resolved_commands") { ui.monospace(serde_json::to_string_pretty(commands).unwrap_or_default()); }
                    if let Some(inputs) = plan.get("resolved_inputs") { ui.small(format!("Entrées validées : {inputs}")); }
                });
            }
        }

        if let Some(run) = &self.script_run {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Exécution récente").strong());
                    ui.label(format!("{} · {} · {}", run.get("runId").and_then(Value::as_str).unwrap_or("—"), run.get("status").and_then(Value::as_str).unwrap_or("—"), run.get("scriptId").and_then(Value::as_str).unwrap_or("—")));
                });
                if let Some(approval) = run.get("humanApproval") {
                    ui.small(format!("Décision humaine enregistrée : {} · {}", approval.get("approvedBy").and_then(Value::as_str).unwrap_or("utilisateur Desktop"), approval.get("approvedAt").and_then(Value::as_str).unwrap_or("heure inconnue")));
                }
                if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    egui::ScrollArea::vertical().max_height(190.0).stick_to_bottom(true).show(ui, |ui| {
                        for entry in logs.iter().rev().take(80).rev() {
                            let message = entry.get("message").and_then(Value::as_str).unwrap_or("");
                            ui.horizontal(|ui| {
                                ui.monospace(message);
                                if !message.is_empty() && ui.small_button("Copier").clicked() { ui.ctx().copy_text(message.to_owned()); }
                            });
                        }
                    });
                }
            });
        }
        if !self.script_history.is_empty() {
            let history_query = self.script_search.trim().to_lowercase();
            let matching_history: Vec<Value> = self.script_history.iter().filter(|run| {
                history_query.is_empty() || ["createdAt", "status", "scriptId", "runId"].iter()
                    .filter_map(|key| run.get(*key).and_then(Value::as_str))
                    .any(|value| value.to_lowercase().contains(&history_query))
            }).cloned().collect();
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new(format!("Historique complet · {} exécution(s) correspondante(s)", matching_history.len())).strong());
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for run in &matching_history {
                    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
                    let label = format!("{} · {} · {} · {}", run.get("createdAt").and_then(Value::as_str).unwrap_or("date inconnue"), run.get("status").and_then(Value::as_str).unwrap_or("—"), run.get("scriptId").and_then(Value::as_str).unwrap_or("—"), run_id);
                    if ui.selectable_label(self.script_run.as_ref().and_then(|current| current.get("runId")).and_then(Value::as_str) == Some(run_id), label).clicked() {
                        self.script_run = Some(run.clone());
                    }
                }
                });
                if ui.button("Actualiser l’historique").clicked() {
                    self.send_script_request("scripts.history", "runs", json!({"project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }}));
                }
            });
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
    }

    fn refresh_dossier_list(&mut self) {
        self.dossier_error = None;
        if self.dossier_store.is_none() {
            match crate::dossiers::DossierStore::discover() {
                Ok(store) => self.dossier_store = Some(store),
                Err(error) => {
                    self.dossier_error = Some(error);
                    self.dossier_initialized = true;
                    return;
                }
            }
        }
        if self.dossier_import_path.is_empty() {
            if let Ok(current) = std::env::current_dir() {
                let candidate = current.join("project");
                if candidate.is_dir() { self.dossier_import_path = candidate.to_string_lossy().into_owned(); }
            }
        }
        self.dossier_initialized = true;
        let result = self.dossier_store.as_ref().expect("store initialized").list();
        match result {
            Ok(entries) => {
                self.dossier_entries = entries;
                self.dossier_error = None;
                if !self.dossier_selected_id.is_empty()
                    && !self.dossier_entries.iter().any(|entry| entry.folder_id == self.dossier_selected_id)
                {
                    self.dossier_selected_id.clear();
                    self.dossier_view = None;
                }
            }
            Err(error) => self.dossier_error = Some(error),
        }
    }

    fn preview_dossier_import(&mut self) {
        self.dossier_error = None;
        self.dossier_import_report = None;
        let source = std::path::PathBuf::from(self.dossier_import_path.trim());
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.preview_import(&source));
        match result {
            Ok(preview) => {
                self.dossier_notice = Some(format!(
                    "Aperçu : {} projets, {} fichiers dont {} artefacts de production, {} nouveaux projets et {} projets divergents.",
                    preview.project_count, preview.file_count, preview.artifact_count, preview.new_projects, preview.divergent_projects,
                ));
                self.dossier_import_preview = Some(preview);
            }
            Err(error) => {
                self.dossier_import_preview = None;
                self.dossier_error = Some(error);
            }
        }
    }

    fn apply_dossier_import(&mut self) {
        let Some(preview) = self.dossier_import_preview.clone() else { return; };
        self.dossier_error = None;
        let source = std::path::PathBuf::from(self.dossier_import_path.trim());
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.apply_import(&source, &preview.source_fingerprint));
        match result {
            Ok(report) => {
                self.dossier_import_preview = None;
                self.dossier_create_preview = None;
                self.dossier_notice = Some(format!(
                    "Import confirmé : {} projets ajoutés, {} fichiers copiés, {} artefacts inscrits dans les résultats, {} versions divergentes conservées.",
                    report.projects_added, report.files_added, report.artifact_count, report.divergent_projects_preserved,
                ));
                self.dossier_import_report = Some(report);
                self.refresh_dossier_list();
                self.refresh_operations();
            }
            Err(error) => {
                self.dossier_import_preview = None;
                self.dossier_error = Some(error);
            }
        }
    }

    fn preview_project_dossier_creation(&mut self) {
        self.dossier_error = None;
        self.dossier_notice = None;
        self.dossier_create_preview = None;
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id).cloned() else {
            self.dossier_error = Some("Choisis un projet Desktop actif avant de préparer son dossier.".to_owned());
            return;
        };
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.preview_project_dossier(&project));
        match result {
            Ok(preview) => {
                self.dossier_notice = Some(format!(
                    "Aperçu prêt : dossier {} pour « {} », lié à {}. Aucun fichier n’a encore été écrit.",
                    preview.folder_id, preview.title, preview.draft_id,
                ));
                self.dossier_create_preview = Some(preview);
            }
            Err(error) => self.dossier_error = Some(error),
        }
    }

    fn create_project_dossier(&mut self) {
        let Some(preview) = self.dossier_create_preview.clone() else { return; };
        let Some(project) = self.projects.iter().find(|project| project.project_id == preview.project_id).cloned() else {
            self.dossier_error = Some("Le projet n’est plus dans la bibliothèque. Actualise-la puis refais l’aperçu.".to_owned());
            self.dossier_create_preview = None;
            return;
        };
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.create_project_dossier(&project, &preview.folder_id, &preview.registry_fingerprint));
        match result {
            Ok(report) => {
                self.dossier_create_preview = None;
                self.dossier_notice = Some(format!(
                    "Dossier {} créé. La confirmation est enregistrée sous l’opération {}.",
                    report.folder_id, report.operation_id,
                ));
                self.refresh_dossier_list();
                self.open_dossier(&report.folder_id);
            }
            Err(error) => {
                self.dossier_create_preview = None;
                self.refresh_dossier_list();
                self.dossier_error = Some(error);
            }
        }
    }

    fn open_dossier_reference(&mut self, name: &str) {
        self.dossier_error = None;
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.load_registry_document(name));
        match result {
            Ok(content) => {
                self.dossier_reference_name = name.to_owned();
                self.dossier_reference_content = content;
            }
            Err(error) => self.dossier_error = Some(error),
        }
    }

    fn open_dossier(&mut self, folder_id: &str) {
        self.dossier_error = None;
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le registre des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.load(folder_id));
        match result {
            Ok(view) => {
                self.dossier_selected_id = view.summary.folder_id.clone();
                self.dossier_users_draft = view.documents.get("users.md").cloned().unwrap_or_default();
                self.dossier_active_document = "Info.md".to_owned();
                self.dossier_conflict = None;
                self.dossier_view = Some(std::sync::Arc::new(view));
            }
            Err(error) => self.dossier_error = Some(error),
        }
    }

    fn save_dossier_notes(&mut self) {
        let Some(view) = self.dossier_view.as_ref() else { return; };
        self.dossier_error = None;
        self.dossier_notice = None;
        let folder_id = view.summary.folder_id.clone();
        let expected = view.users_sha256.clone();
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le registre des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.save_user_notes(&folder_id, &self.dossier_users_draft, &expected));
        match result {
            Ok(crate::dossiers::SaveUserNotesResult::Saved { .. }) => {
                self.dossier_notice = Some("users.md enregistré sans reformuler tes remarques.".to_owned());
                self.open_dossier(&folder_id);
                self.dossier_active_document = "users.md".to_owned();
            }
            Ok(crate::dossiers::SaveUserNotesResult::Conflict { current_content, current_sha256 }) => {
                self.dossier_conflict = Some((current_content, current_sha256));
                self.dossier_error = Some("users.md a changé depuis son ouverture. Le texte local est conservé; compare les deux versions avant de recharger.".to_owned());
            }
            Err(error) => self.dossier_error = Some(error),
        }
    }

    fn export_dossier_copy(&mut self, file_name: &str, content: &str) {
        let destination = self.dossier_export_path.trim();
        if destination.is_empty() {
            self.dossier_error = Some("Indique un nouveau chemin de fichier pour enregistrer une copie.".to_owned());
            return;
        }
        let result = self.dossier_store.as_ref()
            .ok_or_else(|| "Le registre des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.export_copy(std::path::Path::new(destination), content));
        match result {
            Ok(()) => {
                self.dossier_error = None;
                self.dossier_notice = Some(format!("Copie de {file_name} enregistrée : {destination}"));
            }
            Err(error) => self.dossier_error = Some(error),
        }
    }

    fn dossiers_module_screen(&mut self, ui: &mut egui::Ui) {
        if !self.dossier_initialized { self.refresh_dossier_list(); }
        ui.heading("Dossiers et prompts");
        ui.label("Consulte les documents importés; la création prépare un dossier local pour un projet Desktop déjà lié.");
        ui.group(|ui| {
            ui.heading("Dossier du projet actif");
            let active_project = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
            let link_is_exact = active_project.as_ref().is_some_and(|project| {
                project.draft_id.as_ref().is_some_and(|draft_id| !draft_id.trim().is_empty())
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            });
            if let Some(project) = &active_project {
                ui.label(format!("{} · projectId {}", project.title, project.project_id));
                ui.label(format!("draftId {} · titre CapCut {}",
                    project.draft_id.as_deref().unwrap_or("non lié"),
                    project.capcut_title.as_deref().unwrap_or("—")));
            } else {
                ui.label("Aucun projet Desktop actif. Choisis-en un dans Projets.");
            }
            if !link_is_exact {
                ui.colored_label(egui::Color32::YELLOW, "Il faut une liaison CapCut persistante et des titres strictement identiques.");
            }
            if ui.add_enabled(link_is_exact, egui::Button::new("Prévisualiser le prochain dossier")).clicked() {
                self.preview_project_dossier_creation();
            }
            if let Some(preview) = self.dossier_create_preview.clone() {
                ui.separator();
                ui.strong(format!("Dossier proposé : {}", preview.folder_id));
                ui.label(format!("Titre exact : {}", preview.title));
                ui.label(format!("Liaison persistante : {} ↔ {}", preview.project_id, preview.draft_id));
                ui.label("Fichiers préparés : Info.md, plan.md, Prompts.md, users.md, Prompts/Scenes/ et Index.md.");
                ui.small("La confirmation écrit les fichiers locaux et journalise ton approbation dans Opérations. Elle ne crée ni ne modifie un projet Studio ou CapCut.");
                ui.horizontal(|ui| {
                    if ui.button("Confirmer la création locale").clicked() { self.create_project_dossier(); }
                    if ui.button("Annuler l’aperçu").clicked() { self.dossier_create_preview = None; }
                });
            }
        });
        ui.group(|ui| {
            ui.label(egui::RichText::new("Importer les dossiers et productions de project/").strong());
            ui.label("La source reste en lecture seule. Les artefacts de production sont copiés en flux continu et ajoutés aux résultats du projet après contrôle de son identifiant et de son titre exact.");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.dossier_import_path)
                    .hint_text("C:\\Users\\...\\track_content\\project").desired_width(540.0));
                if ui.button("Prévisualiser l’import").clicked() { self.preview_dossier_import(); }
            });
            if let Some(preview) = self.dossier_import_preview.clone() {
                let same_source = preview.source_path == self.dossier_import_path.trim();
                ui.small(format!("Source en lecture seule : {}", preview.source_path));
                ui.small(format!(
                    "Empreinte {} · {} projets · {} fichiers · {} productions · {} résultats historiques · {} exécutions · {} historiques non liés · {} octets · {} nouveaux · {} divergents{}",
                    &preview.source_fingerprint[..16], preview.project_count, preview.file_count, preview.artifact_count,
                    preview.legacy_artifact_count, preview.legacy_execution_count, preview.unlinked_history_count, preview.bytes,
                    preview.new_projects, preview.divergent_projects,
                    if preview.already_imported { " · source déjà importée" } else { "" },
                ));
                if !same_source { ui.colored_label(egui::Color32::YELLOW, "Le chemin a changé. Recrée l’aperçu avant de confirmer."); }
                ui.horizontal(|ui| {
                    if ui.add_enabled(!preview.already_imported && same_source, egui::Button::new("Confirmer l’import")).clicked() {
                        self.apply_dossier_import();
                    }
                    if ui.button("Effacer l’aperçu").clicked() { self.dossier_import_preview = None; }
                });
            }
            if let Some(report) = self.dossier_import_report.clone() {
                ui.small(format!("Dernier reçu {} · {} projets · {} fichiers copiés · {} productions · {} résultats historiques · {} exécutions · {} historiques non liés · {} versions à comparer{}",
                    &report.source_fingerprint[..16], report.projects_added, report.files_added, report.artifact_count,
                    report.legacy_artifact_count, report.legacy_execution_count, report.unlinked_history_count, report.divergent_projects_preserved,
                    if report.already_imported { " · déjà enregistré" } else { "" }));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Références de travail :");
            for (name, label) in [("Index.md", "Index des projets"), ("AGENTS.md", "Règles de project/"), ("memory-index.md", "Mémoire opérationnelle")] {
                if ui.button(label).clicked() { self.open_dossier_reference(name); }
            }
        });
        if !self.dossier_reference_name.is_empty() {
            let name = self.dossier_reference_name.clone();
            let content = self.dossier_reference_content.clone();
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&name).strong());
                    if ui.button("Copier").clicked() { ui.ctx().copy_text(content.clone()); }
                    if ui.button("Enregistrer une copie").clicked() { self.export_dossier_copy(&name, &content); }
                    if ui.button("Fermer").clicked() { self.dossier_reference_name.clear(); }
                });
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut content.as_str()).interactive(false).code_editor().desired_width(f32::INFINITY));
                });
            });
        }
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(egui::TextEdit::singleline(&mut self.dossier_search).hint_text("identifiant, titre, type").desired_width(300.0));
            ui.checkbox(&mut self.dossier_group_by_type, "Trier par type");
            if ui.button("Actualiser les dossiers").clicked() { self.refresh_dossier_list(); }
        });
        let query = self.dossier_search.trim().to_lowercase();
        let mut entries: Vec<_> = self.dossier_entries.iter().filter(|entry| {
            query.is_empty() || entry.folder_id.to_lowercase().contains(&query)
                || entry.title.to_lowercase().contains(&query)
                || entry.content_type.to_lowercase().contains(&query)
        }).cloned().collect();
        if self.dossier_group_by_type {
            entries.sort_by(|left, right| left.content_type.to_lowercase().cmp(&right.content_type.to_lowercase())
                .then_with(|| left.folder_id.len().cmp(&right.folder_id.len()))
                .then_with(|| left.folder_id.cmp(&right.folder_id)));
        }
        ui.group(|ui| {
            ui.label(format!("Dossiers locaux · {} résultat(s)", entries.len()));
            egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                for entry in &entries {
                    let kind = if entry.content_type.is_empty() { "type à confirmer" } else { entry.content_type.as_str() };
                    if ui.selectable_label(
                        self.dossier_selected_id == entry.folder_id,
                        format!("{} · {} · {} · {}", entry.folder_id, entry.title, kind, if self.dossier_group_by_type { "type" } else { "identifiant" }),
                    ).clicked() {
                        self.open_dossier(&entry.folder_id);
                    }
                }
            });
        });

        if let Some(error) = &self.dossier_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.dossier_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        let Some(view) = self.dossier_view.clone() else {
            if entries.is_empty() && self.dossier_error.is_none() {
                ui.label("Aucun dossier numérique n'est disponible dans project/.");
            } else {
                ui.label("Sélectionne un dossier pour consulter ses documents.");
            }
            return;
        };
        ui.add_space(8.0);
        ui.heading(format!("{} · {}", view.summary.folder_id, view.summary.title));
        ui.small(format!("Type : {}", if view.summary.content_type.is_empty() { "à confirmer" } else { view.summary.content_type.as_str() }));
        ui.horizontal_wrapped(|ui| {
            for name in ["Info.md", "plan.md", "Prompts.md", "users.md"] {
                if ui.selectable_label(self.dossier_active_document == name, name).clicked() {
                    self.dossier_active_document = name.to_owned();
                    if name == "users.md" { self.dossier_users_draft = view.documents.get(name).cloned().unwrap_or_default(); }
                    self.dossier_conflict = None;
                }
            }
            for prompt in &view.prompt_files {
                let id = format!("prompt:{}", prompt.file_name);
                if ui.selectable_label(self.dossier_active_document == id, format!("{} · {}", if prompt.is_scene { "Scène" } else { "Prompt" }, prompt.title)).clicked() {
                    self.dossier_active_document = id;
                    self.dossier_conflict = None;
                }
            }
        });

        let prompt = self.dossier_active_document.strip_prefix("prompt:")
            .and_then(|name| view.prompt_files.iter().find(|file| file.file_name == name));
        let file_name = prompt.map(|file| file.file_name.clone()).unwrap_or_else(|| self.dossier_active_document.clone());
        let mut content = if self.dossier_active_document == "users.md" {
            self.dossier_users_draft.clone()
        } else if let Some(prompt) = prompt {
            prompt.content.clone()
        } else {
            view.documents.get(&self.dossier_active_document).cloned().unwrap_or_default()
        };
        ui.horizontal(|ui| {
            if ui.button("Copier le document").clicked() { ui.ctx().copy_text(content.clone()); }
            ui.label("Copie locale");
            ui.add(egui::TextEdit::singleline(&mut self.dossier_export_path)
                .hint_text("C:\\Users\\...\\Desktop\\nom-du-fichier.md").desired_width(390.0));
            if ui.button("Enregistrer une copie").clicked() { self.export_dossier_copy(&file_name, &content); }
        });
        if self.dossier_active_document == "users.md" {
            ui.label("Écris tes remarques avec tes mots. L'application les conserve telles quelles et vérifie l'empreinte avant la sauvegarde.");
            ui.add(egui::TextEdit::multiline(&mut self.dossier_users_draft).desired_rows(16).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                if ui.button("Enregistrer users.md").clicked() { self.save_dossier_notes(); }
                if ui.button("Recharger la version enregistrée").clicked() { self.open_dossier(&view.summary.folder_id); }
                ui.label(format!("{} / 100 000 octets", self.dossier_users_draft.len()));
            });
            if let Some((remote, _)) = &self.dossier_conflict {
                ui.group(|ui| {
                    ui.colored_label(egui::Color32::YELLOW, "Version actuellement enregistrée (lecture seule)");
                    egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| { ui.monospace(remote); });
                    if ui.button("Copier ma saisie locale").clicked() { ui.ctx().copy_text(self.dossier_users_draft.clone()); }
                });
            }
        } else {
            if self.dossier_active_document == "plan.md" {
                let steps = content.lines().filter(|line| line.trim_start().starts_with("- [")).count();
                let done = content.lines().filter(|line| line.trim_start().starts_with("- [x]") || line.trim_start().starts_with("- [X]")).count();
                ui.label(format!("Progression consignée dans le plan : {done} / {steps} cases cochées"));
            }
            egui::ScrollArea::vertical().max_height(390.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut content).interactive(false).code_editor().desired_width(f32::INFINITY));
            });
        }
        for revision in &view.revisions {
            let alternate = self.dossier_active_document.strip_prefix("prompt:")
                .and_then(|name| revision.prompt_files.iter().find(|file| file.file_name == name).map(|file| file.content.clone()))
                .or_else(|| revision.documents.get(&self.dossier_active_document).cloned());
            let Some(alternate) = alternate else { continue; };
            ui.group(|ui| {
                ui.label(egui::RichText::new(format!("Version importée à comparer · {}", revision.source_fingerprint)).strong());
                ui.small(format!("Document : {file_name} · la version active reste inchangée."));
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut alternate.as_str()).interactive(false).code_editor().desired_width(f32::INFINITY));
                });
                if ui.button("Copier cette version").clicked() { ui.ctx().copy_text(alternate.clone()); }
                if ui.button("Exporter cette version").clicked() {
                    self.export_dossier_copy(&format!("{file_name} · revision"), &alternate);
                }
            });
        }
    }

    fn render_module_action_form(&mut self, ui: &mut egui::Ui, module_id: &str) {
        let mut available = crate::tool_catalog::available_script_ids(module_id).to_vec();
        if module_id == "voice" && !self.voice_tts_generation_allowed() {
            available.retain(|script_id| *script_id != "audio.tts-generate");
        }
        if available.is_empty() { return; }
        if !self.script_catalog_requested {
            self.script_catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({
                "project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }
            }));
        }
        if self.module_action_id.is_empty() {
            ui.small("Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.");
            return;
        }
        if !available.contains(&self.module_action_id.as_str()) {
            self.module_action_id.clear();
            return;
        }
        let script_id = self.module_action_id.clone();
        if matches!(script_id.as_str(), "audio.tts-preflight" | "audio.tts-generate") && !self.voice_tts_request_sha256.is_empty() {
            self.script_inputs.insert("requestSha256".to_owned(), self.voice_tts_request_sha256.clone());
        }
        let Some(script) = self.script_catalog.iter()
            .find(|script| script.get("id").and_then(Value::as_str) == Some(script_id.as_str()))
            .cloned() else {
            ui.small(if self.script_catalog.is_empty() {
                "Chargement du registre natif…"
            } else {
                "Cette commande n’existe plus dans le registre allowlisté. Actualise le module Scripts agents."
            });
            return;
        };

        let name = script.get("name").and_then(Value::as_str).unwrap_or(&script_id);
        let risk = script.get("risk").and_then(Value::as_str).unwrap_or("unknown");
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.heading(name);
            if let Some(description) = script.get("description").and_then(Value::as_str) { ui.label(description); }
            ui.small(format!("Commande {} · risque {} · durée estimée {} s · projet {}",
                script_id,
                risk,
                script.get("estimatedDurationSeconds").and_then(Value::as_u64).unwrap_or(0),
                if self.project_id.is_empty() { "desktop-global" } else { &self.project_id }));
            if let Some(resources) = script.get("resources") { ui.small(format!("Bail partagé déclaré : {resources}")); }
        });

        let definitions = script.get("inputs").and_then(Value::as_array).cloned().unwrap_or_default();
        ui.label(egui::RichText::new("Paramètres de cette action").strong());
        for definition in &definitions {
            if definition.get("hidden").and_then(Value::as_bool).unwrap_or(false) { continue; }
            let id = definition.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
            if id.is_empty() { continue; }
            let label = definition.get("label").and_then(Value::as_str).unwrap_or(&id).to_owned();
            let required = definition.get("required").and_then(Value::as_bool).unwrap_or(false);
            let placeholder = definition.get("placeholder").and_then(Value::as_str).unwrap_or("").to_owned();
            let input_type = definition.get("type").and_then(Value::as_str).unwrap_or("text");
            let linked_draft = (id == "draftId").then(|| self.draft_id.clone());
            let locked_request_path = if id == "requestPath" {
                if matches!(script_id.as_str(), "video.dynamic-text-preflight" | "video.dynamic-text-render") {
                    self.dynamic_text_request_path.as_ref().map(|path| path.display().to_string())
                } else if matches!(script_id.as_str(), "audio.tts-preflight" | "audio.tts-generate") {
                    self.voice_tts_request_path.as_ref().map(|path| path.display().to_string())
                } else { None }
            } else { None };
            let default = linked_draft.clone().unwrap_or_else(|| if input_type == "choice" { placeholder.clone() } else { String::new() });
            let value = self.script_inputs.entry(id.clone()).or_insert(default);
            if let Some(draft_id) = linked_draft {
                *value = draft_id.clone();
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.monospace(if draft_id.is_empty() { "Aucune liaison CapCut".to_owned() } else { draft_id });
                });
                ui.small("Le brouillon cible est repris du projet actif; il ne peut pas être remplacé par une autre valeur ici.");
            } else if let Some(request_path) = locked_request_path {
                *value = request_path.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.monospace(request_path);
                    if ui.small_button("Copier").clicked() { ui.ctx().copy_text(value.clone()); }
                });
                ui.small("La demande provient du brouillon natif et du projet actif; ce chemin est verrouillé dans cette action.");
            } else if let Some(choices) = definition.get("choices").and_then(Value::as_array) {
                let choices: Vec<String> = choices.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    egui::ComboBox::from_id_salt(("module-action-choice", module_id, script_id.as_str(), id.as_str()))
                        .selected_text(if value.is_empty() { "Choisir une valeur…" } else { value.as_str() })
                        .show_ui(ui, |ui| {
                            for choice in choices { ui.selectable_value(value, choice.clone(), choice); }
                        });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    if matches!(input_type, "textarea" | "multiline") {
                        ui.add(egui::TextEdit::multiline(value).hint_text(&placeholder).desired_rows(3).desired_width(ui.available_width()));
                    } else {
                        ui.add(egui::TextEdit::singleline(value).hint_text(&placeholder).desired_width(ui.available_width()));
                    }
                });
            }
            if let Some(minimum) = definition.get("minimum") { ui.small(format!("Valeur minimale déclarée : {minimum}")); }
            if let Some(maximum) = definition.get("maximum") { ui.small(format!("Valeur maximale déclarée : {maximum}")); }
        }
        if definitions.is_empty() { ui.small("Cette commande n’a aucune entrée à renseigner."); }

        if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
            ui.label(egui::RichText::new("Sorties annoncées").strong());
            for output in outputs.iter().filter_map(Value::as_str) { ui.label(format!("• {output}")); }
        }

        let current_inputs = json!(self.script_inputs);
        let plan_matches_inputs = self.script_plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id.as_str())
                && plan.get("resolved_inputs") == Some(&current_inputs)
        });
        let requires_approval = risk != "read" || script.get("desktopApprovalOnly").and_then(Value::as_bool).unwrap_or(false);
        let active = self.script_run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some(script_id.as_str())
                && run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let compilation_preflight_valid = script_id != "capcut.compilation-run" || self.compilation_preflight_matches_current();
        let speech_preflight_valid = script_id != "speech.analyze" || self.speech_analysis_preflight_matches();
        let vectorize_context_valid = if module_id != "vectorize" { true } else {
            match script_id.as_str() {
                "vectorize.preflight" | "vectorize.run" => self.vectorize_link_ready() && self.vectorize_selected_photo_available(),
                "vectorize.export" => self.vectorize_result_matches_current(),
                _ => true,
            }
        };
        let vectorize_preflight_valid = script_id != "vectorize.run" || self.vectorize_preflight_matches_current();
        if !plan_matches_inputs { self.script_write_confirmed = false; }
        let mut plan_clicked = false;
        let mut run_clicked = false;
        let mut cancel_clicked = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Précontrôler cette action").clicked() { plan_clicked = true; }
            if requires_approval {
                ui.checkbox(&mut self.script_write_confirmed, "Confirmer le rendu ou l’écriture");
            }
            let can_run = !active && plan_matches_inputs && compilation_preflight_valid && speech_preflight_valid
                && vectorize_context_valid && vectorize_preflight_valid && (!requires_approval || self.script_write_confirmed);
            if ui.add_enabled(can_run, egui::Button::new(if requires_approval { "Confirmer et démarrer" } else { "Démarrer" })).clicked() { run_clicked = true; }
            if active && ui.button("Annuler").clicked() { cancel_clicked = true; }
            if ui.button("Historique des opérations →").clicked() {
                self.operations_search = script_id.clone();
                self.screen = Screen::History;
                self.refresh_operations();
            }
        });
        if self.script_plan.is_some() && !plan_matches_inputs {
            ui.colored_label(egui::Color32::YELLOW, "Les paramètres ont changé depuis le précontrôle. Valide-les à nouveau avant de démarrer.");
        }
        if !compilation_preflight_valid {
            ui.colored_label(egui::Color32::YELLOW, "Le contrôle Compilation réel doit être prêt et correspondre aux réglages actuels avant le lancement.");
        }
        if !speech_preflight_valid {
            ui.colored_label(egui::Color32::YELLOW, "Le précontrôle moteur/source/espace doit être prêt et correspondre à la vidéo et aux réglages avant le lancement.");
        }
        if !vectorize_context_valid {
            ui.colored_label(egui::Color32::YELLOW, if script_id == "vectorize.export" {
                "Un rendu Vectorize terminé, vérifié et lié au projet actif est requis avant l’export."
            } else {
                "Choisis une photo disponible dans le brouillon CapCut lié et vérifie à nouveau le contexte du projet."
            });
        }
        if !vectorize_preflight_valid {
            ui.colored_label(egui::Color32::YELLOW, "Le précontrôle Vectorize doit être prêt et correspondre au projet, à la photo, au profil et au prompt actuels.");
        }
        let input_object = self.script_inputs.iter()
            .map(|(key, value)| (key.clone(), json!(value)))
            .collect::<serde_json::Map<_, _>>();
        if plan_clicked {
            self.script_plan = None;
            self.send_script_request("module-action.plan", "plan", json!({ "script_id": script_id, "inputs": input_object }));
        }
        if run_clicked {
            let payload = json!({
                "script_id": script_id,
                "project_id": if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() },
                "inputs": input_object
            });
            if requires_approval {
                self.script_pending_approval = Some(payload.clone());
                self.send_script_request("module-action.approve", "approve", payload);
            } else {
                self.send_script_request("module-action.run", "run", payload);
            }
            self.script_write_confirmed = false;
        }
        if cancel_clicked {
            if let Some(run) = &self.script_run {
                self.send_script_request("module-action.cancel", "cancel", json!({
                    "run_id": run.get("runId"),
                    "project_id": run.get("projectId")
                }));
            }
        }
        if let Some(plan) = self.script_plan.as_ref().filter(|plan| plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id.as_str())) {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Précontrôle et ressources").strong());
                if let Some(commands) = plan.get("resolved_commands") { ui.monospace(serde_json::to_string_pretty(commands).unwrap_or_default()); }
                if let Some(resources) = plan.get("script").and_then(|script| script.get("resources")) { ui.small(format!("Réservation demandée : {resources}")); }
            });
        }
        if let Some(run) = self.script_run.as_ref().filter(|run| run.get("scriptId").and_then(Value::as_str) == Some(script_id.as_str())) {
            let audacity_files = if module_id == "audio" && script_id == "audacity.run-files" {
                script_stdout_json(run).filter(|result| result.get("format").and_then(Value::as_str) == Some("track-content-audacity-run-files-v1"))
                    .and_then(|result| result.get("files").and_then(Value::as_array).cloned())
            } else { None };
            let mut open_audacity_path: Option<PathBuf> = None;
            let mut save_audacity_file: Option<(PathBuf, String)> = None;
            let mut requested_audacity_audio_preview: Option<(String, String, String)> = None;
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.strong("Exécution");
                    ui.label(run.get("status").and_then(Value::as_str).unwrap_or("—"));
                    if active { ui.spinner(); }
                });
                ui.small(format!("{} · {}", run.get("runId").and_then(Value::as_str).unwrap_or("—"), run.get("createdAt").and_then(Value::as_str).unwrap_or("date inconnue")));
                if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                if let Some(outputs) = run.get("outputs") {
                    ui.label("Sorties enregistrées par le moteur");
                    ui.monospace(serde_json::to_string_pretty(outputs).unwrap_or_default());
                }
                if let Some(files) = &audacity_files {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Fichiers du run Audacity").strong());
                    ui.small("Les chemins sont validés sous les données Desktop. Les fichiers audio s’ouvrent avec l’application Windows associée.");
                    for item in files {
                        let name = item.get("name").and_then(Value::as_str).unwrap_or("fichier sans nom");
                        if item.get("available").and_then(Value::as_bool) != Some(true) {
                            ui.colored_label(egui::Color32::YELLOW, format!("{name} · {}", item.get("error").and_then(Value::as_str).unwrap_or("indisponible")));
                            continue;
                        }
                        let storage_ref = item.get("storageRef").and_then(Value::as_str).unwrap_or_default();
                        let artifact_path = match local_desktop_artifact_path(storage_ref) {
                            Ok(path) => path,
                            Err(error) => {
                                ui.colored_label(egui::Color32::LIGHT_RED, format!("{name} · {error}"));
                                continue;
                            }
                        };
                        ui.group(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(name);
                                ui.label(format!("{} octets", item.get("sizeBytes").and_then(Value::as_u64).unwrap_or(0)));
                                if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(storage_ref.to_owned()); }
                                if ui.small_button("Ouvrir").clicked() { open_audacity_path = Some(artifact_path.clone()); }
                                if ui.small_button("Enregistrer une copie").clicked() { save_audacity_file = Some((artifact_path.clone(), name.to_owned())); }
                                if item.get("mimeType").and_then(Value::as_str).is_some_and(|mime| mime.starts_with("audio/")) {
                                    let sha256 = item.get("sha256").and_then(Value::as_str).unwrap_or_default();
                                    if ui.add_enabled(sha256.len() == 64, egui::Button::new("Écouter dans Desktop")).clicked() {
                                        requested_audacity_audio_preview = Some((name.to_owned(), storage_ref.to_owned(), sha256.to_owned()));
                                    }
                                }
                                if matches!(artifact_path.extension().and_then(|extension| extension.to_str()), Some("json" | "srt")) {
                                    if let Ok(contents) = std::fs::read_to_string(&artifact_path) {
                                        if ui.small_button("Copier le contenu").clicked() { ui.ctx().copy_text(contents); }
                                    }
                                }
                            });
                            ui.small(format!("SHA-256 {}", item.get("sha256").and_then(Value::as_str).unwrap_or("absent")));
                        });
                    }
                }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    let text = logs.iter().map(|entry| format!("{} [{}] {}", entry.get("timestamp").and_then(Value::as_str).unwrap_or(""), entry.get("stream").and_then(Value::as_str).unwrap_or(""), entry.get("message").and_then(Value::as_str).unwrap_or(""))).collect::<Vec<_>>().join("\n");
                    if ui.button("Copier les journaux").clicked() { ui.ctx().copy_text(text); }
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        for entry in logs.iter().rev().take(80).rev() {
                            ui.monospace(entry.get("message").and_then(Value::as_str).unwrap_or(""));
                        }
                    });
                }
            });
            if let Some((name, storage_ref, expected_sha256)) = requested_audacity_audio_preview {
                self.start_artifact_audio_preview(name, storage_ref, expected_sha256);
            }
            if module_id == "audio" { self.artifact_audio_preview_screen(ui); }
            if let Some(path) = open_audacity_path {
                match Command::new("explorer.exe").arg(path).spawn() {
                    Ok(_) => self.error = None,
                    Err(error) => self.error = Some(format!("Impossible d’ouvrir le résultat Audacity : {error}")),
                }
            }
            if let Some((source, name)) = save_audacity_file {
                if let Some(destination) = rfd::FileDialog::new().set_title("Enregistrer une copie du résultat Audacity").set_file_name(name).save_file() {
                    match std::fs::copy(source, &destination) {
                        Ok(_) => { self.notice = Some(format!("Copie enregistrée : {}", destination.display())); self.error = None; }
                        Err(error) => self.error = Some(format!("Impossible d’enregistrer le résultat Audacity : {error}")),
                    }
                }
            }
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
    }

    fn ensure_dynamic_text_draft_loaded(&mut self) {
        let project_id = if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() }.to_owned();
        if self.dynamic_text_loaded_project_id == project_id { return; }
        self.dynamic_text_error = None;
        self.dynamic_text_notice = None;
        self.dynamic_text_request_path = None;
        self.dynamic_text_request_id.clear();
        self.dynamic_text_preflight = None;
        if matches!(self.module_action_id.as_str(), "video.dynamic-text-preflight" | "video.dynamic-text-render") {
            self.module_action_id.clear();
            self.script_inputs.clear();
            self.script_plan = None;
        }
        self.dynamic_text_draft = match Database::open().and_then(|database| database.setting_text(&format!("dynamic-text-draft:{project_id}"))) {
            Ok(Some(serialized)) => match serde_json::from_str::<crate::dynamic_text::Draft>(&serialized) {
                Ok(mut draft) => { draft.refresh_cues(); draft }
                Err(error) => {
                    self.dynamic_text_error = Some(format!("Le brouillon dynamique du projet ne peut pas être lu : {error}"));
                    crate::dynamic_text::Draft::default()
                }
            },
            Ok(None) => crate::dynamic_text::Draft::default(),
            Err(error) => {
                self.dynamic_text_error = Some(error);
                crate::dynamic_text::Draft::default()
            }
        };
        self.dynamic_text_loaded_project_id = project_id.clone();
        self.dynamic_text_artifacts = if project_id == "desktop-global" { Vec::new() } else {
            match Database::open().and_then(|database| database.list_artifacts(&project_id)) {
                Ok(artifacts) => artifacts.into_iter().filter(|artifact| artifact.tool_id == "dynamic-text").collect(),
                Err(error) => { self.dynamic_text_error = Some(error); Vec::new() }
            }
        };
    }

    fn prepare_dynamic_text_render_request(&mut self) {
        self.dynamic_text_error = None;
        self.dynamic_text_notice = None;
        let request = match self.dynamic_text_draft.render_request(&self.project_id, &self.dynamic_text_quality) {
            Ok(request) => request,
            Err(error) => { self.dynamic_text_error = Some(error); return; }
        };
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            self.dynamic_text_error = Some("LOCALAPPDATA est absent; la demande de rendu Desktop ne peut pas être créée.".to_owned());
            return;
        };
        let request_dir = local_app_data.join("TrackContent").join("Desktop").join("agent-inputs");
        let request_id = request.get("request_id").and_then(Value::as_str).unwrap_or_default().to_owned();
        let result = (|| -> Result<PathBuf, String> {
            std::fs::create_dir_all(&request_dir).map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
            let request_path = request_dir.join(format!("dynamic-text-{}.json", uuid::Uuid::new_v4()));
            let serialized = serde_json::to_vec_pretty(&request).map_err(|error| format!("Impossible de sérialiser la demande de rendu : {error}"))?;
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&request_path)
                .map_err(|error| format!("Impossible d’écrire la demande de rendu : {error}"))?;
            std::io::Write::write_all(&mut file, &serialized).and_then(|_| file.sync_all())
                .map_err(|error| format!("Écriture de la demande de rendu incomplète : {error}"))?;
            Ok(request_path)
        })();
        match result {
            Ok(request_path) => {
                let script_id = "video.dynamic-text-preflight";
                self.dynamic_text_request_path = Some(request_path.clone());
                self.dynamic_text_request_id = request_id;
                self.dynamic_text_preflight = None;
                self.module_action_id = script_id.to_owned();
                self.script_selected_id = script_id.to_owned();
                self.script_inputs.clear();
                self.script_inputs.insert("requestPath".to_owned(), request_path.display().to_string());
                self.script_plan = None;
                self.script_write_confirmed = false;
                self.dynamic_text_notice = Some("Demande versionnée créée pour le projet actif. Le précontrôle du moteur est maintenant disponible dans les actions allowlistées ci-dessous.".to_owned());
            }
            Err(error) => self.dynamic_text_error = Some(error),
        }
    }

    fn prepare_dynamic_text_render_action(&mut self) {
        let Some(request_path) = self.dynamic_text_request_path.clone() else {
            self.dynamic_text_error = Some("Crée une demande de rendu et termine son précontrôle avant de préparer le MP4.".to_owned());
            return;
        };
        let ready = self.dynamic_text_preflight.as_ref().is_some_and(|preflight| {
            preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
                && preflight.get("quality").and_then(Value::as_str) == Some(self.dynamic_text_quality.as_str())
                && preflight.get("requestId").and_then(Value::as_str) == Some(self.dynamic_text_request_id.as_str())
        });
        if !ready {
            self.dynamic_text_error = Some("Le précontrôle exécuté ne correspond pas au projet et à la qualité sélectionnés.".to_owned());
            return;
        }
        let script_id = "video.dynamic-text-render";
        self.module_action_id = script_id.to_owned();
        self.script_selected_id = script_id.to_owned();
        self.script_inputs.clear();
        self.script_inputs.insert("requestPath".to_owned(), request_path.display().to_string());
        self.script_plan = None;
        self.script_write_confirmed = false;
        let inputs = json!({ "requestPath": request_path.display().to_string() });
        self.send_script_request("module-action.plan", "plan", json!({ "script_id": script_id, "inputs": inputs }));
    }

    fn process_dynamic_text_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let receipt = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| entry.get("message").and_then(Value::as_str).and_then(|line| serde_json::from_str::<Value>(line).ok()));
        if script_id == "video.dynamic-text-preflight" {
            if status != "completed" {
                self.dynamic_text_preflight = None;
                self.dynamic_text_error = Some(run.get("error").and_then(Value::as_str).unwrap_or("Le précontrôle du rendu a échoué.").to_owned());
                return;
            }
            let Some(preflight) = receipt else {
                self.dynamic_text_preflight = None;
                self.dynamic_text_error = Some("Le précontrôle s’est terminé sans reçu JSON vérifiable.".to_owned());
                return;
            };
            let request_path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
                == self.dynamic_text_request_path.as_ref().map(|path| path.to_string_lossy().to_string()).as_deref();
            let valid = preflight.get("format").and_then(Value::as_str) == Some("track-content-dynamic-text-preflight-v1")
                && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                && preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
                && preflight.get("quality").and_then(Value::as_str) == Some(self.dynamic_text_quality.as_str())
                && preflight.get("requestId").and_then(Value::as_str) == Some(self.dynamic_text_request_id.as_str())
                && request_path_matches;
            if valid {
                self.dynamic_text_preflight = Some(preflight);
                self.dynamic_text_error = None;
                self.dynamic_text_notice = Some("Précontrôle moteur réussi. Les versions et la destination sont vérifiées; la taille disque est une estimation d’admission.".to_owned());
            } else {
                self.dynamic_text_preflight = None;
                self.dynamic_text_error = Some("Le reçu du précontrôle ne correspond pas à la demande, au projet ou à la qualité active.".to_owned());
            }
            return;
        }
        if script_id != "video.dynamic-text-render" { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.dynamic_text_registered_run_id == run_id { return; }
        self.dynamic_text_registered_run_id = run_id.to_owned();
        let expected_project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        let registration = if status == "completed" {
            receipt.as_ref().ok_or_else(|| "Le moteur s’est terminé sans reçu JSON de rendu.".to_owned())
                .and_then(|receipt| crate::dynamic_text::save_render_receipt(expected_project_id, self.draft_id_if_project(expected_project_id), receipt).map(|saved| saved.operation.operation_id))
        } else {
            Err(run.get("error").and_then(Value::as_str).unwrap_or("Le rendu a été interrompu avant la création du MP4.").to_owned())
        };
        match registration {
            Ok(operation_id) => {
                self.dynamic_text_error = None;
                self.dynamic_text_notice = Some(format!("MP4 vérifié et inscrit dans l’opération {operation_id}."));
                if let Ok(database) = Database::open() {
                    if let Ok(artifacts) = database.list_artifacts(expected_project_id) {
                        self.dynamic_text_artifacts = artifacts.iter().filter(|artifact| artifact.tool_id == "dynamic-text").cloned().collect();
                        self.artifacts = artifacts;
                    }
                    self.refresh_operations();
                }
            }
            Err(error) => {
                self.dynamic_text_error = Some(format!("Enregistrement du rendu : {error}"));
                self.record_dynamic_text_failed_operation(run, &error);
            }
        }
        self.dynamic_text_request_path = None;
        self.dynamic_text_request_id.clear();
        self.dynamic_text_preflight = None;
        if self.module_action_id == "video.dynamic-text-render" {
            self.module_action_id.clear();
            self.script_inputs.clear();
            self.script_plan = None;
            self.script_write_confirmed = false;
        }
    }

    fn draft_id_if_project(&self, project_id: &str) -> Option<&str> {
        self.projects.iter().find(|project| project.project_id == project_id).and_then(|project| project.draft_id.as_deref())
    }

    fn record_dynamic_text_failed_operation(&mut self, run: &Value, reason: &str) {
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" { return; }
        let created_at = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or("run-inconnu");
        let quality = self.dynamic_text_quality.clone();
        let operation = OperationRecord {
            operation_id: format!("dynamic-text-agent-{run_id}"), project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned), tool_id: "dynamic-text".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") { "cancelled" } else { "failed" }.to_owned(),
            settings: json!({ "quality": quality }),
            inputs: json!({ "agentRunId": run_id, "requestPath": run.pointer("/inputs/requestPath") }),
            outputs: json!({}), error: Some(reason.to_owned()), created_at_ms: created_at, started_at_ms: started_at,
            completed_at_ms: completed_at, duration_ms: started_at.zip(completed_at).map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => { self.refresh_operations(); }
            Err(error) => self.dynamic_text_error = Some(format!("{reason} · et la consignation de cet échec a aussi échoué : {error}")),
        }
    }

    fn persist_dynamic_text_draft(&mut self) {
        let project_id = if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() }.to_owned();
        match serde_json::to_string(&self.dynamic_text_draft)
            .map_err(|error| format!("Impossible de préparer le brouillon dynamique : {error}"))
            .and_then(|serialized| Database::open()?.set_setting_text(&format!("dynamic-text-draft:{project_id}"), &serialized))
        {
            Ok(()) => { self.dynamic_text_error = None; }
            Err(error) => self.dynamic_text_error = Some(error),
        }
    }

    fn save_dynamic_text_outputs(&mut self) {
        self.dynamic_text_error = None;
        self.dynamic_text_notice = None;
        if self.project_id.trim().is_empty() {
            self.dynamic_text_error = Some("Sélectionne un projet natif avant d’enregistrer les résultats dans son historique.".to_owned());
            return;
        }
        match crate::dynamic_text::save_outputs(&self.project_id, None, &self.dynamic_text_draft).and_then(|saved| {
            Database::open().and_then(|database| Ok((saved, database.list_operations(&self.project_id)?, database.list_artifacts(&self.project_id)?)))
        }) {
            Ok((saved, operations, all_artifacts)) => {
                self.operations = operations;
                self.artifacts = all_artifacts;
                self.dynamic_text_artifacts = self.artifacts.iter().filter(|artifact| artifact.tool_id == "dynamic-text").cloned().collect();
                self.dynamic_text_notice = Some(format!("{} opération enregistrée avec le SRT et le manifeste dans le centre de résultats.", saved.operation.operation_id));
                self.error = None;
            }
            Err(error) => self.dynamic_text_error = Some(error),
        }
    }

    fn dynamic_text_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_dynamic_text_draft_loaded();
        ui.heading("Texte dynamique");
        ui.label("Cues synchronisés, vérification de la zone sûre, sous-titres SRT et manifeste JSON.");
        let active_project = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte du projet").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { self.project_id.as_str() }));
            ui.label(format!("draftId CapCut : {}", if self.draft_id.is_empty() { "aucune liaison" } else { self.draft_id.as_str() }));
            if let Some(project) = &active_project { ui.small(format!("{} · révision {} · source {}", project.title, project.current_revision, project.source)); }
            if ui.button("Changer le projet actif…").clicked() { self.screen = Screen::Projects; }
        });

        let render_active = self.script_run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("video.dynamic-text-render")
                && run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let mut quality_changed = false;
        ui.horizontal(|ui| {
            ui.label("Qualité du MP4");
            egui::ComboBox::from_id_salt("native-dynamic-text-quality")
                .selected_text(if self.dynamic_text_quality == "final" { "Rendu final · 1080 × 1920" } else { "Aperçu · 540 × 960" })
                .show_ui(ui, |ui| {
                    quality_changed |= ui.selectable_value(&mut self.dynamic_text_quality, "preview".to_owned(), "Aperçu · 540 × 960").changed();
                    quality_changed |= ui.selectable_value(&mut self.dynamic_text_quality, "final".to_owned(), "Rendu final · 1080 × 1920").changed();
                });
            ui.label("30 fps · 9:16");
        });
        if quality_changed {
            self.dynamic_text_request_path = None;
            self.dynamic_text_request_id.clear();
            self.dynamic_text_preflight = None;
            self.dynamic_text_error = None;
            if matches!(self.module_action_id.as_str(), "video.dynamic-text-preflight" | "video.dynamic-text-render") {
                self.module_action_id.clear();
                self.script_inputs.clear();
                self.script_plan = None;
            }
        }

        let mut changed = false;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Template");
            egui::ComboBox::from_id_salt("native-dynamic-text-template")
                .selected_text(self.dynamic_text_draft.template().name)
                .show_ui(ui, |ui| {
                    for template in crate::dynamic_text::TEMPLATES {
                        if ui.selectable_label(self.dynamic_text_draft.template_id == template.id, template.name).clicked() {
                            self.dynamic_text_draft.set_template(template.id);
                            changed = true;
                        }
                    }
                });
            ui.small(self.dynamic_text_draft.template().description);
        });
        ui.horizontal(|ui| {
            ui.label("Titre du résultat");
            changed |= ui.add(egui::TextEdit::singleline(&mut self.dynamic_text_draft.title).desired_width(400.0)).changed();
        });
        ui.label("Texte à animer (maximum 5 000 caractères; jusqu’à 400 cues)");
        changed |= ui.add(egui::TextEdit::multiline(&mut self.dynamic_text_draft.text).desired_rows(5).desired_width(f32::INFINITY)).changed();
        ui.small(format!("{} / 5 000 caractères", self.dynamic_text_draft.text.chars().count()));
        ui.horizontal(|ui| {
            changed |= ui.add(egui::Slider::new(&mut self.dynamic_text_draft.duration_seconds, crate::dynamic_text::MIN_DURATION_SECONDS..=crate::dynamic_text::MAX_DURATION_SECONDS).text("Durée (secondes)")).changed();
            changed |= ui.checkbox(&mut self.dynamic_text_draft.show_progress, "Afficher la barre de progression").changed();
        });
        ui.horizontal(|ui| {
            ui.label("Couleur accent");
            let mut accent = parse_hex_color(&self.dynamic_text_draft.accent_color).unwrap_or(egui::Color32::WHITE);
            if ui.color_edit_button_srgba(&mut accent).changed() {
                self.dynamic_text_draft.accent_color = format!("#{:02x}{:02x}{:02x}", accent.r(), accent.g(), accent.b());
                changed = true;
            }
            ui.monospace(&self.dynamic_text_draft.accent_color);
            ui.label(format!("Zone sûre : {} · maximum {} ligne(s)", self.dynamic_text_draft.template().safe_zone, self.dynamic_text_draft.template().max_lines));
        });
        if changed {
            self.dynamic_text_draft.title = self.dynamic_text_draft.title.chars().take(160).collect();
            self.dynamic_text_draft.refresh_cues();
            self.persist_dynamic_text_draft();
            self.dynamic_text_request_path = None;
            self.dynamic_text_request_id.clear();
            self.dynamic_text_preflight = None;
            self.dynamic_text_error = None;
            if matches!(self.module_action_id.as_str(), "video.dynamic-text-preflight" | "video.dynamic-text-render") {
                self.module_action_id.clear();
                self.script_inputs.clear();
                self.script_plan = None;
            }
        }

        let preflight = self.dynamic_text_draft.preflight();
        ui.add_space(8.0);
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new("Aperçu natif").strong());
                let template = self.dynamic_text_draft.template();
                let foreground = parse_hex_color(template.primary_color).unwrap_or(egui::Color32::WHITE);
                let accent = parse_hex_color(&self.dynamic_text_draft.accent_color).unwrap_or(egui::Color32::LIGHT_GREEN);
                ui.colored_label(accent, format!("{} · {} × 1920 · 30 fps", template.name, if template.capcut_editable { "CapCut éditable" } else { "effet MP4" }));
                ui.colored_label(foreground, self.dynamic_text_draft.cues.first().map(|cue| cue.text.as_str()).unwrap_or("Le texte apparaîtra ici."));
                if self.dynamic_text_draft.show_progress { ui.add(egui::ProgressBar::new(0.35).desired_width(230.0).text("Progression")); }
                ui.small("Aperçu de réglage natif; le rendu animé Remotion doit encore être raccordé.");
            });
            columns[1].group(|ui| {
                ui.label(egui::RichText::new(if preflight.ready { "Précontrôle prêt" } else { "Précontrôle bloquant" }).strong());
                ui.label(format!("{} mot(s) · environ {} ligne(s) · {} seconde(s)", preflight.word_count, preflight.estimated_lines, self.dynamic_text_draft.duration_seconds));
                for blocker in &preflight.blockers { ui.colored_label(egui::Color32::LIGHT_RED, blocker); }
                for warning in &preflight.warnings { ui.colored_label(egui::Color32::YELLOW, warning); }
                ui.small("Le domaine garde la limite de durée et la distribution des mots du module web.");
            });
        });
        ui.collapsing(format!("Cues synchronisés · {} mot(s)", self.dynamic_text_draft.cues.len()), |ui| {
            egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                egui::Grid::new("native-dynamic-text-cues").striped(true).show(ui, |ui| {
                    ui.strong("Début"); ui.strong("Durée"); ui.strong("Rôle"); ui.strong("Texte"); ui.end_row();
                    for cue in &self.dynamic_text_draft.cues {
                        ui.monospace(format!("{:.2} s", cue.start_us as f64 / 1_000_000.0));
                        ui.monospace(format!("{:.2} s", cue.duration_us as f64 / 1_000_000.0));
                        ui.label(&cue.role);
                        ui.label(&cue.text);
                        ui.end_row();
                    }
                });
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le SRT").clicked() { ui.ctx().copy_text(self.dynamic_text_draft.srt()); }
            if ui.button("Copier le manifeste JSON").clicked() {
                ui.ctx().copy_text(serde_json::to_string_pretty(&self.dynamic_text_draft.manifest()).unwrap_or_default());
            }
            if ui.add_enabled(preflight.ready && !self.project_id.is_empty(), egui::Button::new("Enregistrer SRT + manifeste dans les résultats")).clicked() {
                self.save_dynamic_text_outputs();
            }
            if ui.add_enabled(preflight.ready && !self.project_id.is_empty() && !render_active, egui::Button::new("Créer la demande et préparer le précontrôle du MP4")).clicked() {
                self.prepare_dynamic_text_render_request();
            }
        });
        ui.group(|ui| {
            ui.label(egui::RichText::new("Rendu MP4").strong());
            if let Some(path) = &self.dynamic_text_request_path {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Demande liée au draft affiché :");
                    ui.monospace(path.display().to_string());
                    if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(path.display().to_string()); }
                });
            } else {
                ui.label("La demande de rendu sera créée depuis le draft courant et son projectId natif.");
            }
            if let Some(preflight) = &self.dynamic_text_preflight {
                ui.horizontal(|ui| {
                    ui.colored_label(egui::Color32::LIGHT_GREEN, "Précontrôle moteur réussi");
                    if let Some(disk) = preflight.get("disk") {
                        ui.label(format!("Disque : {} Mio libres; estimation d’admission {} Mio.",
                            disk.get("availableMiB").and_then(Value::as_u64).unwrap_or(0),
                            disk.get("requiredFreeMiB").and_then(Value::as_u64).unwrap_or(0)));
                    }
                });
                if ui.button("Préparer le plan de rendu allowlisté…").clicked() { self.prepare_dynamic_text_render_action(); }
            } else if self.dynamic_text_request_path.is_some() {
                ui.colored_label(egui::Color32::YELLOW, "Termine le précontrôle de l’action ci-dessous avant de préparer le rendu.");
            }
            ui.small("Le rendu final demande une confirmation Desktop et le bail partagé heavy-render. Les seuils de disque et de ressources sont des estimations; aucun pic matériel n’est encore mesuré.");
        });
        if !self.dynamic_text_artifacts.is_empty() {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("Résultats enregistrés").strong());
                for artifact in &self.dynamic_text_artifacts {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} · SHA-256 {}", artifact.name, &artifact.sha256[..artifact.sha256.len().min(16)]));
                        if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                        if ui.small_button("Ouvrir dans l’Explorateur").clicked() {
                            if let Err(error) = Command::new("explorer.exe").arg("/select,").arg(&artifact.storage_ref).spawn() {
                                self.dynamic_text_error = Some(format!("Impossible d’ouvrir le fichier résultat : {error}"));
                            }
                        }
                        if artifact.mime_type.starts_with("video/") && ui.small_button("Lire la vidéo").clicked() {
                            if let Err(error) = Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(&artifact.storage_ref).spawn() {
                                self.dynamic_text_error = Some(format!("Impossible d’ouvrir le MP4 dans le lecteur par défaut : {error}"));
                            }
                        }
                    });
                }
            });
        }
        if let Some(error) = &self.dynamic_text_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.dynamic_text_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        self.render_module_action_form(ui, "dynamic-text");
    }

    fn ensure_quiz_video_draft_loaded(&mut self) {
        let project_id = if self.project_id.trim().is_empty() { "desktop-global" } else { self.project_id.as_str() }.to_owned();
        if self.quiz_video_loaded_project_id == project_id { return; }
        self.quiz_video_error = None;
        self.quiz_video_notice = None;
        self.quiz_video_draft = match Database::open().and_then(|database| database.setting_text(&format!("quiz-video-draft:{project_id}"))) {
            Ok(Some(serialized)) => serde_json::from_str::<crate::quiz_video::Draft>(&serialized).unwrap_or_else(|error| {
                self.quiz_video_error = Some(format!("Le brouillon Quiz vidéo est illisible : {error}"));
                crate::quiz_video::Draft::default()
            }),
            Ok(None) => crate::quiz_video::Draft::default(),
            Err(error) => {
                self.quiz_video_error = Some(error);
                crate::quiz_video::Draft::default()
            }
        };
        self.quiz_video_loaded_project_id = project_id.clone();
        self.quiz_video_artifacts = if project_id == "desktop-global" { Vec::new() } else {
            match Database::open().and_then(|database| database.list_artifacts(&project_id)) {
                Ok(artifacts) => artifacts.into_iter().filter(|artifact| artifact.tool_id == "quiz-video").collect(),
                Err(error) => { self.quiz_video_error = Some(error); Vec::new() }
            }
        };
        self.quiz_video_render_loaded_run_id.clear();
    }

    fn persist_quiz_video_draft(&mut self) {
        if self.project_id.trim().is_empty() { return; }
        match serde_json::to_string(&self.quiz_video_draft)
            .map_err(|error| format!("Sérialisation du brouillon Quiz vidéo impossible : {error}"))
            .and_then(|serialized| Database::open()?.set_setting_text(&format!("quiz-video-draft:{}", self.project_id), &serialized))
        {
            Ok(()) => self.quiz_video_error = None,
            Err(error) => self.quiz_video_error = Some(error),
        }
    }

    fn sync_quiz_video_render_inputs(&mut self) {
        let project_id = self.project_id.clone();
        let request = crate::quiz_video::renderer_request(&project_id, &self.quiz_video_draft);
        self.script_inputs.insert("projectId".to_owned(), project_id);
        self.script_inputs.insert("draftJson".to_owned(), request.to_string());
    }

    fn ensure_quiz_video_render_result_loaded(&mut self) {
        let Some(run) = self.script_run.clone() else { return };
        if run.get("scriptId").and_then(Value::as_str) != Some("quiz-video.render") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default().to_owned();
        if run_id.is_empty() || self.quiz_video_render_loaded_run_id == run_id
            || run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running")) { return; }
        self.quiz_video_render_loaded_run_id = run_id.clone();
        if run.get("status").and_then(Value::as_str) != Some("completed") {
            let reason = run.get("error").and_then(Value::as_str).unwrap_or("Le rendu Quiz vidéo ne s’est pas terminé.").to_owned();
            if run.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str()) {
                self.quiz_video_error = Some(reason.clone());
            } else if let Some(project_id) = run.get("projectId").and_then(Value::as_str) {
                self.quiz_video_notice = Some(format!("Rendu interrompu pour le projet {project_id} : {reason}"));
            }
            self.record_quiz_video_render_failure(&run, &reason);
            return;
        }
        let receipt = run.get("logs").and_then(Value::as_array).into_iter().flatten().find_map(|entry| {
            if entry.get("stream").and_then(Value::as_str) != Some("stdout") { return None; }
            let parsed: Value = serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
            (parsed.get("format").and_then(Value::as_str) == Some("track-content-quiz-video-render")).then_some(parsed)
        });
        let Some(receipt) = receipt else {
            let reason = "Le rendu est terminé, mais le moteur n’a pas fourni de reçu MP4 vérifiable.";
            if run.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str()) {
                self.quiz_video_error = Some(reason.to_owned());
            } else if let Some(project_id) = run.get("projectId").and_then(Value::as_str) {
                self.quiz_video_notice = Some(format!("Rendu incomplet pour le projet {project_id} : {reason}"));
            }
            self.record_quiz_video_render_failure(&run, reason);
            return;
        };
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        match crate::quiz_video::save_rendered_artifact(project_id, &run_id, &receipt, started_at_ms, completed_at_ms)
            .and_then(|_| Database::open().and_then(|database| Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?)))) {
            Ok((operations, artifacts)) => {
                if self.project_id == project_id {
                    self.operations = operations;
                    self.artifacts = artifacts;
                    self.quiz_video_artifacts = self.artifacts.iter().filter(|artifact| artifact.tool_id == "quiz-video").cloned().collect();
                    self.quiz_video_notice = Some("MP4 vérifié et ajouté au centre des résultats du projet.".to_owned());
                    self.error = None;
                } else {
                    self.quiz_video_notice = Some(format!("MP4 vérifié et ajouté aux résultats du projet {project_id}. Reviens sur ce projet pour consulter son fichier."));
                }
            }
            Err(error) => {
                self.quiz_video_error = Some(format!("Le MP4 existe, mais son enregistrement natif a échoué : {error}"));
                self.record_quiz_video_render_failure(&run, &error);
            }
        }
    }

    fn record_quiz_video_render_failure(&mut self, run: &Value, reason: &str) {
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" { return; }
        let created_at = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or("run-inconnu");
        let quality = run.pointer("/inputs/quality").and_then(Value::as_str).unwrap_or("unknown");
        let operation = OperationRecord {
            operation_id: format!("quiz-video-agent-{run_id}"), project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned), tool_id: "quiz-video".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") { "cancelled" } else { "failed" }.to_owned(),
            settings: json!({ "quality": quality }),
            inputs: json!({ "agentRunId": run_id, "draft": run.pointer("/inputs/draftJson") }),
            outputs: json!({}), error: Some(reason.to_owned()), created_at_ms: created_at,
            started_at_ms: started_at, completed_at_ms: completed_at,
            duration_ms: started_at.zip(completed_at).map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => {
                if self.project_id == project_id {
                    if let Ok(operations) = Database::open().and_then(|database| database.list_operations(project_id)) { self.operations = operations; }
                } else {
                    self.quiz_video_notice = Some(format!("L’échec du rendu a été enregistré dans les opérations du projet {project_id}."));
                }
            }
            Err(error) => {
                if self.project_id == project_id {
                    self.quiz_video_error = Some(format!("{reason} · l’échec n’a pas pu être inscrit dans SQLite : {error}"));
                } else {
                    self.quiz_video_notice = Some(format!("{reason} · l’échec n’a pas pu être inscrit pour le projet {project_id} : {error}"));
                }
            }
        }
    }

    fn save_quiz_video_outputs(&mut self) {
        self.quiz_video_error = None;
        self.quiz_video_notice = None;
        let project_id = self.project_id.clone();
        let draft = self.quiz_video_draft.clone();
        match crate::quiz_video::save_outputs(&project_id, &draft) {
            Ok(saved) => match Database::open().and_then(|database| database.list_artifacts(&project_id)) {
                Ok(artifacts) => {
                    self.quiz_video_artifacts = artifacts.into_iter().filter(|artifact| artifact.tool_id == "quiz-video").collect();
                    self.operations = Database::open().and_then(|database| database.list_operations(&project_id)).unwrap_or_default();
                    self.artifacts = self.quiz_video_artifacts.clone();
                    self.quiz_video_notice = Some(format!("{} fichiers enregistrés dans le centre de résultats · {}", saved.artifacts.len(), saved.result_dir.display()));
                }
                Err(error) => self.quiz_video_error = Some(format!("Les fichiers sont enregistrés mais l’actualisation des artefacts a échoué : {error}")),
            },
            Err(error) => self.quiz_video_error = Some(error),
        }
    }

    fn quiz_video_module_screen(&mut self, ui: &mut egui::Ui) {
        if self.project_id.trim().is_empty() {
            ui.heading("Quiz vidéo");
            ui.colored_label(egui::Color32::YELLOW, "Sélectionne un projet natif avant de créer un quiz et d’enregistrer ses résultats.");
            if ui.button("Choisir un projet…").clicked() { self.screen = Screen::Projects; }
            return;
        }
        self.ensure_quiz_video_draft_loaded();
        self.ensure_quiz_video_render_result_loaded();
        ui.heading("Quiz vidéo · drapeaux d’Afrique");
        ui.small(format!("projectId : {} · draftId CapCut : {}", self.project_id, if self.draft_id.is_empty() { "aucune liaison" } else { &self.draft_id }));
        ui.label("Un indice visuel, trois choix neutres, puis une révélation différée et une explication.");
        let mut changed = false;
        ui.group(|ui| {
            ui.strong("Pays cible");
            ui.horizontal_wrapped(|ui| {
                for country in crate::quiz_video::COUNTRIES {
                    if ui.selectable_label(self.quiz_video_draft.country_id == country.id, country.name).clicked()
                        && self.quiz_video_draft.country_id != country.id {
                        self.quiz_video_draft.set_country(country.id);
                        changed = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.strong("Template d’animation");
            ui.horizontal_wrapped(|ui| {
                for template in crate::quiz_video::TEMPLATES {
                    if ui.selectable_label(self.quiz_video_draft.template_id == template.id, template.name).clicked()
                        && self.quiz_video_draft.template_id != template.id {
                        self.quiz_video_draft.set_template(template.id);
                        changed = true;
                    }
                }
            });
            ui.small(self.quiz_video_draft.template().description);
        });
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new("Contenu").strong());
                ui.label("Titre du résultat");
                changed |= ui.add(egui::TextEdit::singleline(&mut self.quiz_video_draft.title).char_limit(160).desired_width(f32::INFINITY)).changed();
                ui.label("Accroche éditoriale · ne doit pas répéter la question");
                changed |= ui.add(egui::TextEdit::singleline(&mut self.quiz_video_draft.hook).char_limit(120).desired_width(f32::INFINITY)).changed();
                ui.label("Question");
                changed |= ui.add(egui::TextEdit::multiline(&mut self.quiz_video_draft.question).char_limit(220).desired_rows(2).desired_width(f32::INFINITY)).changed();
                ui.add_space(5.0);
                ui.label("Réponses · sélectionne la bonne réponse");
                for index in 0..3 {
                    ui.horizontal(|ui| {
                        let letter = char::from(b'A' + index as u8);
                        if ui.selectable_label(self.quiz_video_draft.correct_index == index, letter.to_string()).clicked() {
                            self.quiz_video_draft.correct_index = index;
                            changed = true;
                        }
                        if let Some(option) = self.quiz_video_draft.options.get_mut(index) {
                            changed |= ui.add(egui::TextEdit::singleline(option).char_limit(80).desired_width(ui.available_width())).changed();
                        }
                    });
                }
                ui.label("Explication de la réponse");
                changed |= ui.add(egui::TextEdit::multiline(&mut self.quiz_video_draft.explanation).char_limit(320).desired_rows(3).desired_width(f32::INFINITY)).changed();
                changed |= ui.add(egui::Slider::new(&mut self.quiz_video_draft.duration_seconds, crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS).text("Durée (secondes)")).changed();
            });
            columns[1].group(|ui| {
                ui.label(egui::RichText::new("Aperçu structurel · 9 étapes").strong());
                ui.colored_label(egui::Color32::WHITE, &self.quiz_video_draft.question);
                for (index, option) in self.quiz_video_draft.options.iter().enumerate() {
                    ui.label(format!("{} · {}{}", char::from(b'A' + index as u8), option, if index == self.quiz_video_draft.correct_index { "  ✓ réponse cible, révélée à la fin" } else { "" }));
                }
                ui.small(format!("{} · {} s · 9:16 · {} fps", self.quiz_video_draft.template().name, self.quiz_video_draft.duration_seconds, crate::quiz_video::FPS));
                ui.small("Cet aperçu présente la hiérarchie du quiz; il ne simule pas le rendu vidéo animé.");
            });
        });
        if changed { self.persist_quiz_video_draft(); }
        let preflight = self.quiz_video_draft.preflight();
        ui.group(|ui| {
            ui.label(egui::RichText::new(if preflight.ready { "Précontrôle prêt" } else { "Précontrôle bloqué" }).strong());
            for blocker in &preflight.blockers { ui.colored_label(egui::Color32::LIGHT_RED, blocker); }
            for warning in &preflight.warnings { ui.colored_label(egui::Color32::YELLOW, warning); }
            ui.label("9 visuels clés");
            egui::Grid::new("quiz-video-keyframes").striped(true).num_columns(3).show(ui, |ui| {
                ui.strong("Étape"); ui.strong("Repère"); ui.strong("Objectif"); ui.end_row();
                for item in crate::quiz_video::KEYFRAMES {
                    ui.label(format!("{:02} · {}", item.index, item.label)); ui.label(item.timing); ui.label(item.purpose); ui.end_row();
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le prompt").clicked() { ui.ctx().copy_text(self.quiz_video_draft.prompt()); }
            if ui.button("Copier le manifeste JSON").clicked() {
                ui.ctx().copy_text(serde_json::to_string_pretty(&self.quiz_video_draft.manifest()).unwrap_or_default());
            }
            if ui.button("Copier le JSON de rendu v1").clicked() {
                let request = crate::quiz_video::renderer_request(&self.project_id, &self.quiz_video_draft);
                ui.ctx().copy_text(serde_json::to_string_pretty(&request).unwrap_or_default());
            }
            if ui.add_enabled(preflight.ready, egui::Button::new("Enregistrer le manifeste et le prompt")).clicked() { self.save_quiz_video_outputs(); }
        });
        ui.label("Le moteur Remotion local partage les ressources déclarées et ne modifie aucun projet CapCut.");
        if let Some(error) = &self.quiz_video_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.quiz_video_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if !self.quiz_video_artifacts.is_empty() {
            ui.add_space(10.0);
            ui.heading(format!("Résultats enregistrés · {}", self.quiz_video_artifacts.len()));
            for artifact in self.quiz_video_artifacts.clone() {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&artifact.name);
                        if ui.button("Copier la référence").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                        let is_video = artifact.mime_type == "video/mp4";
                        if ui.button(if is_video { "Lire le MP4" } else { "Ouvrir le fichier" }).clicked() {
                            let mut command = Command::new("explorer.exe");
                            if !is_video { command.arg("/select,"); }
                            match command.arg(&artifact.storage_ref).spawn() {
                                Ok(_) => {},
                                Err(error) => self.quiz_video_error = Some(format!("Impossible d’ouvrir le fichier résultat : {error}")),
                            }
                        }
                        if !is_video && let Ok(content) = std::fs::read_to_string(&artifact.storage_ref) {
                            if ui.button("Copier le contenu").clicked() { ui.ctx().copy_text(content.clone()); }
                            ui.monospace(content);
                        }
                    });
                    ui.small(format!("{} · SHA-256 {}", artifact.mime_type, artifact.sha256));
                });
            }
        }
        self.sync_quiz_video_render_inputs();
        self.render_module_action_shortcuts(ui, "quiz-video");
    }

    fn render_module_action_shortcuts(&mut self, ui: &mut egui::Ui, module_id: &str) {
        let related_scripts = crate::tool_catalog::available_script_ids(module_id);
        if related_scripts.is_empty() { return; }
        if !self.script_catalog_requested {
            self.script_catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({
                "project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }
            }));
        }
        let inline_scripts: Vec<&str> = related_scripts.iter().copied()
            .filter(|script_id| !(module_id == "captures" && *script_id == "video.contact-sheets"))
            .filter(|script_id| !(module_id == "voice" && *script_id == "audio.tts-generate" && !self.voice_tts_generation_allowed()))
            .collect();
        ui.group(|ui| {
            ui.label(egui::RichText::new("Actions natives déjà raccordées").strong());
            ui.small("Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.");
            ui.horizontal_wrapped(|ui| {
                for script_id in &inline_scripts {
                    let title = self.script_catalog.iter()
                        .find(|script| script.get("id").and_then(Value::as_str) == Some(script_id))
                        .and_then(|script| script.get("name").and_then(Value::as_str))
                        .unwrap_or(script_id);
                    if ui.selectable_label(self.module_action_id == *script_id, title).clicked() {
                        if self.module_action_id != *script_id {
                            self.script_inputs.clear();
                            self.script_plan = None;
                            self.script_write_confirmed = false;
                        }
                        self.module_action_id = (*script_id).to_owned();
                        self.script_selected_id = (*script_id).to_owned();
                    }
                }
            });
        });
        if module_id == "quiz-video" { self.sync_quiz_video_render_inputs(); }
        if module_id == "visual-variation" { self.sync_visual_variation_inputs(); }
        if module_id == "speech" { self.sync_speech_script_inputs(); }
        if module_id == "vectorize" { self.sync_vectorize_script_inputs(); }
        if module_id == "audio" {
            let title = self.projects.iter().find(|project| project.project_id == self.project_id).map(|project| project.title.clone()).unwrap_or_default();
            self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
            self.script_inputs.insert("projectTitle".to_owned(), title);
        }
        if module_id == "capcut" && self.module_action_id.starts_with("capcut.transitions-") {
            let project = self.projects.iter().find(|project| project.project_id == self.project_id);
            let values = [
                ("projectId", self.project_id.clone()),
                ("draftId", project.and_then(|item| item.draft_id.clone()).unwrap_or_default()),
                ("projectTitle", project.map(|item| item.title.clone()).unwrap_or_default()),
                ("expectedFingerprint", self.capcut_audit_report.as_ref()
                    .and_then(|report| report.pointer("/audit/timelineHashes"))
                    .and_then(Value::as_array).map(|hashes| hashes.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(":"))
                    .unwrap_or_default()),
            ];
            for (key, value) in values { self.script_inputs.insert(key.to_owned(), value); }
            self.script_inputs.entry("targetAction".to_owned()).or_insert_with(|| "apply".to_owned());
        }
        if module_id == "hyperframes" && self.module_action_id.starts_with("hyperframes.") {
            let project_changed = self.script_inputs.get("projectId").is_some_and(|value| value != &self.project_id);
            self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
            self.script_inputs.entry("quality".to_owned()).or_insert_with(|| "preview".to_owned());
            if project_changed { self.script_plan = None; self.script_write_confirmed = false; }
        }
        if module_id == "capcut" && self.module_action_id == "capcut.transitions-restore" {
            let backups = self.operations.iter().filter(|operation| operation.project_id == self.project_id
                && operation.tool_id == "capcut" && operation.draft_id.as_deref() == Some(self.draft_id.as_str()))
                .filter_map(|operation| operation.outputs.get("backup").and_then(Value::as_str)
                    .map(|backup| (backup.to_owned(), operation.operation_id.clone())))
                .collect::<Vec<_>>();
            if !backups.is_empty() {
                ui.group(|ui| {
                    ui.label(egui::RichText::new("Sauvegardes enregistrées pour ce brouillon").strong());
                    for (backup, operation_id) in backups.iter().take(12) {
                        let selected = self.script_inputs.get("backup").is_some_and(|current| current == backup);
                        if ui.selectable_label(selected, format!("{} · {}", operation_id, backup)).clicked() {
                            self.script_inputs.insert("backup".to_owned(), backup.clone());
                            self.script_plan = None;
                            self.script_write_confirmed = false;
                        }
                    }
                });
            }
        }
        self.render_module_action_form(ui, module_id);
    }

    fn sync_visual_variation_inputs(&mut self) {
        if self.visual_variation_loaded_project_id != self.project_id {
            self.visual_variation_loaded_project_id = self.project_id.clone();
            self.visual_variation_report = None;
            self.visual_variation_preflight = None;
            self.visual_variation_selected_ids.clear();
            self.visual_variation_pending_copy = None;
            self.visual_variation_error = None;
            self.visual_variation_notice = None;
            self.visual_variation_registered_run_id.clear();
            self.script_plan = None;
            self.script_inputs.clear();
        }
        let project = self.projects.iter().find(|project| project.project_id == self.project_id);
        self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
        self.script_inputs.insert("draftId".to_owned(), project.and_then(|item| item.draft_id.clone()).unwrap_or_default());
        self.script_inputs.insert("projectTitle".to_owned(), project.map(|item| item.title.clone()).unwrap_or_default());
        let media_ids: Vec<&str> = self.visual_variation_selected_ids.iter().map(String::as_str).collect();
        self.script_inputs.insert("mediaIds".to_owned(), serde_json::to_string(&media_ids).unwrap_or_else(|_| "[]".to_owned()));
    }

    fn sync_vectorize_script_inputs(&mut self) {
        let project = self.projects.iter().find(|project| project.project_id == self.project_id);
        let title = project.map(|project| project.title.clone()).unwrap_or_default();
        let draft_id = project.and_then(|project| project.draft_id.clone()).unwrap_or_default();
        let revision = project.map(|project| project.current_revision.max(0).to_string()).unwrap_or_default();
        let mut values = vec![
            ("projectId", self.project_id.clone()),
            ("draftId", draft_id),
            ("projectTitle", title),
            ("expectedRevision", revision),
        ];
        if matches!(self.module_action_id.as_str(), "vectorize.preflight" | "vectorize.run") {
            values.extend([
                ("sourceMediaId", self.vectorize_selected_media_id.clone()),
                ("profile", self.vectorize_profile.clone()),
                ("prompt", self.vectorize_prompt.trim().to_owned()),
            ]);
        }
        if self.module_action_id == "vectorize.export" { values.push(("jobId", self.vectorize_job_id.clone())); }
        let relevant_ids: BTreeSet<&str> = values.iter().map(|(id, _)| *id).collect();
        let changed = self.script_inputs.iter().any(|(id, old)| {
            !relevant_ids.contains(id.as_str()) || values.iter().find(|(value_id, _)| *value_id == id).is_some_and(|(_, value)| value != old)
        }) || values.iter().any(|(id, _)| !self.script_inputs.contains_key(*id));
        self.script_inputs.retain(|id, _| relevant_ids.contains(id.as_str()));
        for (id, value) in values { self.script_inputs.insert(id.to_owned(), value); }
        if changed { self.script_plan = None; self.script_write_confirmed = false; }
    }

    fn invalidate_vectorize_preflight(&mut self) {
        self.vectorize_preflight = None;
        self.script_plan = None;
        self.script_write_confirmed = false;
    }

    fn vectorize_link_ready(&self) -> bool {
        self.projects.iter().find(|project| project.project_id == self.project_id).is_some_and(|project| {
            !self.project_id.is_empty() && !self.draft_id.is_empty()
                && project.draft_id.as_deref() == Some(self.draft_id.as_str())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        })
    }

    fn vectorize_selected_photo_available(&self) -> bool {
        let Some(report) = self.vectorize_sources_report.as_ref() else { return false; };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else { return false; };
        if report.get("projectId").and_then(Value::as_str) != Some(self.project_id.as_str())
            || report.get("draftId").and_then(Value::as_str) != Some(self.draft_id.as_str())
            || report.get("name").and_then(Value::as_str) != Some(project.title.as_str()) { return false; }
        report.get("images").and_then(Value::as_array).into_iter().flatten()
            .any(|image| image.get("mediaId").and_then(Value::as_str) == Some(self.vectorize_selected_media_id.as_str())
                && image.get("kind").and_then(Value::as_str) == Some("photo")
                && image.get("available").and_then(Value::as_bool) == Some(true))
    }

    fn vectorize_preflight_matches_current(&self) -> bool {
        let Some(preflight) = self.vectorize_preflight.as_ref() else { return false; };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else { return false; };
        let expected_revision = project.current_revision;
        let expected_prompt_hash = format!("{:x}", Sha256::digest(self.vectorize_prompt.trim().as_bytes()));
        preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("draftId").and_then(Value::as_str) == Some(self.draft_id.as_str())
            && preflight.get("expectedRevision").and_then(Value::as_i64) == Some(expected_revision)
            && preflight.get("sourceMediaId").and_then(Value::as_str) == Some(self.vectorize_selected_media_id.as_str())
            && preflight.get("profile").and_then(Value::as_str) == Some(self.vectorize_profile.as_str())
            && preflight.get("promptSha256").and_then(Value::as_str) == Some(expected_prompt_hash.as_str())
            && self.vectorize_link_ready() && self.vectorize_selected_photo_available()
    }

    fn vectorize_result_matches_current(&self) -> bool {
        let Some(result) = self.vectorize_result.as_ref() else { return false; };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else { return false; };
        result.get("format").and_then(Value::as_str) == Some("track-content-vectorize-result-v1")
            && result.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
            && result.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && result.get("draftId").and_then(Value::as_str) == Some(self.draft_id.as_str())
            && result.get("expectedRevision").and_then(Value::as_i64) == Some(project.current_revision)
            && result.get("jobId").and_then(Value::as_str) == Some(self.vectorize_job_id.as_str())
            && self.vectorize_link_ready()
    }

    fn visual_variation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_visual_variation_inputs();
        ui.heading("Variations visuelles");
        ui.label("Inspection, précontrôle, rendu MP4 image-only et miroir horizontal sur une copie vérifiée du brouillon CapCut.");
        let active = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.draft_id.as_str())
                && !self.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte verrouillé").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { self.project_id.as_str() }));
            ui.label(format!("draftId : {}", if self.draft_id.is_empty() { "aucune liaison" } else { self.draft_id.as_str() }));
            if let Some(project) = &active {
                ui.small(format!("Titre Studio : {} · titre CapCut : {}", project.title, project.capcut_title.as_deref().unwrap_or("non lié")));
            }
            if !link_ready {
                ui.colored_label(egui::Color32::YELLOW, "Choisis un projet dont le draftId est lié et dont les titres Studio et CapCut correspondent exactement.");
            }
            if ui.button("Changer de projet actif…").clicked() { self.screen = Screen::Projects; }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Médias vidéo du brouillon").strong());
            ui.small("Inspecte d’abord le brouillon. Coche explicitement chaque vidéo à traiter comme média réutilisé ou hybride; aucune vidéo n’est sélectionnée par défaut.");
            let media = self.visual_variation_report.as_ref()
                .and_then(|report| report.get("media")).and_then(Value::as_array).cloned().unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucun rapport chargé. Utilise l’action d’inspection ci-dessous.");
            } else {
                let mut changed = false;
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for item in &media {
                        let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else { continue; };
                        let mut selected = self.visual_variation_selected_ids.contains(media_id);
                        let label = format!("{} · {} occurrence(s) · {}", item.get("name").and_then(Value::as_str).unwrap_or("Vidéo sans nom"),
                            item.get("occurrenceCount").and_then(Value::as_u64).unwrap_or(0),
                            if item.get("available").and_then(Value::as_bool) == Some(true) { "source disponible" } else { "source absente" });
                        if ui.checkbox(&mut selected, label).changed() {
                            if selected { self.visual_variation_selected_ids.insert(media_id.to_owned()); }
                            else { self.visual_variation_selected_ids.remove(media_id); }
                            changed = true;
                        }
                        ui.small(format!("{} · {} · miroir {}", item.get("fileName").and_then(Value::as_str).unwrap_or("—"),
                            item.get("duration").and_then(Value::as_f64).map(|value| format!("{value:.1} s")).unwrap_or_else(|| "durée inconnue".to_owned()),
                            if item.get("mirrored").and_then(Value::as_bool) == Some(true) { "actif" } else { "inactif ou mixte" }));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.visual_variation_selected_ids = media.iter().filter_map(|item| item.get("mediaId").and_then(Value::as_str).map(str::to_owned)).collect();
                        changed = true;
                    }
                    if ui.button("Tout désélectionner").clicked() {
                        self.visual_variation_selected_ids.clear();
                        changed = true;
                    }
                    ui.label(format!("{} sélectionnée(s)", self.visual_variation_selected_ids.len()));
                });
                if changed {
                    self.visual_variation_preflight = None;
                    self.script_plan = None;
                    self.script_inputs.insert("mediaIds".to_owned(), serde_json::to_string(&self.visual_variation_selected_ids.iter().collect::<Vec<_>>()).unwrap_or_else(|_| "[]".to_owned()));
                }
            }
        });

        if let Some(preflight) = &self.visual_variation_preflight {
            ui.group(|ui| {
                let ready = preflight.get("status").and_then(Value::as_str) == Some("ready");
                ui.label(egui::RichText::new(if ready { "Précontrôle prêt" } else { "Précontrôle bloqué" }).strong());
                ui.label(format!("Action : {} · recette : {}", preflight.get("action").and_then(Value::as_str).unwrap_or("—"), preflight.get("recipeId").and_then(Value::as_str).unwrap_or("—")));
                if let Some(blockers) = preflight.get("blockers").and_then(Value::as_array) {
                    for blocker in blockers.iter().filter_map(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, blocker); }
                }
                if let Some(ffmpeg) = preflight.get("ffmpeg") {
                    ui.small(format!("FFmpeg : {} · encodeur {}", ffmpeg.get("version").and_then(Value::as_str).unwrap_or("non requis ou indisponible"), ffmpeg.get("encoder").and_then(Value::as_str).unwrap_or("—")));
                }
                ui.small(format!("Taille estimée : {:.1} Mio · espace libre : {}", preflight.get("estimatedOutputBytes").and_then(Value::as_f64).unwrap_or(0.0) / 1_048_576.0,
                    preflight.get("freeBytes").and_then(Value::as_f64).map(|bytes| format!("{:.1} Mio", bytes / 1_048_576.0)).unwrap_or_else(|| "non vérifié".to_owned())));
            });
        }

        self.render_module_action_shortcuts(ui, "visual-variation");

        if let Some(error) = &self.visual_variation_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.visual_variation_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }

        if let Some(copy) = self.visual_variation_pending_copy.clone() {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Copie miroir vérifiée").strong());
                ui.label(format!("{} · draftId {}", copy.get("name").and_then(Value::as_str).unwrap_or("Copie CapCut"), copy.get("draftId").and_then(Value::as_str).unwrap_or("—")));
                ui.small("La liaison du projet reste inchangée jusqu’à ta décision. La liaison ci-dessous conserve l’unicité et l’égalité exacte des titres.");
                if ui.button("Confirmer la liaison du projet à cette copie").clicked() { self.link_visual_variation_copy(&copy); }
            });
        }

        let stored = self.artifacts.iter().filter(|artifact| artifact.project_id == self.project_id && artifact.tool_id == "visual-variation").cloned().collect::<Vec<_>>();
        if !stored.is_empty() {
            ui.heading(format!("Résultats et rapports enregistrés · {}", stored.len()));
            for artifact in stored {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {}", artifact.name, artifact.kind));
                    if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                    if ui.small_button(if artifact.mime_type == "video/mp4" { "Lire / ouvrir" } else { "Ouvrir" }).clicked() {
                        let path = PathBuf::from(&artifact.storage_ref);
                        if let Err(error) = Command::new("explorer.exe").arg(path).spawn() {
                            self.visual_variation_error = Some(format!("Impossible d’ouvrir l’artefact : {error}"));
                        }
                    }
                });
            }
        }
        if let Some(report) = &self.visual_variation_report {
            let mut text = serde_json::to_string_pretty(report).unwrap_or_default();
            if ui.button("Copier le rapport d’inspection").clicked() { ui.ctx().copy_text(text.clone()); }
            egui::CollapsingHeader::new("Rapport complet d’inspection").show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut text).interactive(false).code_editor().desired_width(f32::INFINITY));
                });
            });
        }
    }

    fn process_voice_tts_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !matches!(script_id, "audio.tts-preflight" | "audio.tts-generate") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || !self.voice_tts_registered_runs.insert(run_id.to_owned()) { return; }
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let request_metadata = run.pointer("/inputs/requestPath").and_then(Value::as_str).and_then(local_voice_request_metadata);
        let expected_request_id = request_metadata.as_ref().map(|(request_id, _, _, _)| request_id.as_str());
        let expected_purpose = request_metadata.as_ref().map(|(_, purpose, _, _)| purpose.as_str()).unwrap_or("audition");
        let expected_approved_audition_id = request_metadata.as_ref().and_then(|(_, _, audition_id, _)| audition_id.as_deref());
        let expected_request_sha256 = request_metadata.as_ref().map(|(_, _, _, request_sha)| request_sha.as_str());
        let draft_id = self.projects.iter().find(|project| project.project_id == project_id).and_then(|project| project.draft_id.clone());
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let receipt = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| entry.get("message").and_then(Value::as_str)
                .and_then(|line| serde_json::from_str::<Value>(line).ok()));
        let mut receipt_error = None;
        let mut artifacts = Vec::new();
        let mut operation_status = if status == "completed" { "completed" } else { "failed" };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);

        if status == "completed" {
            match receipt.as_ref() {
                None => { operation_status = "failed"; operation_error = Some("La commande vocale s’est terminée sans reçu JSON.".to_owned()); }
                Some(receipt) if script_id == "audio.tts-preflight" => {
                    if receipt.get("format").and_then(Value::as_str) != Some("track-content-voice-tts-preflight-v1")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("ready").and_then(Value::as_bool) != Some(true)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                        || receipt.get("requestId").and_then(Value::as_str) != expected_request_id.as_deref()
                        || receipt.get("requestSha256").and_then(Value::as_str) != expected_request_sha256
                        || receipt.get("purpose").and_then(Value::as_str) != Some(expected_purpose)
                        || receipt.get("approvedAuditionRequestId").and_then(Value::as_str) != expected_approved_audition_id
                    {
                        operation_status = "failed";
                        operation_error = Some("Le reçu Edge TTS ne correspond pas au projet ou au préflight v1.".to_owned());
                    }
                }
                Some(receipt) => {
                    let artifacts_json = receipt.get("artifacts").and_then(Value::as_array);
                    if receipt.get("format").and_then(Value::as_str) != Some("track-content-voice-tts-result-v1")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("status").and_then(Value::as_str) != Some("completed")
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                        || receipt.get("requestId").and_then(Value::as_str) != expected_request_id.as_deref()
                        || receipt.get("requestSha256").and_then(Value::as_str) != expected_request_sha256
                        || receipt.get("purpose").and_then(Value::as_str) != Some(expected_purpose)
                        || receipt.get("approvedAuditionRequestId").and_then(Value::as_str) != expected_approved_audition_id
                        || artifacts_json.is_none_or(|items| items.len() != 3)
                    {
                        operation_status = "failed";
                        operation_error = Some("Le reçu de narration ne correspond pas au projet ou au schéma v1.".to_owned());
                    } else if let Some(items) = artifacts_json {
                        let request_id = expected_request_id.as_deref().unwrap_or_default();
                        let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
                        let expected_dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
                            .map(|root| root.join("TrackContent").join("Desktop").join("artifacts").join("voice")
                                .join(&project_key[..24]).join(format!("tts-{request_id}")))
                            .and_then(|path| path.canonicalize().ok());
                        if expected_dir.is_none() {
                            operation_status = "failed";
                            operation_error = Some("Le dossier de résultats Edge TTS est absent de la bibliothèque Desktop attendue.".to_owned());
                        }
                        let mut registered_kinds = BTreeSet::new();
                        for (index, item) in items.iter().enumerate() {
                            if operation_status == "failed" { break; }
                            let storage_ref = item.get("storageRef").and_then(Value::as_str).unwrap_or_default();
                            let artifact_path = match local_desktop_artifact_path(storage_ref) {
                                Ok(path) => path,
                                Err(error) => { receipt_error = Some(error); break; }
                            };
                            let kind = item.get("kind").and_then(Value::as_str).unwrap_or_default();
                            let expected_name = match kind {
                                "audio" => "narration.mp3",
                                "subtitle" => "narration-mot-par-mot.srt",
                                "report" => "rapport.json",
                                _ => "",
                            };
                            if expected_name.is_empty() || artifact_path.parent() != expected_dir.as_deref()
                                || artifact_path.file_name().and_then(|name| name.to_str()) != Some(expected_name)
                                || !registered_kinds.insert(kind.to_owned())
                            {
                                receipt_error = Some(format!("La sortie vocale {} ne correspond pas au dossier ou au nom attendu.", index + 1));
                                break;
                            }
                            let bytes = match std::fs::read(&artifact_path) {
                                Ok(bytes) => bytes,
                                Err(error) => { receipt_error = Some(format!("Impossible de lire {} : {error}", artifact_path.display())); break; }
                            };
                            let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
                            let expected_sha = item.get("sha256").and_then(Value::as_str).unwrap_or_default();
                            if expected_sha.len() != 64 || !actual_sha.eq_ignore_ascii_case(expected_sha)
                                || item.get("sizeBytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
                            {
                                receipt_error = Some(format!("La taille ou l’empreinte SHA-256 de la sortie vocale {} ne correspond pas au reçu.", index + 1));
                                break;
                            }
                            let mut metadata = item.get("metadata").and_then(Value::as_object).cloned().unwrap_or_default();
                            metadata.insert("requestId".to_owned(), json!(request_id));
                            metadata.insert("sizeBytes".to_owned(), json!(bytes.len()));
                            artifacts.push(ArtifactRecord {
                                artifact_id: format!("voice-tts-{}-{index}", receipt.get("requestId").and_then(Value::as_str).unwrap_or(run_id)),
                                project_id: project_id.clone(), tool_id: "voice".to_owned(),
                                kind: kind.to_owned(),
                                name: item.get("name").and_then(Value::as_str).unwrap_or("Résultat voix").to_owned(),
                                mime_type: item.get("mimeType").and_then(Value::as_str).unwrap_or("application/octet-stream").to_owned(),
                                storage_ref: artifact_path.to_string_lossy().into_owned(), sha256: actual_sha, prompt: None,
                                metadata: Value::Object(metadata),
                                created_at_ms, updated_at_ms: created_at_ms,
                            });
                        }
                        if let Some(error) = receipt_error.take() {
                            artifacts.clear(); operation_status = "failed"; operation_error = Some(error);
                        }
                        if operation_status != "failed" && registered_kinds != BTreeSet::from(["audio".to_owned(), "subtitle".to_owned(), "report".to_owned()]) {
                            artifacts.clear(); operation_status = "failed";
                            operation_error = Some("Le reçu Edge TTS ne contient pas exactement un MP3, un SRT et un rapport.".to_owned());
                        }
                    }
                }
            }
        }

        let outputs = receipt.clone().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id: format!("voice-agent-{run_id}"), project_id: project_id.clone(), draft_id,
            tool_id: "voice".to_owned(), status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id, "purpose": expected_purpose, "approvedAuditionRequestId": expected_approved_audition_id, "requestSha256": expected_request_sha256}), inputs: run.get("inputs").cloned().unwrap_or(Value::Null), outputs,
            error: operation_error.clone(), created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        let saved = Database::open().and_then(|mut database| {
            if artifacts.is_empty() { database.save_operation_record(&operation)?; }
            else { database.save_operation_and_artifacts(&operation, &artifacts)?; }
            Ok((database.list_operations(&project_id)?, database.list_artifacts(&project_id)?))
        });
        match saved {
            Ok((operations, registered_artifacts)) => {
                if project_id == self.project_id {
                    self.operations = operations;
                    self.voice_tts_artifacts = registered_artifacts.into_iter().filter(|artifact| artifact.tool_id == "voice").collect();
                    self.voice_tts_error = operation_error;
                    if script_id == "audio.tts-preflight" && operation_status == "completed" {
                        if let Some(receipt) = receipt.as_ref() {
                            if receipt.get("requestId").and_then(Value::as_str) == Some(self.voice_tts_request_id.as_str()) {
                                self.voice_tts_preflight = Some(receipt.clone());
                                self.voice_tts_notice = Some("Edge TTS, FFmpeg, destination et bail partagé vérifiés. Le texte n’a pas été transmis.".to_owned());
                            }
                        }
                    } else if script_id == "audio.tts-generate" && operation_status == "completed" {
                        if expected_purpose == "audition" {
                            self.voice_tts_audition_result = receipt.clone();
                            self.voice_tts_audition_opened_request_id = None;
                            self.voice_tts_approved_signature = None;
                            self.voice_tts_approved_audition_request_id = None;
                            self.voice_tts_notice = Some("Audition enregistrée. Ouvre et écoute le MP3, puis valide explicitement la voix avant toute narration complète.".to_owned());
                        } else {
                            self.voice_tts_result = receipt.clone();
                            self.voice_tts_notice = Some("La narration complète, son SRT et son rapport ont été vérifiés et enregistrés dans les résultats du projet.".to_owned());
                        }
                    }
                }
            }
            Err(error) => {
                if let Ok(mut database) = Database::open() {
                    let mut failed = operation.clone();
                    failed.status = "failed".to_owned();
                    failed.error = Some(format!("Résultat vocal non inscrit dans SQLite : {error}"));
                    let _ = database.save_operation_record(&failed);
                }
                if project_id == self.project_id { self.voice_tts_error = Some(format!("Le résultat n’a pas été inscrit dans SQLite : {error}")); }
            }
        }
    }

    fn process_visual_variation_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !script_id.starts_with("capcut.visual-variation-") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.visual_variation_registered_run_id == run_id { return; }
        self.visual_variation_registered_run_id = run_id.to_owned();

        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        let draft_id = run.pointer("/inputs/draftId").and_then(Value::as_str).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let receipt = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| entry.get("message").and_then(Value::as_str)
                .and_then(|line| serde_json::from_str::<Value>(line).ok()));

        let registration = (|| -> Result<(OperationRecord, Vec<ArtifactRecord>), String> {
            if status != "completed" {
                return Err(run.get("error").and_then(Value::as_str)
                    .unwrap_or("L’action de variation visuelle s’est interrompue.").to_owned());
            }
            let receipt = receipt.as_ref().ok_or_else(|| "Le script s’est terminé sans reçu JSON consultable.".to_owned())?;
            let expected_project = run.pointer("/inputs/projectId").and_then(Value::as_str).unwrap_or_default();
            let expected_title = run.pointer("/inputs/projectTitle").and_then(Value::as_str).unwrap_or_default();
            let linked = self.projects.iter().find(|project| project.project_id == project_id);
            if project_id.is_empty() || expected_project != project_id
                || linked.is_none_or(|project| project.draft_id.as_deref() != Some(draft_id)
                    || project.title != expected_title || project.capcut_title.as_deref() != Some(expected_title))
            {
                return Err("Le reçu ne correspond pas au projectId, au draftId et aux titres Studio/CapCut liés.".to_owned());
            }

            match script_id {
                "capcut.visual-variation-inspect" => {
                    if receipt.get("format").and_then(Value::as_str) != Some("track-content-visual-variation-inspect")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.pointer("/report/draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.pointer("/report/name").and_then(Value::as_str) != Some(expected_title)
                    {
                        return Err("Le reçu d’inspection ne correspond pas au brouillon actif ou au schéma v1.".to_owned());
                    }
                    if project_id == self.project_id {
                        self.visual_variation_report = receipt.get("report").cloned();
                        self.visual_variation_preflight = None;
                        let ids: BTreeSet<String> = self.visual_variation_report.as_ref()
                            .and_then(|report| report.get("media")).and_then(Value::as_array).into_iter().flatten()
                            .filter_map(|item| item.get("mediaId").and_then(Value::as_str).map(str::to_owned)).collect();
                        self.visual_variation_selected_ids.retain(|id| ids.contains(id));
                    }
                }
                "capcut.visual-variation-preflight" => {
                    if receipt.get("format").and_then(Value::as_str) != Some("track-content-visual-variation-preflight")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("projectTitle").and_then(Value::as_str) != Some(expected_title)
                    {
                        return Err("Le reçu du précontrôle ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
                    }
                    if let Some(report) = receipt.get("report") {
                        if report.get("draftId").and_then(Value::as_str) != Some(draft_id) {
                            return Err("Le précontrôle contient un rapport d’un autre brouillon.".to_owned());
                        }
                        if project_id == self.project_id {
                            self.visual_variation_report = Some(report.clone());
                        }
                    }
                    if project_id == self.project_id { self.visual_variation_preflight = Some(receipt.clone()); }
                }
                "capcut.visual-variation-mirror" | "capcut.visual-variation-render" => {
                    if receipt.get("format").and_then(Value::as_str) != Some("track-content-visual-variation-result")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("status").and_then(Value::as_str) != Some("completed")
                    {
                        return Err("Le reçu de variation ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
                    }
                    if script_id == "capcut.visual-variation-mirror" {
                        if receipt.get("action").and_then(Value::as_str) != Some("mirror") {
                            return Err("Le reçu n’annonce pas l’action miroir demandée.".to_owned());
                        }
                        let result = receipt.get("result").ok_or_else(|| "Le rapport miroir est absent.".to_owned())?;
                        if result.get("safeCopy").and_then(Value::as_bool) != Some(true)
                            || result.pointer("/audit/originalUnchanged").and_then(Value::as_bool) != Some(true)
                            || result.pointer("/audit/timelinesInSync").and_then(Value::as_bool) != Some(true)
                        {
                            return Err("La copie n’a pas passé l’audit de préservation de l’original et de synchronisation des timelines.".to_owned());
                        }
                        if let Some(copy) = result.get("copy").filter(|copy| !copy.is_null()) {
                            if copy.get("name").and_then(Value::as_str) != Some(expected_title)
                                || copy.get("draftId").and_then(Value::as_str).is_none_or(str::is_empty)
                            {
                                return Err("La copie vérifiée ne porte pas le titre exact ou un draftId valide.".to_owned());
                            }
                            let mut pending = copy.clone();
                            if let Some(object) = pending.as_object_mut() {
                                object.insert("sourceDraftId".to_owned(), json!(draft_id));
                                object.insert("agentRunId".to_owned(), json!(run_id));
                            }
                            if project_id == self.project_id { self.visual_variation_pending_copy = Some(pending); }
                        } else {
                            self.visual_variation_pending_copy = None;
                        }
                    } else if receipt.get("action").and_then(Value::as_str) != Some("render") {
                        return Err("Le reçu n’annonce pas l’action de rendu demandée.".to_owned());
                    }
                }
                _ => return Ok((
                    OperationRecord {
                        operation_id: format!("visual-variation-agent-{run_id}"), project_id: project_id.to_owned(),
                        draft_id: Some(draft_id.to_owned()), tool_id: "visual-variation".to_owned(), status: "failed".to_owned(),
                        settings: json!({"scriptId": script_id}), inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
                        outputs: Value::Null, error: Some("Commande de variation visuelle inconnue.".to_owned()),
                        created_at_ms: run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default(),
                        started_at_ms, completed_at_ms, duration_ms: started_at_ms.zip(completed_at_ms).map(|(a,b)| (b-a).max(0)),
                    }, Vec::new()
                )),
            }

            let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
            let artifacts_json = receipt.get("artifacts").and_then(Value::as_array).ok_or_else(|| "Le reçu ne déclare aucun artefact.".to_owned())?;
            if artifacts_json.is_empty() { return Err("Le reçu ne déclare aucun artefact.".to_owned()); }
            let mut artifacts = Vec::with_capacity(artifacts_json.len());
            for (index, item) in artifacts_json.iter().enumerate() {
                let storage_ref = item.get("storageRef").and_then(Value::as_str).ok_or_else(|| format!("L’artefact {} n’a pas de chemin Desktop.", index + 1))?;
                let path = local_desktop_artifact_path(storage_ref)?;
                let bytes = std::fs::read(&path).map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
                let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
                let expected_sha = item.get("sha256").and_then(Value::as_str).unwrap_or_default();
                if expected_sha.len() != 64 || !actual_sha.eq_ignore_ascii_case(expected_sha)
                    || item.get("sizeBytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
                {
                    return Err(format!("La taille ou l’empreinte SHA-256 de l’artefact {} ne correspond pas au reçu.", index + 1));
                }
                let name = item.get("name").and_then(Value::as_str).unwrap_or("Résultat de variation").to_owned();
                let kind = item.get("kind").and_then(Value::as_str).unwrap_or("report").to_owned();
                let mime_type = item.get("mimeType").and_then(Value::as_str).unwrap_or("application/json").to_owned();
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("visual-variation-agent-{run_id}-{index}"), project_id: project_id.to_owned(),
                    tool_id: "visual-variation".to_owned(), kind, name, mime_type, storage_ref: path.to_string_lossy().into_owned(),
                    sha256: actual_sha, prompt: None, metadata: item.get("metadata").cloned().unwrap_or_else(|| json!({"agentRunId": run_id})),
                    created_at_ms, updated_at_ms: created_at_ms,
                });
            }
            let receipt_status = if script_id == "capcut.visual-variation-preflight"
                && receipt.get("status").and_then(Value::as_str) == Some("blocked") { "blocked" }
                else { "completed" };
            let operation = OperationRecord {
                operation_id: format!("visual-variation-agent-{run_id}"), project_id: project_id.to_owned(),
                draft_id: Some(draft_id.to_owned()), tool_id: "visual-variation".to_owned(), status: receipt_status.to_owned(),
                settings: json!({"scriptId": script_id, "recipeId": run.pointer("/inputs/recipeId"), "targetAction": run.pointer("/inputs/targetAction"), "desiredHorizontal": run.pointer("/inputs/desiredHorizontal")}),
                inputs: run.get("inputs").cloned().unwrap_or(Value::Null), outputs: receipt.clone(), error: None,
                created_at_ms, started_at_ms, completed_at_ms,
                duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
            };
            Ok((operation, artifacts))
        })();

        match registration {
            Ok((operation, artifacts)) => {
                let save = Database::open().and_then(|mut database| {
                    if artifacts.is_empty() { database.save_operation_record(&operation) }
                    else { database.save_operation_and_artifacts(&operation, &artifacts) }
                });
                match save {
                    Ok(()) => {
                        self.visual_variation_error = None;
                        self.visual_variation_notice = Some(if operation.status == "blocked" {
                            "Précontrôle enregistré : une ou plusieurs gardes bloquent cette action.".to_owned()
                        } else if project_id == self.project_id {
                            "Résultat vérifié, empreintes contrôlées et enregistrés dans le projet actif.".to_owned()
                        } else {
                            format!("Résultat vérifié et enregistré dans le projet {project_id}.")
                        });
                        self.refresh_operations();
                    }
                    Err(error) => self.record_visual_variation_failure(run, &format!("Le résultat n’a pas pu être enregistré dans SQLite : {error}")),
                }
            }
            Err(error) => self.record_visual_variation_failure(run, &error),
        }
    }

    fn record_visual_variation_failure(&mut self, run: &Value, reason: &str) {
        self.visual_variation_error = Some(reason.to_owned());
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" { return; }
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let operation = OperationRecord {
            operation_id: format!("visual-variation-agent-{}", run.get("runId").and_then(Value::as_str).unwrap_or("run-inconnu")),
            project_id: project_id.to_owned(), draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "visual-variation".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") { "cancelled" } else { "failed" }.to_owned(),
            settings: json!({"scriptId": run.get("scriptId")}), inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: Value::Null, error: Some(reason.to_owned()), created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => self.refresh_operations(),
            Err(error) => self.visual_variation_error = Some(format!("{reason} · et la consignation de cet échec a aussi échoué : {error}")),
        }
    }

    fn link_visual_variation_copy(&mut self, copy: &Value) {
        self.visual_variation_error = None;
        self.visual_variation_notice = None;
        let project_id = self.project_id.clone();
        let expected_draft_id = copy.get("sourceDraftId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let Some(project) = self.projects.iter().find(|project| project.project_id == project_id).cloned() else {
            self.visual_variation_error = Some("Le projet actif n’existe plus dans la bibliothèque Desktop.".to_owned());
            return;
        };
        let new_draft_id = copy.get("draftId").and_then(Value::as_str).unwrap_or_default();
        let copy_title = copy.get("name").and_then(Value::as_str).unwrap_or_default();
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || project.title != copy_title || expected_draft_id.is_empty() || expected_draft_id != self.draft_id || new_draft_id.is_empty()
        {
            self.visual_variation_error = Some("La copie ne peut être liée : le titre doit correspondre exactement et les draftId source/copie doivent être présents.".to_owned());
            return;
        }
        let run_id = copy.get("agentRunId").and_then(Value::as_str)
            .or_else(|| self.script_run.as_ref().and_then(|run| run.get("runId")).and_then(Value::as_str)).unwrap_or("unknown");
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let decision = OperationRecord {
            operation_id: format!("visual-variation-link-{}", run_id), project_id: project_id.clone(),
            draft_id: Some(new_draft_id.to_owned()), tool_id: "visual-variation".to_owned(), status: "completed".to_owned(),
            settings: json!({"decision": "replace-capcut-link", "explicitDesktopConfirmation": true}),
            inputs: json!({"expectedDraftId": expected_draft_id, "newDraftId": new_draft_id, "exactTitle": project.title, "agentRunId": run_id}),
            outputs: json!({"copy": copy}), error: None, created_at_ms: now_ms, started_at_ms: Some(now_ms),
            completed_at_ms: Some(now_ms), duration_ms: Some(0),
        };
        match Database::open().and_then(|mut database| database.replace_capcut_link_with_decision(
            &project_id, &expected_draft_id, new_draft_id, &project.title, &decision,
        )).and_then(|()| Database::open().and_then(|database| Ok((database.list_projects()?, database.list_operations(&project_id)?, database.list_artifacts(&project_id)?)))) {
            Ok((projects, operations, artifacts)) => {
                self.projects = projects;
                self.operations = operations;
                self.artifacts = artifacts;
                self.draft_id = new_draft_id.to_owned();
                self.visual_variation_pending_copy = None;
                self.visual_variation_notice = Some("La copie vérifiée est maintenant liée. La décision et la nouvelle liaison ont été enregistrées ensemble.".to_owned());
            }
            Err(error) => self.visual_variation_error = Some(error),
        }
    }

    fn ensure_media_catalog_loaded(&mut self) {
        if self.project_id.trim().is_empty() {
            self.media_records.clear();
            self.media_loaded_project_id.clear();
            self.media_error = Some("Sélectionne un projet natif avant de classifier ses médias.".to_owned());
            return;
        }
        if self.media_loaded_project_id == self.project_id { return; }
        let project_id = self.project_id.clone();
        let result = Database::open().and_then(|database| {
            let (revision, content) = database.load_project_revision(&project_id)?;
            let artifacts = database.list_artifacts(&project_id)?;
            let desktop_assets = database.list_project_media_assets(&project_id)?;
            let operations = database.list_operations(&project_id)?;
            Ok((revision, content, artifacts, desktop_assets, operations))
        });
        match result {
            Ok((revision, content, artifacts, desktop_assets, operations)) => {
                let now = crate::media::now_iso8601();
                let artifact_values = crate::media::artifact_values(&artifacts);
                let desktop_asset_values = crate::media::media_asset_values(&desktop_assets);
                self.media_records = crate::media::reconcile_catalog(
                    &content, &artifact_values, &desktop_asset_values, None, &now,
                );
                self.media_loaded_revision = revision;
                self.media_loaded_project_id = project_id;
                self.media_dirty = false;
                self.operations = operations;
                self.media_error = None;
                self.media_notice = Some(format!("Catalogue chargé depuis la révision {revision} du projet."));
            }
            Err(error) => {
                self.media_records.clear();
                self.media_error = Some(error);
            }
        }
    }

    fn save_media_catalog(&mut self) {
        if self.project_id.is_empty() || self.media_loaded_project_id != self.project_id {
            self.media_error = Some("Recharge le catalogue du projet actif avant de l’enregistrer.".to_owned());
            return;
        }
        if !self.media_dirty {
            self.media_notice = Some(format!("Aucune modification à enregistrer · révision {}.", self.media_loaded_revision));
            return;
        }
        let project_id = self.project_id.clone();
        let started_at_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let summary = crate::media::summarize(&self.media_records);
        let operation = OperationRecord {
            operation_id: format!("media-catalog-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.clone(), draft_id: None, tool_id: "media".to_owned(), status: "completed".to_owned(),
            settings: json!({"catalogVersion": 4}),
            inputs: json!({"expectedRevision": self.media_loaded_revision, "mediaCount": summary.media_count}),
            outputs: json!({"localRevision": self.media_loaded_revision + 1, "classification": summary.classification, "classifiedCount": summary.classified_count, "unclassifiedCount": summary.unclassified_count}),
            error: None, created_at_ms: started_at_ms, started_at_ms: Some(started_at_ms), completed_at_ms: Some(started_at_ms), duration_ms: Some(0),
        };
        let result = Database::open().and_then(|mut database| {
            let (current_revision, mut content) = database.load_project_revision(&project_id)?;
            if current_revision != self.media_loaded_revision {
                return Err(format!("Le projet est maintenant à la révision {current_revision}; tes modifications restent en mémoire. Recharge avant de les enregistrer."));
            }
            let object = content.as_object_mut().ok_or_else(|| "Le contenu actif du projet n’est pas un objet JSON.".to_owned())?;
            object.insert("media".to_owned(), serde_json::to_value(&self.media_records)
                .map_err(|error| format!("Impossible de préparer le catalogue à sauvegarder : {error}"))?);
            database.save_project_revision_and_operation(&project_id, current_revision, &content, &operation)
        });
        match result {
            Ok(revision) => {
                self.media_loaded_revision = revision;
                self.media_dirty = false;
                self.media_notice = Some(format!("Catalogue enregistré dans la révision locale {revision}."));
                self.refresh_projects();
                self.refresh_operations();
            }
            Err(error) => {
                let mut failed = operation;
                failed.status = "failed".to_owned();
                failed.error = Some(error.clone());
                failed.completed_at_ms = Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default());
                let journal_error = Database::open().and_then(|mut database| database.save_operation_record(&failed)).err();
                self.media_error = Some(if let Some(journal_error) = journal_error {
                    format!("{error} · l’échec du journal local est aussi visible : {journal_error}")
                } else { error });
                self.refresh_operations();
            }
        }
    }

    fn import_capcut_media_report(&mut self) {
        if self.draft_id.is_empty() {
            self.media_error = Some("Le projet actif n’a pas de liaison CapCut.".to_owned());
            return;
        }
        let Some(report) = self.visual_variation_report.as_ref().filter(|report| {
            report.get("draftId").and_then(Value::as_str) == Some(self.draft_id.as_str())
        }).cloned() else {
            self.media_error = Some("Aucun rapport d’inspection du draft actif n’est chargé. Inspecte d’abord le brouillon dans Variations visuelles.".to_owned());
            return;
        };
        let serialized = match serde_json::to_value(&self.media_records) {
            Ok(value) => value,
            Err(error) => { self.media_error = Some(format!("Impossible de fusionner le catalogue : {error}")); return; }
        };
        let content = serde_json::json!({"media": serialized});
        let next = crate::media::reconcile_catalog(&content, &[], &[], Some(&report), &crate::media::now_iso8601());
        let imported = next.len().saturating_sub(self.media_records.len());
        if next == self.media_records {
            self.media_notice = Some("L’inventaire inspecté ne contient aucun nouveau média à importer.".to_owned());
            return;
        }
        self.media_records = next;
        self.media_dirty = true;
        self.media_error = None;
        self.media_notice = Some(format!("Inventaire CapCut fusionné · {imported} nouveau(x) média(s). Enregistre la révision pour le conserver."));
    }

    fn ensure_voice_tts_loaded(&mut self) {
        if self.voice_tts_loaded_project_id == self.project_id { return; }
        self.voice_tts_loaded_project_id = self.project_id.clone();
        self.voice_tts_text.clear();
        self.voice_tts_purpose = "audition".to_owned();
        self.voice_tts_approved_audition_request_id = None;
        self.voice_tts_language = "auto".to_owned();
        self.voice_tts_voice = "male".to_owned();
        self.voice_tts_profile = "natural".to_owned();
        self.voice_tts_settings = voice_tts_default_settings();
        self.voice_tts_request_path = None;
        self.voice_tts_request_id.clear();
        self.voice_tts_request_sha256.clear();
        self.voice_tts_request_stale = false;
        self.voice_tts_preflight = None;
        self.voice_tts_result = None;
        self.voice_tts_audition_result = None;
        self.voice_tts_audition_opened_request_id = None;
        self.voice_tts_approved_signature = None;
        self.voice_tts_error = None;
        self.voice_tts_notice = None;
        if self.project_id.is_empty() { self.voice_tts_artifacts.clear(); return; }
        let loaded = (|| -> Result<(), String> {
            let database = Database::open()?;
            let operations = database.list_operations(&self.project_id)?;
            self.voice_tts_artifacts = database.list_artifacts(&self.project_id)?.into_iter()
                .filter(|artifact| artifact.tool_id == "voice").collect();
            let latest_generation = operations.iter().find(|operation| {
                operation.tool_id == "voice" && operation.settings.get("scriptId").and_then(Value::as_str) == Some("audio.tts-generate")
                    && operation.status == "completed"
                    && operation.outputs.get("format").and_then(Value::as_str) == Some("track-content-voice-tts-result-v1")
                    && operation.outputs.get("purpose").and_then(Value::as_str) == Some("narration")
            });
            if let Some(operation) = latest_generation { self.voice_tts_result = Some(operation.outputs.clone()); }
            let latest_audition = operations.iter().find(|operation| {
                operation.tool_id == "voice" && operation.settings.get("scriptId").and_then(Value::as_str) == Some("audio.tts-generate")
                    && operation.status == "completed"
                    && operation.outputs.get("format").and_then(Value::as_str) == Some("track-content-voice-tts-result-v1")
                    && operation.outputs.get("purpose").and_then(Value::as_str) == Some("audition")
            });
            if let Some(operation) = latest_audition { self.voice_tts_audition_result = Some(operation.outputs.clone()); }
            let Some(operation) = operations.iter().find(|operation| {
                operation.tool_id == "voice" && matches!(operation.settings.get("scriptId").and_then(Value::as_str), Some("audio.tts-preflight" | "audio.tts-generate"))
            }) else { return Ok(()); };
            let Some(request_path) = operation.inputs.get("requestPath").and_then(Value::as_str).map(PathBuf::from) else { return Ok(()); };
            let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return Ok(()); };
            let input_root = local_app_data.join("TrackContent").join("Desktop").join("agent-inputs");
            let canonical_root = input_root.canonicalize().map_err(|error| format!("Demandes vocales Desktop inaccessibles : {error}"))?;
            let canonical_request = request_path.canonicalize().map_err(|error| format!("Dernière demande vocale introuvable : {error}"))?;
            let info = std::fs::symlink_metadata(&canonical_request).map_err(|error| format!("Métadonnées de la demande vocale indisponibles : {error}"))?;
            if !canonical_request.starts_with(&canonical_root) || !info.is_file() || info.file_type().is_symlink() || info.len() > 512 * 1024 {
                return Err("La dernière demande vocale n’est pas un fichier Desktop valide.".to_owned());
            }
            let bytes = std::fs::read(&canonical_request).map_err(|error| format!("Lecture de la demande vocale impossible : {error}"))?;
            self.voice_tts_request_sha256 = format!("{:x}", sha2::Sha256::digest(&bytes));
            let request: Value = serde_json::from_slice(&bytes).map_err(|error| format!("La dernière demande vocale est illisible : {error}"))?;
            if request.get("project_id").and_then(Value::as_str) != Some(self.project_id.as_str()) { return Ok(()); }
            let text = request.get("text").and_then(Value::as_str).unwrap_or_default();
            if text.chars().count() > 20_000 { return Err("Le texte de la dernière demande dépasse la limite vocale.".to_owned()); }
            self.voice_tts_text = text.to_owned();
            self.voice_tts_purpose = request.get("purpose").and_then(Value::as_str).unwrap_or("audition").to_owned();
            self.voice_tts_language = request.get("language").and_then(Value::as_str).unwrap_or("auto").to_owned();
            self.voice_tts_voice = request.get("voice").and_then(Value::as_str).unwrap_or("male").to_owned();
            self.voice_tts_profile = request.get("profile").and_then(Value::as_str).unwrap_or("natural").to_owned();
            if let Some(settings) = request.get("settings").and_then(Value::as_object) {
                for key in ["rate", "pitch", "volume", "bass", "presence", "brilliance"] {
                    if let Some(value) = settings.get(key).and_then(Value::as_i64).and_then(|value| i32::try_from(value).ok()) {
                        self.voice_tts_settings.insert(key.to_owned(), value);
                    }
                }
            }
            self.voice_tts_request_id = request.get("request_id").and_then(Value::as_str).unwrap_or_default().to_owned();
            self.voice_tts_request_path = Some(canonical_request);
            if let Some(request_path) = self.voice_tts_request_path.clone() {
                self.module_action_id = "audio.tts-preflight".to_owned();
                self.script_selected_id = self.module_action_id.clone();
                self.script_inputs.clear();
                self.script_inputs.insert("requestPath".to_owned(), request_path.display().to_string());
                self.script_inputs.insert("requestSha256".to_owned(), self.voice_tts_request_sha256.clone());
            }
            self.voice_tts_notice = Some("Dernière demande locale rechargée. Relance le précontrôle avant de générer.".to_owned());
            Ok(())
        })();
        if let Err(error) = loaded { self.voice_tts_error = Some(error); }
    }

    fn prepare_voice_tts_request(&mut self) {
        self.voice_tts_error = None;
        self.voice_tts_notice = None;
        if self.script_run.as_ref().is_some_and(|run| {
            matches!(run.get("scriptId").and_then(Value::as_str), Some("audio.tts-preflight" | "audio.tts-generate"))
                && run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            self.voice_tts_error = Some("Attends la fin ou l’annulation de l’action vocale en cours avant de préparer une autre demande.".to_owned());
            return;
        }
        if self.project_id.is_empty() || self.project_id == "desktop-global"
            || !self.projects.iter().any(|project| project.project_id == self.project_id)
        {
            self.voice_tts_error = Some("Sélectionne un projet Desktop avant de préparer une narration.".to_owned());
            return;
        }
        let text = self.voice_tts_text.trim();
        let character_count = text.chars().count();
        let max_characters = if self.voice_tts_purpose == "audition" { 1_500 } else { 20_000 };
        if character_count == 0 || character_count > max_characters {
            self.voice_tts_error = Some(format!("Le texte doit contenir de 1 à {max_characters} caractères (actuellement {character_count})."));
            return;
        }
        if self.voice_tts_purpose == "audition" {
            let paragraphs: Vec<_> = text.lines().map(str::trim).filter(|paragraph| !paragraph.is_empty()).collect();
            if paragraphs.len() < 2 || !paragraphs[1].chars().any(char::is_numeric) {
                self.voice_tts_error = Some("L’audition doit contenir une ouverture, puis un second paragraphe avec un nombre écrit en chiffres.".to_owned());
                return;
            }
        } else if self.voice_tts_approved_audition_request_id.is_none() || self.voice_tts_approved_signature.is_none() {
            self.voice_tts_error = Some("La narration complète doit référencer une audition que tu as écoutée et validée.".to_owned());
            return;
        }
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            self.voice_tts_error = Some("LOCALAPPDATA est absent; la demande Desktop ne peut pas être créée.".to_owned());
            return;
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let settings = json!({
            "rate": self.voice_tts_settings.get("rate").copied().unwrap_or(2),
            "pitch": self.voice_tts_settings.get("pitch").copied().unwrap_or(0),
            "volume": self.voice_tts_settings.get("volume").copied().unwrap_or(0),
            "bass": self.voice_tts_settings.get("bass").copied().unwrap_or(0),
            "presence": self.voice_tts_settings.get("presence").copied().unwrap_or(0),
            "brilliance": self.voice_tts_settings.get("brilliance").copied().unwrap_or(0),
        });
        let mut request = json!({
            "schema_version": 1,
            "request_id": request_id,
            "project_id": self.project_id,
            "purpose": self.voice_tts_purpose.as_str(),
            "text": text,
            "language": self.voice_tts_language,
            "voice": self.voice_tts_voice,
            "profile": self.voice_tts_profile,
            "settings": settings,
        });
        if self.voice_tts_purpose == "narration" {
            request["approved_audition_request_id"] = json!(self.voice_tts_approved_audition_request_id.as_deref());
        }
        let request_dir = local_app_data.join("TrackContent").join("Desktop").join("agent-inputs");
        let request_path = request_dir.join(format!("voice-tts-{request_id}.json"));
        let request_bytes = match serde_json::to_vec_pretty(&request) {
            Ok(bytes) => bytes,
            Err(error) => { self.voice_tts_error = Some(format!("Impossible de sérialiser la demande vocale : {error}")); return; }
        };
        let request_sha256 = format!("{:x}", sha2::Sha256::digest(&request_bytes));
        let saved = (|| -> Result<(), String> {
            std::fs::create_dir_all(&request_dir).map_err(|error| format!("Impossible de préparer agent-inputs : {error}"))?;
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&request_path)
                .map_err(|error| format!("Impossible d’écrire la demande vocale : {error}"))?;
            std::io::Write::write_all(&mut file, &request_bytes).and_then(|_| file.sync_all())
                .map_err(|error| format!("Écriture de la demande vocale incomplète : {error}"))
        })();
        match saved {
            Ok(()) => {
                self.voice_tts_request_path = Some(request_path.clone());
                self.voice_tts_request_id = request_id;
                self.voice_tts_request_sha256 = request_sha256.clone();
                self.voice_tts_request_stale = false;
                self.voice_tts_preflight = None;
                if self.voice_tts_purpose == "narration" { self.voice_tts_result = None; }
                self.module_action_id = "audio.tts-preflight".to_owned();
                self.script_selected_id = self.module_action_id.clone();
                self.script_inputs.clear();
                self.script_inputs.insert("requestPath".to_owned(), request_path.display().to_string());
                self.script_inputs.insert("requestSha256".to_owned(), request_sha256);
                self.script_plan = None;
                self.script_write_confirmed = false;
                self.voice_tts_notice = Some("Demande versionnée enregistrée dans agent-inputs. Lance le précontrôle allowlisté ci-dessous.".to_owned());
            }
            Err(error) => self.voice_tts_error = Some(error),
        }
    }

    fn prepare_voice_tts_generation(&mut self) {
        let ready = self.voice_tts_preflight.as_ref().is_some_and(|preflight| {
            preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
                && preflight.get("requestId").and_then(Value::as_str) == Some(self.voice_tts_request_id.as_str())
                && preflight.get("requestSha256").and_then(Value::as_str) == Some(self.voice_tts_request_sha256.as_str())
        });
        if self.voice_tts_request_stale || !ready {
            self.voice_tts_error = Some("Prépare une nouvelle demande puis termine son précontrôle avant de lancer Edge TTS.".to_owned());
            return;
        }
        if self.voice_tts_purpose == "narration" {
            let approved = self.voice_tts_approved_signature.as_deref();
            let current = self.voice_tts_preflight.as_ref().and_then(|preflight| voice_tts_signature(&self.project_id, preflight));
            let approved_id = self.voice_tts_approved_audition_request_id.as_deref();
            let preflight_id = self.voice_tts_preflight.as_ref().and_then(|preflight| preflight.get("approvedAuditionRequestId")).and_then(Value::as_str);
            if approved.is_none() || approved != current.as_deref() || approved_id.is_none() || approved_id != preflight_id {
                self.voice_tts_error = Some("Génère une audition courte, ouvre puis écoute son MP3 et valide explicitement cette même voix et ces réglages avant la narration complète.".to_owned());
                return;
            }
        }
        let Some(request_path) = self.voice_tts_request_path.clone() else {
            self.voice_tts_error = Some("Le chemin de la demande vocale est absent.".to_owned());
            return;
        };
        self.module_action_id = "audio.tts-generate".to_owned();
        self.script_selected_id = self.module_action_id.clone();
        self.script_inputs.clear();
        self.script_inputs.insert("requestPath".to_owned(), request_path.display().to_string());
        self.script_plan = None;
        self.script_write_confirmed = false;
        self.voice_tts_result = None;
        self.voice_tts_error = None;
        self.voice_tts_notice = Some(if self.voice_tts_purpose == "audition" {
            "Le précontrôle correspond à l’extrait. La génération de l’audition demandera une confirmation explicite.".to_owned()
        } else {
            "Une audition écoutée et validée correspond à cette voix et à ces réglages. La narration complète demandera une confirmation explicite.".to_owned()
        });
    }

    fn voice_tts_generation_allowed(&self) -> bool {
        if self.voice_tts_request_stale || self.voice_tts_request_path.is_none() { return false; }
        let Some(preflight) = self.voice_tts_preflight.as_ref() else { return false; };
        if preflight.get("ready").and_then(Value::as_bool) != Some(true)
            || preflight.get("projectId").and_then(Value::as_str) != Some(self.project_id.as_str())
            || preflight.get("requestId").and_then(Value::as_str) != Some(self.voice_tts_request_id.as_str())
            || preflight.get("requestSha256").and_then(Value::as_str) != Some(self.voice_tts_request_sha256.as_str()) { return false; }
        if self.voice_tts_purpose == "audition" { return true; }
        let Some(approved) = self.voice_tts_approved_signature.as_deref() else { return false; };
        let approved_id = self.voice_tts_approved_audition_request_id.as_deref();
        let preflight_id = preflight.get("approvedAuditionRequestId").and_then(Value::as_str);
        approved_id.is_some() && approved_id == preflight_id && voice_tts_signature(&self.project_id, preflight).as_deref() == Some(approved)
    }

    fn save_voice_tts_copy(&mut self, artifact: &ArtifactRecord) {
        let requested = PathBuf::from(self.voice_tts_export_path.trim());
        if !requested.is_absolute() {
            self.voice_tts_error = Some("Indique un chemin absolu pour enregistrer la copie du résultat.".to_owned());
            return;
        }
        if requested.exists() {
            self.voice_tts_error = Some("Le fichier de destination existe déjà; choisis un nouveau nom pour préserver son contenu.".to_owned());
            return;
        }
        let source = match local_desktop_artifact_path(&artifact.storage_ref) {
            Ok(path) => path,
            Err(error) => { self.voice_tts_error = Some(error); return; }
        };
        let copied = (|| -> Result<(), String> {
            let bytes = std::fs::read(&source).map_err(|error| format!("Lecture du résultat vocal impossible : {error}"))?;
            let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&requested)
                .map_err(|error| format!("Impossible de créer la copie : {error}"))?;
            std::io::Write::write_all(&mut output, &bytes).and_then(|_| output.sync_all())
                .map_err(|error| format!("La copie du résultat est incomplète : {error}"))
        })();
        match copied {
            Ok(()) => self.voice_tts_notice = Some(format!("Copie enregistrée : {}", requested.display())),
            Err(error) => { let _ = std::fs::remove_file(&requested); self.voice_tts_error = Some(error); }
        }
    }

    fn voice_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_voice_tts_loaded();
        ui.heading("Voix · Edge TTS");
        ui.label("Prépare une demande locale, vérifie les dépendances puis lance un profil à la fois. Le texte ne part qu’au moment de la génération confirmée.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte Desktop").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { &self.project_id }));
            ui.label(format!("draftId : {}", if self.draft_id.is_empty() { "aucune liaison" } else { &self.draft_id }));
            if ui.button("Changer le projet actif…").clicked() { self.screen = Screen::Projects; }
        });
        ui.add_space(10.0);
        let mut purpose_changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Étape");
            purpose_changed |= ui.selectable_value(&mut self.voice_tts_purpose, "audition".to_owned(), "Audition courte").changed();
            purpose_changed |= ui.selectable_value(&mut self.voice_tts_purpose, "narration".to_owned(), "Narration complète").changed();
        });
        let audition_mode = self.voice_tts_purpose == "audition";
        ui.label(egui::RichText::new(if audition_mode { "Texte d’audition représentatif" } else { "Texte de narration complète" }).strong());
        if audition_mode {
            ui.small("Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix avant de préparer la narration complète.");
        } else {
            ui.small("La narration complète reste verrouillée tant qu’une audition de cette voix, langue, profil et réglages n’a pas été écoutée et validée.");
        }
        let text_changed = ui.add(egui::TextEdit::multiline(&mut self.voice_tts_text).desired_rows(8).desired_width(f32::INFINITY)
            .hint_text(if audition_mode { "Ouverture + passage chiffré à écouter…" } else { "Texte complet à faire lire…" })).changed();
        let character_count = self.voice_tts_text.chars().count();
        let word_count = self.voice_tts_text.split_whitespace().count();
        let max_characters = if audition_mode { 1_500 } else { 20_000 };
        ui.small(format!("{character_count} / {max_characters} caractères · {word_count} mots · le texte est conservé dans la demande Desktop locale."));
        let mut controls_changed = false;
        let mut profile_changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Langue");
            egui::ComboBox::from_id_salt("voice-tts-language").selected_text(self.voice_tts_language.clone()).show_ui(ui, |ui| {
                for value in ["auto", "fr", "en", "es", "it", "de", "pt"] { controls_changed |= ui.selectable_value(&mut self.voice_tts_language, value.to_owned(), value).changed(); }
            });
            ui.label("Voix");
            let show_henri = matches!(self.voice_tts_language.as_str(), "auto" | "fr");
            egui::ComboBox::from_id_salt("voice-tts-voice").selected_text(self.voice_tts_voice.clone()).show_ui(ui, |ui| {
                for (value, label) in [("male", "Masculine"), ("female", "Féminine"), ("henri", "Henri · français")]
                    .into_iter().filter(|(value, _)| *value != "henri" || show_henri) {
                    controls_changed |= ui.selectable_value(&mut self.voice_tts_voice, value.to_owned(), label).changed();
                }
            });
            ui.label("Profil");
            egui::ComboBox::from_id_salt("voice-tts-profile").selected_text(self.voice_tts_profile.clone()).show_ui(ui, |ui| {
                for (value, label) in [("natural", "Naturelle"), ("warm", "Chaleureuse"), ("clear", "Claire"), ("dynamic", "Dynamique")] {
                    profile_changed |= ui.selectable_value(&mut self.voice_tts_profile, value.to_owned(), label).changed();
                }
            });
        });
        if profile_changed { self.voice_tts_settings = voice_tts_profile_settings(&self.voice_tts_profile); }
        controls_changed |= profile_changed;
        if !matches!(self.voice_tts_language.as_str(), "auto" | "fr") && self.voice_tts_voice == "henri" {
            self.voice_tts_voice = "male".to_owned();
            controls_changed = true;
        }
        if self.voice_tts_voice == "henri" && self.voice_tts_language == "auto" {
            ui.small("Henri n’est disponible que si la détection confirme le français.");
        }
        ui.label(egui::RichText::new("Réglages vocaux").strong());
        for (key, label, min, max, unit) in [
            ("rate", "Cadence", -30, 30, "%"), ("pitch", "Tonalité", -40, 40, "Hz"),
            ("volume", "Volume", -20, 20, "%"), ("bass", "Graves", -6, 6, "dB"),
            ("presence", "Présence", -6, 6, "dB"), ("brilliance", "Brillance", -6, 6, "dB"),
        ] {
            let value = self.voice_tts_settings.entry(key.to_owned()).or_default();
            ui.horizontal(|ui| {
                ui.label(format!("{label} · {value} {unit}"));
                controls_changed |= ui.add(egui::DragValue::new(value).range(min..=max).speed(1)).changed();
            });
        }
        if controls_changed {
            self.voice_tts_approved_signature = None;
            self.voice_tts_approved_audition_request_id = None;
        }
        if text_changed || controls_changed || purpose_changed {
            self.voice_tts_request_stale = true;
            self.voice_tts_preflight = None;
            self.script_plan = None;
            self.script_write_confirmed = false;
            self.voice_tts_notice = Some("Les réglages ont changé. Crée une nouvelle demande avant le prochain précontrôle.".to_owned());
        }
        let voice_run_active = self.script_run.as_ref().is_some_and(|run| {
            matches!(run.get("scriptId").and_then(Value::as_str), Some("audio.tts-preflight" | "audio.tts-generate"))
                && run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let can_prepare = !self.project_id.is_empty() && character_count > 0 && character_count <= max_characters && !voice_run_active;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(can_prepare, egui::Button::new(if audition_mode { "Préparer l’audition et le précontrôle" } else { "Préparer la narration et le précontrôle" })).clicked() { self.prepare_voice_tts_request(); }
            let ready = self.voice_tts_generation_allowed();
            if ui.add_enabled(ready, egui::Button::new("Passer à la génération Edge TTS →")).clicked() { self.prepare_voice_tts_generation(); }
        });
        if let Some(preflight) = &self.voice_tts_preflight {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Précontrôle Edge TTS prêt").strong());
                ui.label(format!("Moteur {} · voix {} · profil {}", preflight.get("engine").and_then(Value::as_str).unwrap_or("Edge TTS"), preflight.get("voiceId").and_then(Value::as_str).unwrap_or("—"), preflight.get("profile").and_then(Value::as_str).unwrap_or("—")));
                ui.label(format!("Étape : {}", if preflight.get("purpose").and_then(Value::as_str) == Some("narration") { "narration complète" } else { "audition" }));
                ui.label(format!("Espace estimé : {} Mio requis · {} Mio disponibles", preflight.pointer("/disk/requiredFreeMiB").and_then(Value::as_u64).unwrap_or(0), preflight.pointer("/disk/availableMiB").and_then(Value::as_u64).unwrap_or(0)));
            });
        }
        if let Some(error) = &self.voice_tts_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.voice_tts_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if self.voice_tts_request_stale && !self.voice_tts_request_id.is_empty() {
            ui.colored_label(egui::Color32::YELLOW, "La demande chargée ne correspond plus aux champs visibles. Génération désactivée jusqu’à sa recréation et un nouveau précontrôle.");
        }
        if self.voice_tts_purpose == "narration" {
            if self.voice_tts_approved_signature.is_none() {
                ui.colored_label(egui::Color32::YELLOW, "L’audition doit être générée, écoutée et validée avant de créer une narration complète.");
            } else if self.voice_tts_preflight.is_some() && !self.voice_tts_generation_allowed() {
                ui.colored_label(egui::Color32::YELLOW, "Le contrôle détecte une autre voix ou langue effective que l’audition validée. Prépare et valide une nouvelle audition pour cette narration.");
            }
        }
        ui.add_space(10.0);
        if self.voice_tts_request_path.is_some() && !self.voice_tts_request_stale {
            self.render_module_action_shortcuts(ui, "voice");
        } else {
            ui.small("Les actions allowlistées de précontrôle et de génération apparaissent après création d’une demande versionnée.");
        }
        if let Some(audition) = self.voice_tts_audition_result.clone() {
            let audition_id = audition.get("requestId").and_then(Value::as_str).unwrap_or_default().to_owned();
            let audio = self.voice_tts_artifacts.iter().find(|artifact| {
                artifact.kind == "audio" && artifact.metadata.get("requestId").and_then(Value::as_str) == Some(audition_id.as_str())
            }).cloned();
            let signature = voice_tts_signature(&self.project_id, &audition);
            ui.group(|ui| {
                ui.label(egui::RichText::new("Audition à écouter avant la narration complète").strong());
                ui.label(format!("{} · {} s · {} repères mot à mot", audition.get("voiceLabel").and_then(Value::as_str).unwrap_or("Edge TTS"), audition.get("durationSeconds").and_then(Value::as_f64).unwrap_or(0.0), audition.pointer("/wordTimingAudit/cueCount").and_then(Value::as_u64).unwrap_or(0)));
                if let Some(audio) = &audio {
                    if ui.button("Ouvrir l’audition avec le lecteur associé").clicked() {
                        self.reveal_desktop_path(PathBuf::from(&audio.storage_ref).as_path(), false);
                        self.voice_tts_audition_opened_request_id = Some(audition_id.clone());
                    }
                } else {
                    ui.colored_label(egui::Color32::YELLOW, "Le MP3 de cette audition n’est pas disponible dans les résultats Desktop.");
                }
                if self.voice_tts_audition_opened_request_id.as_deref() == Some(audition_id.as_str()) {
                    ui.small("Écoute l’extrait dans le lecteur audio, puis confirme seulement si la voix et la diction conviennent.");
                    if ui.button("J’ai écouté et je valide cette audition").clicked() {
                        self.voice_tts_approved_signature = signature.clone();
                        self.voice_tts_approved_audition_request_id = Some(audition_id.clone());
                        self.voice_tts_notice = Some("Audition validée. La narration complète sera autorisée seulement avec les mêmes voix et réglages.".to_owned());
                    }
                }
                if signature.is_some() && self.voice_tts_approved_signature == signature {
                    ui.colored_label(egui::Color32::LIGHT_GREEN, "Audition écoutée et validée pour cette voix et ces réglages.");
                }
            });
        }
        if let Some(result) = &self.voice_tts_result {
            let mut serialized = serde_json::to_string_pretty(result).unwrap_or_default();
            ui.group(|ui| {
                ui.label(egui::RichText::new("Dernière narration enregistrée").strong());
                ui.label(format!("{} · {} s · {} repères mot à mot", result.get("voiceLabel").and_then(Value::as_str).unwrap_or("Edge TTS"), result.get("durationSeconds").and_then(Value::as_f64).unwrap_or(0.0), result.pointer("/wordTimingAudit/cueCount").and_then(Value::as_u64).unwrap_or(0)));
                if ui.button("Copier le rapport JSON").clicked() { ui.ctx().copy_text(serialized.clone()); }
                egui::CollapsingHeader::new("Rapport complet").show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut serialized).interactive(false).code_editor().desired_rows(10).desired_width(f32::INFINITY));
                });
            });
        }
        if !self.voice_tts_artifacts.is_empty() {
            ui.heading("Résultats accessibles depuis Desktop");
            let current_request_id = self.voice_tts_result.as_ref().and_then(|result| result.get("requestId")).and_then(Value::as_str);
            let shown_artifacts: Vec<ArtifactRecord> = self.voice_tts_artifacts.iter().filter(|artifact| {
                artifact.metadata.get("requestId").and_then(Value::as_str).is_none_or(|id| current_request_id == Some(id))
            }).cloned().collect();
            for artifact in &shown_artifacts {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {} · {} octets", artifact.name, artifact.kind, artifact.metadata.get("sizeBytes").and_then(Value::as_u64).unwrap_or(0)));
                    if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                    if ui.small_button("Ouvrir avec l’application associée").clicked() { self.reveal_desktop_path(PathBuf::from(&artifact.storage_ref).as_path(), false); }
                });
            }
            let selected_audio = shown_artifacts.iter().find(|artifact| artifact.kind == "audio").cloned();
            let selected_subtitle = shown_artifacts.iter().find(|artifact| artifact.kind == "subtitle").cloned();
            let mut copy_audio = false;
            let mut copy_subtitle = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Enregistrer une copie sous");
                ui.add(egui::TextEdit::singleline(&mut self.voice_tts_export_path).desired_width(340.0).hint_text("C:\\...\\narration.mp3"));
                copy_audio = ui.add_enabled(selected_audio.is_some(), egui::Button::new("Copier le MP3")).clicked();
                copy_subtitle = ui.add_enabled(selected_subtitle.is_some(), egui::Button::new("Copier le SRT")).clicked();
            });
            if copy_audio { if let Some(artifact) = selected_audio { self.save_voice_tts_copy(&artifact); } }
            if copy_subtitle { if let Some(artifact) = selected_subtitle { self.save_voice_tts_copy(&artifact); } }
        }
    }

    fn ensure_comparison_loaded(&mut self) {
        if self.project_id.trim().is_empty() {
            self.comparison.error = Some("Sélectionne un projet natif pour préparer une comparaison.".to_owned());
            return;
        }
        if self.comparison.loaded_project_id == self.project_id { return; }
        if self.comparison.dirty && !self.comparison.loaded_project_id.is_empty() {
            self.comparison.error = Some(format!("La comparaison non enregistrée appartient à {}; enregistre-la ou recharge explicitement le projet actif.", self.comparison.loaded_project_id));
            return;
        }
        let project_id = self.project_id.clone();
        let loaded = Database::open().and_then(|database| {
            let (revision, content) = database.load_project_revision(&project_id)?;
            let artifacts = database.list_artifacts(&project_id)?;
            Ok((revision, content, artifacts))
        });
        match loaded {
            Ok((revision, content, artifacts)) => {
                let draft = match content.get("comparison").filter(|value| value.is_object()) {
                    Some(value) => match serde_json::from_value::<crate::comparison::Draft>(value.clone()) {
                        Ok(draft) => draft,
                        Err(error) => {
                            self.comparison.error = Some(format!("La fiche de comparaison existante est illisible et reste intacte : {error}"));
                            return;
                        }
                    },
                    _ => crate::comparison::Draft::default(),
                };
                self.comparison = crate::comparison::Workspace {
                    draft, loaded_project_id: project_id, loaded_revision: revision, dirty: false,
                    error: None, notice: Some(format!("Fiche chargée depuis la révision {revision}.")),
                    artifacts: artifacts.into_iter().filter(|artifact| artifact.tool_id == "comparison").collect(), preview: None,
                };
            }
            Err(error) => self.comparison.error = Some(error),
        }
    }

    fn start_comparison_probe(&mut self, target: ComparisonProbeTarget, path: String) {
        if self.comparison_probe_running.is_some() { return; }
        let path = path.trim().to_owned();
        if path.is_empty() {
            self.comparison.error = Some(format!("Sélectionne le fichier de {} avant de mesurer ses médias.", target.label()));
            return;
        }
        let project_id = self.comparison.loaded_project_id.clone();
        if project_id.is_empty() || project_id != self.project_id {
            self.comparison.error = Some("Charge le projet actif avant d’inspecter un média de comparaison.".to_owned());
            return;
        }
        let path_buf = PathBuf::from(&path);
        let started_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let (sender, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        self.comparison_probe_running = Some((project_id.clone(), target, path.clone(), path_buf.clone(), started_at_ms));
        self.comparison_probe_rx = Some(receiver);
        self.comparison_probe_cancel = Some(cancelled);
        self.comparison_probe_progress = Some((0, 0));
        self.comparison.notice = Some(format!("FFprobe mesure {}, puis calcule SHA-256 en arrière-plan…", target.label()));
        self.comparison.error = None;
        std::thread::spawn(move || {
            let progress_sender = sender.clone();
            let result = worker::inspect_media_file(&path_buf).and_then(|probe| {
                let compatible = match target {
                    ComparisonProbeTarget::SourceA | ComparisonProbeTarget::SourceB | ComparisonProbeTarget::Intro => probe.has_video,
                    ComparisonProbeTarget::Audio => probe.has_audio,
                };
                if !compatible {
                    return Err(format!("FFprobe n’a trouvé aucune piste {} dans {}.",
                        if matches!(target, ComparisonProbeTarget::Audio) { "audio" } else { "vidéo" }, path));
                }
                crate::comparison::sha256_file(&path_buf, &worker_cancelled, |read_bytes, total_bytes| {
                    let _ = progress_sender.send(ComparisonProbeMessage::Progress { read_bytes, total_bytes });
                }).map(|(sha256, size)| (probe, sha256, size))
            });
            let _ = sender.send(ComparisonProbeMessage::Finished((project_id, target, path, path_buf, started_at_ms, result)));
        });
    }

    fn record_comparison_probe(&mut self, project_id: &str, target: ComparisonProbeTarget, path: &str, started_at_ms: i64,
        result: &Result<(worker::MediaProbe, String, u64), String>) -> Result<(), String> {
        let completed_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or(started_at_ms);
        let error = result.as_ref().err().cloned();
        let outputs = match result {
            Ok((probe, sha256, file_size_bytes)) => json!({
                "probe": probe, "sha256": sha256, "fileSizeBytes": file_size_bytes
            }),
            Err(error) => json!({"ready":false,"error":error}),
        };
        let project = self.projects.iter().find(|project| project.project_id == project_id);
        let operation = OperationRecord {
            operation_id: format!("comparison-inspect-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.to_owned(), draft_id: project.and_then(|project| project.draft_id.clone()),
            tool_id: "comparison".to_owned(), status: if error.as_deref().is_some_and(|message| message.contains("annulé")) { "cancelled" }
                else if error.is_some() { "failed" } else { "completed" }.to_owned(),
            settings: json!({"action":"ffprobe-inspect","target":target.key()}),
            inputs: json!({"path":path}), outputs, error,
            created_at_ms: started_at_ms, started_at_ms: Some(started_at_ms), completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        Database::open()?.save_operation_record(&operation)?;
        self.refresh_operations();
        Ok(())
    }

    fn poll_comparison_probe(&mut self) {
        let Some(receiver) = self.comparison_probe_rx.take() else { return; };
        match receiver.try_recv() {
            Ok(ComparisonProbeMessage::Progress { read_bytes, total_bytes }) => {
                self.comparison_probe_progress = Some((read_bytes, total_bytes));
                self.comparison_probe_rx = Some(receiver);
            }
            Ok(ComparisonProbeMessage::Finished((project_id, target, original_path, path, started_at_ms, result))) => {
                self.comparison_probe_running = None;
                self.comparison_probe_cancel = None;
                self.comparison_probe_progress = None;
                let history_error = self.record_comparison_probe(&project_id, target, &original_path, started_at_ms, &result).err();
                if self.comparison.loaded_project_id != project_id || self.comparison.loaded_project_id != self.project_id {
                    self.comparison.error = Some(format!("Inspection terminée pour un ancien projet; ses résultats n’ont pas été appliqués.{}",
                        history_error.map(|error| format!(" L’enregistrement de l’opération a échoué : {error}")).unwrap_or_default()));
                    return;
                }
                let current_path = match target {
                    ComparisonProbeTarget::SourceA => self.comparison.draft.source_a.local_path.as_str(),
                    ComparisonProbeTarget::SourceB => self.comparison.draft.source_b.local_path.as_str(),
                    ComparisonProbeTarget::Audio => self.comparison.draft.audio.local_path.as_str(),
                    ComparisonProbeTarget::Intro => self.comparison.draft.intro_motion.local_path.as_str(),
                };
                if current_path != original_path || path.to_string_lossy() != original_path {
                    self.comparison.error = Some(format!("Le chemin du média a changé pendant l’inspection; les résultats périmés ont été ignorés.{}",
                        history_error.map(|error| format!(" L’enregistrement de l’opération a échoué : {error}")).unwrap_or_default()));
                    return;
                }
                match result {
                    Ok((probe, sha256, file_size_bytes)) => {
                        let details = serde_json::to_value(&probe).unwrap_or(Value::Null);
                        match target {
                            ComparisonProbeTarget::SourceA => apply_probe_to_source(&mut self.comparison.draft.source_a, &probe, details, &sha256, file_size_bytes),
                            ComparisonProbeTarget::SourceB => apply_probe_to_source(&mut self.comparison.draft.source_b, &probe, details, &sha256, file_size_bytes),
                            ComparisonProbeTarget::Audio => {
                                let audio = &mut self.comparison.draft.audio;
                                if let Some(duration) = probe.duration_seconds { audio.duration_seconds = Some(duration); }
                                audio.sha256 = sha256.clone(); audio.file_size_bytes = Some(file_size_bytes);
                                audio.container_format = probe.container.clone(); audio.audio_codecs = probe.audio_codecs.clone();
                                audio.extra.insert("desktopMediaProbe".to_owned(), details);
                            }
                            ComparisonProbeTarget::Intro => {
                                let intro = &mut self.comparison.draft.intro_motion;
                                if let Some(duration) = probe.duration_seconds { intro.duration_seconds = Some(duration); }
                                if let Some(width) = probe.width { intro.width = Some(width); }
                                if let Some(height) = probe.height { intro.height = Some(height); }
                                intro.frame_rate = probe.frame_rate; intro.sha256 = sha256.clone();
                                intro.file_size_bytes = Some(file_size_bytes); intro.container_format = probe.container.clone();
                                intro.video_codec = probe.video_codec.clone();
                                intro.extra.insert("desktopMediaProbe".to_owned(), details);
                            }
                        }
                        self.comparison.draft.updated_at = crate::media::now_iso8601();
                        self.comparison.draft.plan_status = "brouillon".to_owned();
                        self.comparison.dirty = true;
                        self.comparison.preview = None;
                        if matches!(target, ComparisonProbeTarget::SourceA | ComparisonProbeTarget::SourceB)
                            && self.comparison.draft.comparison_template_id.as_deref() != Some("custom")
                        { self.comparison.draft.regenerate_timeline(); }
                        self.comparison.error = None;
                        self.comparison.notice = Some(format!("{} inspecté : {}{}{}{} · SHA-256 {} · {:.2} Mio.", target.label(),
                            probe.duration_seconds.map(|value| format!("{value:.3} s")).unwrap_or_else(|| "durée inconnue".to_owned()),
                            probe.width.zip(probe.height).map(|(w, h)| format!(" · {w}×{h}")).unwrap_or_default(),
                            probe.frame_rate.map(|value| format!(" · {value:.3} i/s")).unwrap_or_default(),
                            probe.video_codec.as_deref().map(|codec| format!(" · {codec}")).unwrap_or_else(|| probe.audio_codecs.first().map(|codec| format!(" · {codec}")).unwrap_or_default()),
                            &sha256[..12], file_size_bytes as f64 / 1_048_576.0));
                        if let Some(error) = history_error { self.comparison.error = Some(format!("Métadonnées appliquées, mais l’opération n’a pas pu être inscrite dans l’historique : {error}")); }
                    }
                    Err(error) => self.comparison.error = Some(format!("Inspection de {} échouée : {error}{}", target.label(),
                        history_error.map(|history| format!(" · enregistrement de l’échec impossible : {history}")).unwrap_or_default())),
                }
            }
            Err(TryRecvError::Empty) => self.comparison_probe_rx = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.comparison_probe_running = None;
                self.comparison_probe_cancel = None;
                self.comparison_probe_progress = None;
                self.comparison.error = Some("FFprobe s’est arrêté avant de retourner les métadonnées du média.".to_owned());
            }
        }
    }

    fn save_comparison_draft(&mut self) {
        if self.comparison.loaded_project_id.is_empty() || self.comparison.loaded_revision < 1 {
            self.comparison.error = Some("Charge un projet actif avant d’enregistrer la comparaison.".to_owned());
            return;
        }
        if !self.comparison.dirty {
            self.comparison.notice = Some(format!("Aucune modification à enregistrer · révision {}.", self.comparison.loaded_revision));
            return;
        }
        let project_id = self.comparison.loaded_project_id.clone();
        let expected_revision = self.comparison.loaded_revision;
        let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("comparison-draft-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.clone(), draft_id: self.projects.iter().find(|project| project.project_id == project_id).and_then(|project| project.draft_id.clone()),
            tool_id: "comparison".to_owned(), status: "completed".to_owned(),
            settings: json!({"templateId":self.comparison.draft.comparison_template_id,"timelineMode":self.comparison.draft.timeline_mode}),
            inputs: json!({"expectedRevision":expected_revision,"segmentCount":self.comparison.draft.timeline.len()}),
            outputs: json!({"localRevision":expected_revision+1}), error: None,
            created_at_ms: timestamp, started_at_ms: Some(timestamp), completed_at_ms: Some(timestamp), duration_ms: Some(0),
        };
        let serialized = match serde_json::to_value(&self.comparison.draft) {
            Ok(value) => value,
            Err(error) => { self.comparison.error = Some(format!("Impossible de sérialiser la fiche comparaison : {error}")); return; }
        };
        let save_result = Database::open().and_then(|mut database| {
            let (revision, mut content) = database.load_project_revision(&project_id)?;
            if revision != expected_revision {
                return Err(format!("Le projet a changé : révision chargée {expected_revision}, révision active {revision}. Tes modifications restent en mémoire."));
            }
            let object = content.as_object_mut().ok_or_else(|| "Le contenu du projet n’est pas un objet JSON.".to_owned())?;
            object.insert("comparison".to_owned(), serialized);
            database.save_project_revision_and_operation(&project_id, revision, &content, &operation)
        });
        match save_result {
            Ok(revision) => {
                self.comparison.loaded_revision = revision;
                self.comparison.dirty = false;
                self.comparison.error = None;
                self.comparison.notice = Some(format!("Fiche comparaison sauvegardée dans la révision locale {revision}."));
                self.refresh_projects();
                self.refresh_operations();
            }
            Err(error) => {
                let mut failed = operation;
                failed.status = "failed".to_owned();
                failed.error = Some(error.clone());
                failed.completed_at_ms = Some(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or(timestamp));
                let journal_error = Database::open().and_then(|mut database| database.save_operation_record(&failed)).err();
                self.comparison.error = Some(if let Some(journal_error) = journal_error {
                    format!("{error} · l’échec du journal local est aussi visible : {journal_error}")
                } else { error });
                self.refresh_operations();
            }
        }
    }

    fn export_comparison_plan(&mut self) {
        if self.comparison.dirty {
            self.comparison.error = Some("Enregistre la fiche dans la révision du projet avant d’exporter son manifeste.".to_owned());
            return;
        }
        if self.comparison.loaded_project_id != self.project_id {
            self.comparison.error = Some("Le projet comparaison chargé ne correspond plus au projet actif.".to_owned());
            return;
        }
        let project_id = self.comparison.loaded_project_id.clone();
        match crate::comparison::save_outputs(&project_id, self.comparison.loaded_revision, &self.comparison.draft) {
            Ok(saved) => {
                self.comparison.artifacts = saved.artifacts;
                self.comparison.notice = Some(format!("Plan exporté : {} · {} segment(s).", saved.result_dir.display(), self.comparison.draft.timeline.len()));
                self.comparison.error = None;
                self.refresh_operations();
            }
            Err(error) => self.comparison.error = Some(error),
        }
    }

    fn comparison_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_comparison_loaded();
        ui.heading("Comparaison vidéo A + vidéo B");
        ui.label("Règle la fiche comparative et prépare une timeline CapCut. Les sources sont référencées par chemin local; cet écran ne crée ni ne modifie de brouillon CapCut.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte projet").strong());
            ui.label(format!("projectId : {} · révision comparaison : {}", if self.comparison.loaded_project_id.is_empty() { "aucun" } else { &self.comparison.loaded_project_id }, self.comparison.loaded_revision));
            let loaded = self.projects.iter().find(|project| project.project_id == self.comparison.loaded_project_id);
            if let Some(project) = loaded {
                ui.label(format!("{} · draftId CapCut lié : {}", project.title, project.draft_id.as_deref().unwrap_or("aucune liaison")));
            }
            if self.comparison.loaded_project_id != self.project_id && !self.comparison.loaded_project_id.is_empty() {
                ui.colored_label(egui::Color32::YELLOW, "Le projet actif a changé. Enregistre l’ancien brouillon ou recharge explicitement le projet actif.");
            }
            if ui.button("Changer de projet actif…").clicked() { self.screen = Screen::Projects; }
        });
        if self.comparison.loaded_project_id.is_empty() { return; }

        let project_title = self.projects.iter().find(|project| project.project_id == self.comparison.loaded_project_id)
            .map(|project| project.title.clone()).unwrap_or_default();
        let active_matches = self.comparison.loaded_project_id == self.project_id;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.comparison.dirty, egui::Button::new("Enregistrer le brouillon dans le projet")).clicked() { self.save_comparison_draft(); }
            if ui.add_enabled(!self.comparison.dirty && active_matches, egui::Button::new("Exporter manifeste et plan")).clicked() { self.export_comparison_plan(); }
            if ui.add_enabled(!self.comparison.dirty, egui::Button::new("Recharger explicitement le projet actif")).clicked() {
                self.comparison = crate::comparison::Workspace::default();
                self.ensure_comparison_loaded();
            }
            ui.label(format!("{}{}", if self.comparison.dirty { "Modifications non enregistrées" } else { "Fiche enregistrée" },
                if self.comparison.loaded_revision > 0 { format!(" · révision {}", self.comparison.loaded_revision) } else { String::new() }));
        });
        if let Some(error) = &self.comparison.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.comparison.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }

        ui.add_space(8.0);
        ui.heading("Modèle et format");
        let mut template_id = self.comparison.draft.comparison_template_id.clone().unwrap_or_else(|| crate::comparison::DEFAULT_TEMPLATE_ID.to_owned());
        let mut template_changed = false;
        egui::ComboBox::from_id_salt("comparison-template-selector")
            .selected_text(self.comparison.draft.selected_template().map(|template| template.label).unwrap_or("Plan manuel personnalisé"))
            .show_ui(ui, |ui| {
                for template in crate::comparison::TEMPLATES {
                    template_changed |= ui.selectable_value(&mut template_id, template.id.to_owned(), template.label).changed();
                }
                template_changed |= ui.selectable_value(&mut template_id, "custom".to_owned(), "Plan manuel personnalisé").changed();
            });
        if template_changed {
            self.comparison.draft.comparison_template_id = Some(template_id);
            if self.comparison.draft.comparison_template_id.as_deref() != Some("custom") {
                self.comparison.draft.regenerate_timeline();
            } else {
                self.comparison.draft.timeline_mode = None;
            }
            self.comparison.draft.plan_status = "brouillon".to_owned();
            self.comparison.dirty = true;
        }
        if let Some(template) = self.comparison.draft.selected_template() {
            ui.label(template.description);
            ui.small(format!("Séquence : {} · profil CapCut historique : {}", template.sequence_label,
                self.comparison.draft.capcut_timeline_profile.as_deref().unwrap_or("non défini")));
        }
        let mut changed = false;
        changed |= ui.checkbox(&mut self.comparison.draft.enabled, "Comparateur actif dans la fiche").changed();
        ui.horizontal_wrapped(|ui| {
            ui.label("Format du projet");
            changed |= ui.add(egui::DragValue::new(&mut self.comparison.draft.width).prefix("L ").range(1..=3840)).changed();
            changed |= ui.add(egui::DragValue::new(&mut self.comparison.draft.height).prefix("H ").range(1..=3840)).changed();
            changed |= ui.add(egui::DragValue::new(&mut self.comparison.draft.frame_rate).prefix("i/s ").range(1..=120)).changed();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Réglages copie CapCut");
            changed |= ui.add(egui::DragValue::new(&mut self.comparison.draft.capcut_settings.width).prefix("L ").range(1..=3840)).changed();
            changed |= ui.add(egui::DragValue::new(&mut self.comparison.draft.capcut_settings.height).prefix("H ").range(1..=3840)).changed();
            changed |= ui.add(egui::DragValue::new(&mut self.comparison.draft.capcut_settings.frame_rate).prefix("i/s ").range(1..=120)).changed();
            changed |= ui.checkbox(&mut self.comparison.draft.capcut_settings.source_audio_muted, "Couper l’audio des sources").changed();
            changed |= ui.checkbox(&mut self.comparison.draft.capcut_settings.add_text_overlays, "Ajouter les textes").changed();
            changed |= ui.checkbox(&mut self.comparison.draft.capcut_settings.open_after_create, "Ouvrir après création").changed();
        });

        ui.add_space(8.0);
        ui.heading("Sources");
        ui.small("Choisis une vidéo depuis Windows ou colle un chemin local. Les médias restent à leur emplacement source.");
        let source_a_path_before = self.comparison.draft.source_a.local_path.clone();
        let (source_a_changed, duration_a_changed) = comparison_source_editor(ui, "A", &mut self.comparison.draft.source_a);
        if source_a_path_before != self.comparison.draft.source_a.local_path {
            self.comparison.draft.source_a.file_name = std::path::Path::new(&self.comparison.draft.source_a.local_path)
                .file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
            self.comparison.draft.source_a.sha256.clear();
            self.comparison.draft.source_a.duration_seconds = None;
            self.comparison.draft.source_a.width = None;
            self.comparison.draft.source_a.height = None;
            self.comparison.draft.source_a.frame_rate = None;
            self.comparison.draft.source_a.file_size_bytes = None;
            self.comparison.draft.source_a.container_format = None;
            self.comparison.draft.source_a.video_codec = None;
            self.comparison.draft.source_a.extra.remove("desktopMediaProbe");
        }
        let source_b_path_before = self.comparison.draft.source_b.local_path.clone();
        let (source_b_changed, duration_b_changed) = comparison_source_editor(ui, "B", &mut self.comparison.draft.source_b);
        if source_b_path_before != self.comparison.draft.source_b.local_path {
            self.comparison.draft.source_b.file_name = std::path::Path::new(&self.comparison.draft.source_b.local_path)
                .file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
            self.comparison.draft.source_b.sha256.clear();
            self.comparison.draft.source_b.duration_seconds = None;
            self.comparison.draft.source_b.width = None;
            self.comparison.draft.source_b.height = None;
            self.comparison.draft.source_b.frame_rate = None;
            self.comparison.draft.source_b.file_size_bytes = None;
            self.comparison.draft.source_b.container_format = None;
            self.comparison.draft.source_b.video_codec = None;
            self.comparison.draft.source_b.extra.remove("desktopMediaProbe");
        }
        changed |= source_a_changed || source_b_changed;
        let mut selected_source_a = None;
        let mut selected_source_b = None;
        let mut inspect_source_a = false;
        let mut inspect_source_b = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Choisir la vidéo A…").clicked() {
                selected_source_a = comparison_pick_file("Sélectionner la vidéo A", "Vidéos", &["mp4", "mov", "m4v", "mkv", "webm", "avi"]);
            }
            if ui.button("Choisir la vidéo B…").clicked() {
                selected_source_b = comparison_pick_file("Sélectionner la vidéo B", "Vidéos", &["mp4", "mov", "m4v", "mkv", "webm", "avi"]);
            }
            let can_probe = self.comparison_probe_running.is_none();
            inspect_source_a = ui.add_enabled(can_probe, egui::Button::new("Mesurer A avec FFprobe")).clicked();
            inspect_source_b = ui.add_enabled(can_probe, egui::Button::new("Mesurer B avec FFprobe")).clicked();
        });
        for (role, selected) in [('A', selected_source_a), ('B', selected_source_b)] {
            if let Some(path) = selected {
                match std::fs::metadata(&path) {
                    Ok(metadata) if metadata.is_file() => {
                        let source = if role == 'A' { &mut self.comparison.draft.source_a } else { &mut self.comparison.draft.source_b };
                        source.local_path = path.display().to_string();
                        source.file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
                        source.sha256.clear();
                        source.duration_seconds = None;
                        source.width = None;
                        source.height = None;
                        source.frame_rate = None;
                        source.file_size_bytes = None;
                        source.container_format = None;
                        source.video_codec = None;
                        source.extra.remove("desktopMediaProbe");
                        changed = true;
                    }
                    Ok(_) => self.comparison.error = Some(format!("Le chemin choisi pour la source {role} n’est pas un fichier.")),
                    Err(error) => self.comparison.error = Some(format!("Impossible de lire la source {role} choisie : {error}")),
                }
            }
        }
        if inspect_source_a { self.start_comparison_probe(ComparisonProbeTarget::SourceA, self.comparison.draft.source_a.local_path.clone()); }
        else if inspect_source_b { self.start_comparison_probe(ComparisonProbeTarget::SourceB, self.comparison.draft.source_b.local_path.clone()); }
        if (duration_a_changed || duration_b_changed) && self.comparison.draft.comparison_template_id.as_deref() != Some("custom") {
            self.comparison.draft.regenerate_timeline();
        }
        for (label, path) in [
            ("Ouvrir la source A", self.comparison.draft.source_a.local_path.clone()),
            ("Ouvrir la source B", self.comparison.draft.source_b.local_path.clone()),
        ] {
            if !path.trim().is_empty() && ui.small_button(label).clicked() {
                self.reveal_desktop_path(std::path::Path::new(&path), false);
            }
        }

        ui.add_space(8.0);
        ui.heading("Données comparatives");
        changed |= comparison_price_editor(ui, "A", &mut self.comparison.draft.price_a);
        changed |= comparison_price_editor(ui, "B", &mut self.comparison.draft.price_b);

        ui.add_space(8.0);
        ui.heading("Textes et son");
        changed |= comparison_text_area(ui, "Accroche", &mut self.comparison.draft.hook, 65.0);
        changed |= comparison_text_area(ui, "Révélation", &mut self.comparison.draft.reveal, 65.0);
        changed |= comparison_text_area(ui, "Appel à l’action", &mut self.comparison.draft.cta, 65.0);
        changed |= comparison_text_area(ui, "Note de voix off", &mut self.comparison.draft.voice_over_note, 55.0);
        changed |= comparison_text_area(ui, "Note musique", &mut self.comparison.draft.music_note, 55.0);
        let audio_path_before = self.comparison.draft.audio.local_path.clone();
        let intro_path_before = self.comparison.draft.intro_motion.local_path.clone();
        let audio_changed = {
            let audio = &mut self.comparison.draft.audio;
            comparison_audio_editor(ui, "Audio optionnel", &mut audio.enabled, &mut audio.local_path, &mut audio.file_name,
                &mut audio.duration_seconds, Some(&mut audio.start_seconds), Some(&mut audio.volume), Some(&mut audio.fade_in_seconds), Some(&mut audio.fade_out_seconds), &mut audio.notes)
        };
        let intro_changed = {
            let intro = &mut self.comparison.draft.intro_motion;
            comparison_audio_editor(ui, "Intro motion optionnelle", &mut intro.enabled, &mut intro.local_path, &mut intro.file_name,
                &mut intro.duration_seconds, None, None, None, None, &mut intro.notes)
        };
        if audio_path_before != self.comparison.draft.audio.local_path {
            self.comparison.draft.audio.duration_seconds = None;
            self.comparison.draft.audio.sha256.clear();
            self.comparison.draft.audio.file_size_bytes = None;
            self.comparison.draft.audio.container_format = None;
            self.comparison.draft.audio.audio_codecs.clear();
            self.comparison.draft.audio.extra.remove("desktopMediaProbe");
        }
        if intro_path_before != self.comparison.draft.intro_motion.local_path {
            self.comparison.draft.intro_motion.duration_seconds = None;
            self.comparison.draft.intro_motion.width = None;
            self.comparison.draft.intro_motion.height = None;
            self.comparison.draft.intro_motion.frame_rate = None;
            self.comparison.draft.intro_motion.sha256.clear();
            self.comparison.draft.intro_motion.file_size_bytes = None;
            self.comparison.draft.intro_motion.container_format = None;
            self.comparison.draft.intro_motion.video_codec = None;
            self.comparison.draft.intro_motion.extra.remove("desktopMediaProbe");
        }
        changed |= audio_changed || intro_changed;
        if let Some(details) = self.comparison.draft.audio.extra.get("desktopMediaProbe") { ui.small(format!("Mesure FFprobe audio : {}", comparison_probe_summary(details))); }
        if let Some(bytes) = self.comparison.draft.audio.file_size_bytes { ui.small(format!("SHA-256 audio {} · {:.2} Mio", &self.comparison.draft.audio.sha256[..self.comparison.draft.audio.sha256.len().min(12)], bytes as f64 / 1_048_576.0)); }
        if let Some(details) = self.comparison.draft.intro_motion.extra.get("desktopMediaProbe") { ui.small(format!("Mesure FFprobe intro : {}", comparison_probe_summary(details))); }
        if let Some(bytes) = self.comparison.draft.intro_motion.file_size_bytes { ui.small(format!("SHA-256 intro {} · {:.2} Mio", &self.comparison.draft.intro_motion.sha256[..self.comparison.draft.intro_motion.sha256.len().min(12)], bytes as f64 / 1_048_576.0)); }
        let mut selected_audio = None;
        let mut selected_intro = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Choisir un fichier audio…").clicked() {
                selected_audio = comparison_pick_file("Sélectionner la piste audio", "Audio", &["wav", "mp3", "m4a", "flac", "ogg", "opus", "aac", "webm"]);
            }
            if ui.button("Choisir une intro motion…").clicked() {
                selected_intro = comparison_pick_file("Sélectionner l’intro motion", "Vidéos", &["mp4", "mov", "m4v", "mkv", "webm", "avi"]);
            }
        });
        if let Some(path) = selected_audio {
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() => {
                    self.comparison.draft.audio.local_path = path.display().to_string();
                    self.comparison.draft.audio.file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
                    self.comparison.draft.audio.duration_seconds = None;
                    self.comparison.draft.audio.sha256.clear();
                    self.comparison.draft.audio.file_size_bytes = None;
                    self.comparison.draft.audio.container_format = None;
                    self.comparison.draft.audio.audio_codecs.clear();
                    self.comparison.draft.audio.extra.remove("desktopMediaProbe");
                    self.comparison.draft.audio.enabled = true;
                    changed = true;
                }
                Ok(_) => self.comparison.error = Some("Le chemin audio choisi n’est pas un fichier.".to_owned()),
                Err(error) => self.comparison.error = Some(format!("Impossible de lire le fichier audio choisi : {error}")),
            }
        }
        if let Some(path) = selected_intro {
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() => {
                    self.comparison.draft.intro_motion.local_path = path.display().to_string();
                    self.comparison.draft.intro_motion.file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
                    self.comparison.draft.intro_motion.duration_seconds = None;
                    self.comparison.draft.intro_motion.width = None;
                    self.comparison.draft.intro_motion.height = None;
                    self.comparison.draft.intro_motion.frame_rate = None;
                    self.comparison.draft.intro_motion.sha256.clear();
                    self.comparison.draft.intro_motion.file_size_bytes = None;
                    self.comparison.draft.intro_motion.container_format = None;
                    self.comparison.draft.intro_motion.video_codec = None;
                    self.comparison.draft.intro_motion.extra.remove("desktopMediaProbe");
                    self.comparison.draft.intro_motion.enabled = true;
                    changed = true;
                }
                Ok(_) => self.comparison.error = Some("Le chemin d’intro motion choisi n’est pas un fichier.".to_owned()),
                Err(error) => self.comparison.error = Some(format!("Impossible de lire l’intro motion choisie : {error}")),
            }
        }
        let mut inspect_audio = false;
        let mut inspect_intro = false;
        ui.horizontal_wrapped(|ui| {
            let can_probe = self.comparison_probe_running.is_none();
            inspect_audio = ui.add_enabled(can_probe, egui::Button::new("Mesurer l’audio avec FFprobe")).clicked();
            inspect_intro = ui.add_enabled(can_probe, egui::Button::new("Mesurer l’intro avec FFprobe")).clicked();
        });
        if inspect_audio { self.start_comparison_probe(ComparisonProbeTarget::Audio, self.comparison.draft.audio.local_path.clone()); }
        else if inspect_intro { self.start_comparison_probe(ComparisonProbeTarget::Intro, self.comparison.draft.intro_motion.local_path.clone()); }
        for (label, path) in [
            ("Ouvrir l’audio", self.comparison.draft.audio.local_path.clone()),
            ("Ouvrir l’intro motion", self.comparison.draft.intro_motion.local_path.clone()),
        ] {
            if !path.trim().is_empty() && ui.small_button(label).clicked() {
                self.reveal_desktop_path(std::path::Path::new(&path), false);
            }
        }
        if changed {
            self.comparison.draft.updated_at = crate::media::now_iso8601();
            self.comparison.draft.plan_status = "brouillon".to_owned();
            self.comparison.dirty = true;
            self.comparison.preview = None;
        }
        if let Some((_, target, _, path, _)) = &self.comparison_probe_running {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Inspection de {} : FFprobe, puis empreinte complète SHA-256", target.label()));
                    if ui.button("Annuler le calcul d’empreinte").clicked() {
                        if let Some(cancelled) = &self.comparison_probe_cancel { cancelled.store(true, Ordering::Relaxed); }
                    }
                });
                if let Some((read, total)) = self.comparison_probe_progress {
                    if total > 0 {
                        let fraction = (read as f32 / total as f32).clamp(0.0, 1.0);
                        ui.add(egui::ProgressBar::new(fraction).show_percentage().text(format!("{} · {:.2}/{:.2} Mio",
                            path.file_name().and_then(|name| name.to_str()).unwrap_or("média"), read as f64 / 1_048_576.0, total as f64 / 1_048_576.0)));
                    } else { ui.small("Lecture du fichier en cours…"); }
                }
                if self.comparison_probe_cancel.as_ref().is_some_and(|cancelled| cancelled.load(Ordering::Relaxed)) {
                    ui.small("Annulation demandée; FFprobe termine son contrôle borné avant l’arrêt du calcul SHA-256.");
                }
            });
        }

        ui.add_space(10.0);
        ui.heading("Précontrôle et plan de timeline");
        let preflight = self.comparison.draft.preflight();
        if preflight.ready { ui.colored_label(egui::Color32::LIGHT_GREEN, "Sources présentes et plan cohérent."); }
        else {
            for blocker in &preflight.blockers { ui.colored_label(egui::Color32::LIGHT_RED, format!("Bloqué : {blocker}")); }
        }
        for warning in &preflight.warnings { ui.colored_label(egui::Color32::YELLOW, format!("À vérifier : {warning}")); }
        ui.label(format!("{} segment(s) · {:.3} secondes · mode {}", self.comparison.draft.timeline.len(), self.comparison.draft.target_duration_seconds,
            self.comparison.draft.timeline_mode.as_deref().unwrap_or("manuel")));
        let mut timeline_changed = false;
        let mut remove_segment = None;
        let mut add_segment = false;
        let mut cursor_a = 0.0;
        let mut cursor_b = 0.0;
        let before_outro = self.comparison.draft.timeline.last().is_some_and(|segment| segment.layout == crate::comparison::Layout::TextOnly)
            && self.comparison.draft.timeline.len() > 1;
        let insert_at = if before_outro { self.comparison.draft.timeline.len() - 1 } else { self.comparison.draft.timeline.len() };
        for segment in self.comparison.draft.timeline.iter().take(insert_at) {
            if segment.layout == crate::comparison::Layout::TextOnly { continue; }
            let duration = segment.end_seconds - segment.start_seconds;
            cursor_a = if crate::comparison::layout_shows_source(segment.layout, true) { segment.source_a_start_seconds + duration } else { segment.source_a_start_seconds };
            cursor_b = if crate::comparison::layout_shows_source(segment.layout, false) { segment.source_b_start_seconds + duration } else { segment.source_b_start_seconds };
        }
        let remaining_a = self.comparison.draft.source_a.duration_seconds.map(|duration| (duration - cursor_a).max(0.0)).unwrap_or(0.0);
        let remaining_b = self.comparison.draft.source_b.duration_seconds.map(|duration| (duration - cursor_b).max(0.0)).unwrap_or(0.0);
        let (add_layout, add_duration) = if remaining_a > 0.000001 && remaining_b > 0.000001 {
            (crate::comparison::Layout::Split, 3.0f64.min(remaining_a).min(remaining_b))
        } else if remaining_a > 0.000001 {
            (crate::comparison::Layout::SourceAFull, 3.0f64.min(remaining_a))
        } else if remaining_b > 0.000001 {
            (crate::comparison::Layout::SourceBFull, 3.0f64.min(remaining_b))
        } else { (crate::comparison::Layout::TextOnly, 0.0) };
        ui.horizontal_wrapped(|ui| {
            ui.label("Disposition A/B : curseurs indépendants, segments contigus, sources couvertes sans saut.");
            add_segment = ui.add_enabled(add_duration > 0.000001, egui::Button::new("+ Ajouter le prochain plan source")).clicked();
            if add_duration <= 0.000001 { ui.small("Les deux sources sont déjà entièrement couvertes."); }
        });
        let timeline_count = self.comparison.draft.timeline.len();
        egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
            for (index, segment) in self.comparison.draft.timeline.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&segment.id);
                        ui.label("Sortie (s)");
                        timeline_changed |= ui.add(egui::DragValue::new(&mut segment.start_seconds).speed(0.1).range(0.0..=86400.0)).changed();
                        ui.label("→");
                        timeline_changed |= ui.add(egui::DragValue::new(&mut segment.end_seconds).speed(0.1).range(0.0..=86400.0)).changed();
                        egui::ComboBox::from_id_salt(format!("comparison-layout-{}", segment.id))
                            .selected_text(crate::comparison::layout_label(segment.layout)).show_ui(ui, |ui| {
                                for layout in crate::comparison::LAYOUTS {
                                    timeline_changed |= ui.selectable_value(&mut segment.layout, *layout, crate::comparison::layout_label(*layout)).changed();
                                }
                            });
                        if index > 0 && index + 1 < timeline_count && ui.small_button("Supprimer").clicked() { remove_segment = Some(segment.id.clone()); }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Départ A / B (s)");
                        timeline_changed |= ui.add(egui::DragValue::new(&mut segment.source_a_start_seconds).speed(0.1).range(0.0..=86400.0)).changed();
                        timeline_changed |= ui.add(egui::DragValue::new(&mut segment.source_b_start_seconds).speed(0.1).range(0.0..=86400.0)).changed();
                        timeline_changed |= ui.add(egui::TextEdit::singleline(&mut segment.caption).desired_width(280.0).hint_text("Texte / intention du plan")).changed();
                    });
                    timeline_changed |= comparison_text_area(ui, "Note CapCut", &mut segment.note, 48.0);
                });
            }
        });
        if let Some(segment_id) = remove_segment {
            if let Some(index) = self.comparison.draft.timeline.iter().position(|segment| segment.id == segment_id) {
                if index > 0 && index + 1 < self.comparison.draft.timeline.len() {
                    let removed = self.comparison.draft.timeline[index].clone();
                    let duration = removed.end_seconds - removed.start_seconds;
                    self.comparison.draft.timeline.remove(index);
                    for segment in self.comparison.draft.timeline.iter_mut().skip(index) {
                        segment.start_seconds -= duration;
                        segment.end_seconds -= duration;
                        if segment.layout != crate::comparison::Layout::TextOnly {
                            if crate::comparison::layout_shows_source(removed.layout, true) { segment.source_a_start_seconds -= duration; }
                            if crate::comparison::layout_shows_source(removed.layout, false) { segment.source_b_start_seconds -= duration; }
                        }
                    }
                    timeline_changed = true;
                }
            }
        }
        if add_segment {
            let timeline = &mut self.comparison.draft.timeline;
            let before_outro = timeline.last().is_some_and(|segment| segment.layout == crate::comparison::Layout::TextOnly);
            let insert_at = if before_outro && timeline.len() > 1 { timeline.len() - 1 } else { timeline.len() };
            let start = insert_at.checked_sub(1).and_then(|index| timeline.get(index)).map(|segment| segment.end_seconds).unwrap_or(0.0);
            if before_outro {
                for segment in timeline.iter_mut().skip(insert_at) {
                    segment.start_seconds += add_duration;
                    segment.end_seconds += add_duration;
                }
            }
            if add_duration > 0.000001 { timeline.insert(insert_at, crate::comparison::Segment {
                id: format!("comparison-segment-{}", uuid::Uuid::new_v4().simple()),
                start_seconds: start, end_seconds: start + add_duration, layout: add_layout,
                caption: "Nouveau plan".to_owned(), source_a_start_seconds: 0.0, source_b_start_seconds: 0.0,
                note: String::new(), extra: Default::default(),
            });
                if let Some(inserted) = timeline.get_mut(insert_at) {
                    inserted.source_a_start_seconds = cursor_a;
                    inserted.source_b_start_seconds = cursor_b;
                }
                timeline_changed = true;
            }
        }
        if timeline_changed {
            self.comparison.draft.comparison_template_id = Some("custom".to_owned());
            self.comparison.draft.timeline_mode = None;
            self.comparison.draft.target_duration_seconds = self.comparison.draft.timeline.last().map(|segment| segment.end_seconds).unwrap_or(0.0);
            self.comparison.draft.updated_at = crate::media::now_iso8601();
            self.comparison.draft.plan_status = "brouillon".to_owned();
            self.comparison.dirty = true;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le manifeste JSON").clicked() {
                let manifest = self.comparison.draft.manifest(&self.comparison.loaded_project_id, &project_title);
                ui.ctx().copy_text(serde_json::to_string_pretty(&manifest).unwrap_or_default());
            }
            if ui.button("Copier le plan Markdown").clicked() { ui.ctx().copy_text(self.comparison.draft.markdown(&project_title)); }
        });

        ui.add_space(10.0);
        ui.heading("Résultats récupérables");
        if self.comparison.artifacts.is_empty() { ui.label("Aucun manifeste ou plan exporté pour ce projet."); }
        else {
            for artifact in self.comparison.artifacts.clone() {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&artifact.name); ui.small(format!("{} · {}", artifact.kind, artifact.mime_type));
                        if ui.button("Ouvrir le fichier").clicked() { self.reveal_desktop_path(std::path::Path::new(&artifact.storage_ref), false); }
                        if ui.button("Afficher le dossier").clicked() { self.reveal_desktop_path(std::path::Path::new(&artifact.storage_ref), true); }
                        if ui.button("Copier le chemin").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                    });
                    ui.small(format!("SHA-256 {}", artifact.sha256));
                    if artifact.mime_type == "text/markdown" || artifact.mime_type == "application/json" {
                        if let Ok(text) = std::fs::read_to_string(&artifact.storage_ref) {
                            if ui.button(format!("Copier le contenu · {} caractères", text.chars().count())).clicked() { ui.ctx().copy_text(text); }
                        }
                    }
                });
            }
        }
        let operations: Vec<_> = self.operations.iter().filter(|operation| operation.project_id == self.comparison.loaded_project_id && operation.tool_id == "comparison").take(8).cloned().collect();
        if !operations.is_empty() {
            ui.add_space(8.0); ui.heading("Historique du projet");
            for operation in operations {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {}", operation.status, operation.operation_id));
                    if let Some(error) = operation.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                });
            }
        }
    }

    fn media_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_media_catalog_loaded();
        let active_title = self.projects.iter().find(|project| project.project_id == self.project_id)
            .map(|project| project.title.clone()).unwrap_or_default();
        self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
        self.script_inputs.insert("draftId".to_owned(), self.draft_id.clone());
        self.script_inputs.insert("projectTitle".to_owned(), active_title);
        ui.heading("Classification des médias");
        ui.label("Classe l’origine de chaque média et ordonne les traitements. Le résumé et les étapes de workflow sont calculés depuis les fiches individuelles.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Projet actif").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { self.project_id.as_str() }));
            let active = self.projects.iter().find(|project| project.project_id == self.project_id);
            if let Some(project) = active {
                ui.label(format!("{} · révision active {} · draftId {}", project.title, project.current_revision,
                    project.draft_id.as_deref().unwrap_or("aucune liaison")));
            }
            if ui.button("Changer de projet actif…").clicked() { self.screen = Screen::Projects; }
        });
        if self.project_id.is_empty() {
            ui.colored_label(egui::Color32::YELLOW, "Ce module exige un projet natif actif.");
            return;
        }

        let summary = crate::media::summarize(&self.media_records);
        let (stages, voice) = crate::media::workflow_requirements(&self.media_records);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Classification calculée du projet").strong());
            ui.label(format!("{} · {} média(s) · {} classé(s) · {} à classer · {} original(aux) · {} réutilisé(s) · {} hybride(s)",
                crate::media::origin_label(&summary.classification), summary.media_count, summary.classified_count,
                summary.unclassified_count, summary.original_count, summary.reused_count, summary.hybrid_count));
            ui.label("Étapes nécessaires selon les traitements :");
            if stages.is_empty() { ui.label("Aucune étape déterminée par le catalogue courant."); }
            else { ui.label(stages.join(" · ")); }
            ui.small(match voice { "required" => "Voix requise pour ce projet.", "optional" => "Voix optionnelle selon les traitements.", _ => "Voix non nécessaire." });
        });

        ui.horizontal_wrapped(|ui| {
            if ui.button("Enregistrer la révision locale").clicked() { self.save_media_catalog(); }
            if ui.add_enabled(!self.media_dirty, egui::Button::new("Recharger la révision")).clicked() {
                self.media_loaded_project_id.clear();
                self.media_error = None;
                self.ensure_media_catalog_loaded();
            }
            let has_capcut_report = self.visual_variation_report.as_ref().is_some_and(|report| {
                !self.draft_id.is_empty() && report.get("draftId").and_then(Value::as_str) == Some(self.draft_id.as_str())
            });
            if ui.add_enabled(has_capcut_report, egui::Button::new("Importer l’inventaire CapCut inspecté")).clicked() { self.import_capcut_media_report(); }
            let snapshot = serde_json::to_string_pretty(&self.media_records).unwrap_or_default();
            if ui.button("Copier le catalogue JSON").clicked() { ui.ctx().copy_text(snapshot); }
            ui.label(format!("Révision chargée {}{}", self.media_loaded_revision, if self.media_dirty { " · modifications non enregistrées" } else { "" }));
        });
        ui.small("L’inspection CapCut ci-dessous est en lecture seule; ajoute ensuite explicitement son inventaire au catalogue.");

        if let Some(error) = &self.media_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.media_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }

        ui.heading("Filtres du catalogue");
        ui.horizontal_wrapped(|ui| {
            media_filter_combo(ui, "Origine", &mut self.media_origin_filter, &[
                ("all", "Toutes"), ("unclassified", "À classer"), ("original", "Original"), ("reused", "Réutilisé"), ("hybrid", "Hybride"),
            ]);
            media_filter_combo(ui, "Classement", &mut self.media_classification_filter, &[
                ("all", "Tous"), ("classified", "Classés"), ("unclassified", "À classer"),
            ]);
            media_filter_combo(ui, "Détail", &mut self.media_detail_filter, &[
                ("all", "Tous"), ("brut", "Brut"), ("reposte", "Reposté"), ("compilation", "Compilation"),
                ("spiral-hypnose", "Spiral / hypnose"), ("histoire", "Histoire"), ("trouvee-ailleurs", "Trouvée ailleurs"), ("creee-par-toi", "Créée par toi"),
            ]);
            media_filter_combo(ui, "Surface", &mut self.media_surface_filter, &[
                ("all", "Toutes"), ("asset", "Assets"), ("workflow", "Workflow"), ("tool", "Outils"), ("capcut", "CapCut"),
            ]);
            let mut treatment_options = vec![("all", "Tous")];
            treatment_options.extend(crate::media::TREATMENTS.iter().map(|item| (*item, crate::media::treatment_label(item))));
            media_filter_combo(ui, "Traitement", &mut self.media_treatment_filter, &treatment_options);
        });

        let all_records = self.media_records.clone();
        let mut next_records = Vec::with_capacity(all_records.len() + 4);
        let mut derived_records = Vec::new();
        let mut changed = false;
        let mut empty_filter = true;
        egui::ScrollArea::vertical().max_height(580.0).show(ui, |ui| {
            for mut record in all_records {
                let origin = crate::media::origin_summary(&record);
                if self.media_origin_filter != "all" && origin != self.media_origin_filter { next_records.push(record); continue; }
                if self.media_classification_filter != "all" && record.classification != self.media_classification_filter { next_records.push(record); continue; }
                if self.media_detail_filter != "all" && !record.segments.iter().any(|segment| segment.detail == self.media_detail_filter) { next_records.push(record); continue; }
                if self.media_surface_filter != "all" && record.surface != self.media_surface_filter { next_records.push(record); continue; }
                if self.media_treatment_filter != "all" && !record.treatments.iter().any(|step| step.treatment == self.media_treatment_filter) { next_records.push(record); continue; }
                empty_filter = false;
                let before = record.clone();
                egui::CollapsingHeader::new(format!("{} · {} · {} traitement(s) · {} segment(s)", record.label,
                    crate::media::origin_label(origin), record.treatments.len(), record.segments.len()))
                    .id_salt(record.media_id.clone()).show(ui, |ui| {
                        ui.small(format!("{} · {} · source {}", record.surface, record.kind, record.source_ref));
                        if let Some(lineage) = &record.lineage {
                            ui.small(format!("Dérivé de {} · {}", lineage.parent_media_id, crate::media::treatment_label(&lineage.treatment)));
                        }
                        ui.separator();
                        ui.label("Segments d’origine");
                        if record.segments.is_empty() { ui.small("Aucun segment : média à classer."); }
                        let segments = record.segments.clone();
                        for segment in segments {
                            ui.horizontal(|ui| {
                                ui.label(format!("{} · {}", if segment.kind == "source-ia" { "IA" } else { "Existant" }, media_detail_label(&segment.detail)));
                                if ui.small_button("Retirer").clicked() {
                                    record.segments.retain(|item| item.id != segment.id);
                                    record.classification = if record.segments.is_empty() { "unclassified" } else { "classified" }.to_owned();
                                    record.updated_at = crate::media::now_iso8601();
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for detail in ["brut", "reposte", "compilation", "spiral-hypnose", "histoire"] {
                                if ui.small_button(format!("+ {}", media_detail_label(detail))).clicked() {
                                    let _ = crate::media::add_origin_segment(&mut record, "source-existante", detail, &crate::media::now_iso8601());
                                }
                            }
                            for detail in ["trouvee-ailleurs", "creee-par-toi"] {
                                if ui.small_button(format!("+ IA {}", media_detail_label(detail))).clicked() {
                                    let _ = crate::media::add_origin_segment(&mut record, "source-ia", detail, &crate::media::now_iso8601());
                                }
                            }
                        });
                        ui.separator();
                        ui.label("Pipeline de traitements ordonné");
                        let steps = record.treatments.clone();
                        if steps.is_empty() { ui.small("Aucun traitement déclaré."); }
                        for (index, step) in steps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}. {}", index + 1, crate::media::treatment_label(&step.treatment)));
                                if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() { record.treatments.swap(index, index - 1); record.updated_at = crate::media::now_iso8601(); }
                                if ui.add_enabled(index + 1 < steps.len(), egui::Button::new("↓")).clicked() { record.treatments.swap(index, index + 1); record.updated_at = crate::media::now_iso8601(); }
                                if ui.small_button("Retirer").clicked() {
                                    record.treatments.retain(|item| item.id != step.id);
                                    record.updated_at = crate::media::now_iso8601();
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for treatment in crate::media::TREATMENTS {
                                if ui.small_button(format!("+ {}", crate::media::treatment_label(treatment))).clicked() {
                                    let _ = crate::media::add_treatment(&mut record, treatment, &crate::media::now_iso8601());
                                }
                            }
                        });
                        ui.separator();
                        ui.label("Créer un dérivé qui hérite des segments et traitements du parent");
                        ui.horizontal_wrapped(|ui| {
                            for treatment in ["montage-improvement", "derivative-generation", "satisfying-loop"] {
                                if ui.small_button(format!("Dérivé · {}", crate::media::treatment_label(treatment))).clicked() {
                                    if let Ok(derived) = crate::media::derive_media(&record, treatment, &crate::media::now_iso8601()) { derived_records.push(derived); }
                                }
                            }
                        });
                    });
                if record != before { changed = true; }
                next_records.push(record);
            }
        });
        if empty_filter && !self.media_records.is_empty() { ui.label("Aucun média ne correspond aux filtres."); }
        if self.media_records.is_empty() { ui.label("Aucun média dans le catalogue du projet actif."); }
        if !derived_records.is_empty() { next_records.extend(derived_records); changed = true; }
        if changed {
            self.media_records = next_records;
            self.media_dirty = true;
            self.media_notice = Some("Modifications locales en attente de sauvegarde dans une nouvelle révision.".to_owned());
        }
        let history = self.operations.iter().filter(|operation| operation.tool_id == "media").collect::<Vec<_>>();
        ui.heading(format!("Historique de classification · {} opération(s)", history.len()));
        if history.is_empty() { ui.small("Les sauvegardes et leurs résultats apparaîtront ici."); }
        for operation in history.iter().take(8) {
            ui.group(|ui| {
                ui.label(format!("{} · {} · révision attendue {} · {} média(s)", operation.status,
                    operation.operation_id, operation.inputs.get("expectedRevision").and_then(Value::as_i64).unwrap_or(0),
                    operation.inputs.get("mediaCount").and_then(Value::as_u64).unwrap_or(0)));
                if let Some(error) = &operation.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                ui.small(format!("Résultat : {}", serde_json::to_string(&operation.outputs).unwrap_or_default()));
            });
        }
        if ui.button("Ouvrir l’historique complet des opérations").clicked() { self.screen = Screen::History; }
        self.render_module_action_shortcuts(ui, "media");
    }

    fn sync_compilation_inputs(&mut self) {
        if self.compilation_loaded_project_id == self.project_id { return; }
        self.compilation_loaded_project_id = self.project_id.clone();
        self.compilation_report = None;
        self.compilation_preflight = None;
        self.compilation_job = None;
        self.compilation_job_poll_at = Instant::now();
        self.compilation_selected_ids.clear();
        self.compilation_pending_copy = None;
        self.compilation_error = None;
        self.compilation_notice = None;
        self.compilation_output_title = self.projects.iter()
            .find(|project| project.project_id == self.project_id)
            .map(|project| project.title.clone()).unwrap_or_default();

        let mut templates = builtin_compilation_templates();
        if let Ok(database) = Database::open() {
            if let Ok(Some(raw)) = database.setting_text("compilation_custom_template") {
                if let Ok(template) = serde_json::from_str::<Value>(&raw) {
                    if template.get("id").and_then(Value::as_str) == Some("my-compilation") {
                        templates.insert(0, template);
                    }
                }
            }
        }
        self.compilation_template = templates.first().cloned().unwrap_or_else(|| builtin_compilation_templates()[0].clone());
        self.compilation_templates = templates;
        self.compilation_duration = 30;
        if !self.project_id.is_empty() {
            if let Ok(database) = Database::open() {
                self.operations = database.list_operations(&self.project_id).unwrap_or_default();
                self.artifacts = database.list_artifacts(&self.project_id).unwrap_or_default();
            }
        }
    }

    fn poll_compilation_job(&mut self) {
        if self.project_id.is_empty() || Instant::now() < self.compilation_job_poll_at { return; }
        self.compilation_job_poll_at = Instant::now() + Duration::from_millis(450);
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return };
        let index_dir = local_app_data.join("TrackContent").join("Desktop").join("capcut-compilation").join("jobs").join("latest");
        let Ok(entries) = std::fs::read_dir(index_dir) else { return };
        let active = self.projects.iter().find(|project| project.project_id == self.project_id);
        let expected_draft = active.and_then(|project| project.draft_id.as_deref()).unwrap_or_default();
        let mut latest: Option<Value> = None;
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) { continue; }
            let Ok(bytes) = std::fs::read(entry.path()) else { continue };
            let Ok(candidate) = serde_json::from_slice::<Value>(&bytes) else { continue };
            if candidate.get("projectId").and_then(Value::as_str) != Some(self.project_id.as_str())
                || candidate.get("draftId").and_then(Value::as_str) != Some(expected_draft) { continue; }
            let is_newer = latest.as_ref().is_none_or(|current| {
                candidate.get("createdAt").and_then(Value::as_str).unwrap_or_default()
                    > current.get("createdAt").and_then(Value::as_str).unwrap_or_default()
            });
            if is_newer { latest = Some(candidate); }
        }
        self.compilation_job = latest;
    }

    fn start_compilation_action(&mut self, action: &str) {
        if self.script_run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str).is_some_and(|id| id.starts_with("capcut.compilation-"))
                && run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            self.compilation_error = Some("Une action Compilation est en cours; attends son résultat ou annule-la dans le panneau du script.".to_owned());
            return;
        }
        let script_id = match action {
            "inspect" => "capcut.compilation-inspect",
            "preflight" => "capcut.compilation-preflight",
            "run" => "capcut.compilation-run",
            _ => { self.compilation_error = Some("Action Compilation inconnue.".to_owned()); return; }
        };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else {
            self.compilation_error = Some("Choisis un projet natif avant d’inspecter CapCut.".to_owned());
            return;
        };
        let draft_id = project.draft_id.clone().unwrap_or_default();
        if draft_id.is_empty() || project.capcut_title.as_deref() != Some(project.title.as_str()) {
            self.compilation_error = Some("L’action exige un brouillon lié unique et un titre Studio/CapCut identique.".to_owned());
            return;
        }
        if action == "run" && !self.compilation_preflight_matches_current() {
            self.compilation_error = Some("Relance le précontrôle après la dernière modification avant de créer la copie.".to_owned());
            return;
        }
        let media_json = serde_json::to_string(&self.compilation_selected_ids).unwrap_or_else(|_| "[]".to_owned());
        let template_json = serde_json::to_string(&self.compilation_template).unwrap_or_else(|_| "{}".to_owned());
        let values = BTreeMap::from([
            ("projectId".to_owned(), project.project_id.clone()),
            ("draftId".to_owned(), draft_id),
            ("projectTitle".to_owned(), project.title.clone()),
            ("mediaIds".to_owned(), media_json),
            ("duration".to_owned(), self.compilation_duration.to_string()),
            ("outputTitle".to_owned(), self.compilation_output_title.clone()),
            ("templateJson".to_owned(), template_json),
        ]);
        self.module_action_id = script_id.to_owned();
        self.script_inputs = values.clone();
        self.script_plan = None;
        self.script_run = None;
        self.script_write_confirmed = false;
        self.compilation_error = None;
        if action != "run" { self.compilation_preflight = None; }
        self.compilation_notice = Some(match action {
            "inspect" => "Préparation de l’inspection CapCut…".to_owned(),
            "preflight" => "Préparation du précontrôle Compilation…".to_owned(),
            _ => "Préparation de la copie CapCut…".to_owned(),
        });
        self.send_script_request("module-action.plan", "plan", json!({ "script_id": script_id, "inputs": values }));
    }

    fn compilation_preflight_matches_current(&self) -> bool {
        let Some(preflight) = &self.compilation_preflight else { return false; };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else { return false; };
        preflight.get("status").and_then(Value::as_str) == Some("ready")
            && preflight.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
            && preflight.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("duration").and_then(Value::as_u64) == Some(self.compilation_duration as u64)
            && preflight.get("outputTitle").and_then(Value::as_str) == Some(self.compilation_output_title.as_str())
            && preflight.get("template") == Some(&self.compilation_template)
            && preflight.get("mediaIds").and_then(Value::as_array).is_some_and(|ids| {
                ids.iter().filter_map(Value::as_str).eq(self.compilation_selected_ids.iter().map(String::as_str))
            })
    }

    fn sync_frame_animation_inputs(&mut self) {
        if self.frame_animation_loaded_project_id != self.project_id {
            self.frame_animation_loaded_project_id = self.project_id.clone();
            self.frame_animation_report = None;
            self.frame_animation_preflight = None;
            self.frame_animation_selected_ids.clear();
            self.frame_animation_session = None;
            self.frame_animation_render = None;
            self.frame_animation_insert_result = None;
            self.frame_animation_capture_artifacts.clear();
            self.frame_animation_pending_copy = None;
            self.frame_animation_registered_run_id.clear();
            self.frame_animation_preview = None;
            self.frame_animation_error = None;
            self.frame_animation_notice = None;
            self.frame_animation_templates = crate::frame_animation::FrameAnimationTemplate::builtins();
            self.frame_animation_template = self.frame_animation_templates[0].clone();
            self.frame_animation_output_title = self.projects.iter().find(|project| project.project_id == self.project_id)
                .map(|project| project.title.clone()).unwrap_or_default();
            self.frame_animation_mode = "single".to_owned();
            self.frame_animation_capture_density = "auto".to_owned();
            self.frame_animation_capture_count = 30;
            self.frame_animation_duration = 5;
            self.frame_animation_audio = false;
            self.frame_animation_insert_at = "end".to_owned();
            self.frame_animation_insert_time = 0.0;
            if !self.project_id.is_empty() {
                if let Ok(database) = Database::open() {
                    let key = format!("frame-animation.templates.{}", self.project_id);
                    if let Ok(Some(raw)) = database.setting_text(&key) {
                        if let Ok(values) = serde_json::from_str::<Vec<Value>>(&raw) {
                            for value in values {
                                if let Ok(mut template) = crate::frame_animation::from_engine_json(&value) {
                                    if !self.frame_animation_templates.iter().any(|item| item.id == template.id) {
                                        if !template.id.starts_with("custom-") { template.id = format!("custom-{}", uuid::Uuid::new_v4()); }
                                        self.frame_animation_templates.push(template);
                                    }
                                }
                            }
                        }
                    }
                    if let Ok(operations) = database.list_operations(&self.project_id) {
                        let mut records = operations.into_iter().filter(|operation| operation.tool_id == "frame-animation").collect::<Vec<_>>();
                        records.sort_by_key(|operation| std::cmp::Reverse(operation.created_at_ms));
                        for operation in records {
                            match operation.outputs.get("format").and_then(Value::as_str) {
                                Some("track-content-frame-animation-inspect") if self.frame_animation_report.is_none() => self.frame_animation_report = operation.outputs.get("report").cloned(),
                                Some("track-content-frame-animation-preflight") if self.frame_animation_preflight.is_none() => self.frame_animation_preflight = Some(operation.outputs.clone()),
                                Some("track-content-frame-animation-session") if self.frame_animation_session.is_none() => {
                                    self.frame_animation_session = Some(operation.outputs.clone());
                                    self.frame_animation_capture_artifacts = operation.outputs.get("artifacts").and_then(Value::as_array).cloned().unwrap_or_default();
                                }
                                Some("track-content-frame-animation-render") if self.frame_animation_render.is_none() => self.frame_animation_render = Some(operation.outputs.clone()),
                                Some("track-content-frame-animation-insert") if self.frame_animation_insert_result.is_none() => self.frame_animation_insert_result = Some(operation.outputs.clone()),
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else { return };
        self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
        self.script_inputs.insert("draftId".to_owned(), project.draft_id.clone().unwrap_or_default());
        self.script_inputs.insert("projectTitle".to_owned(), project.title.clone());
        self.script_inputs.insert("mediaIds".to_owned(), serde_json::to_string(&self.frame_animation_selected_ids.iter().collect::<Vec<_>>()).unwrap_or_else(|_| "[]".to_owned()));
        self.script_inputs.insert("mode".to_owned(), self.frame_animation_mode.clone());
        self.script_inputs.insert("captureDensity".to_owned(), self.frame_animation_capture_density.clone());
        self.script_inputs.insert("captureCount".to_owned(), self.frame_animation_capture_count.to_string());
        self.script_inputs.insert("duration".to_owned(), self.frame_animation_duration.to_string());
        self.script_inputs.insert("audio".to_owned(), self.frame_animation_audio.to_string());
        self.script_inputs.insert("templateJson".to_owned(), self.frame_animation_template.to_engine_json().to_string());
        self.script_inputs.insert("sessionId".to_owned(), self.frame_animation_session.as_ref().and_then(|value| value.get("sessionId")).and_then(Value::as_str).unwrap_or_default().to_owned());
        self.script_inputs.insert("renderId".to_owned(), self.frame_animation_render.as_ref().and_then(|value| value.get("renderId")).and_then(Value::as_str).unwrap_or_default().to_owned());
        self.script_inputs.insert("outputTitle".to_owned(), self.frame_animation_output_title.clone());
        self.script_inputs.insert("insertAt".to_owned(), self.frame_animation_insert_at.clone());
        self.script_inputs.insert("insertTime".to_owned(), format!("{:.1}", self.frame_animation_insert_time));
    }

    fn persist_frame_animation_templates(&mut self) {
        let custom = self.frame_animation_templates.iter().filter(|template| template.id.starts_with("custom-"))
            .map(crate::frame_animation::FrameAnimationTemplate::to_engine_json).collect::<Vec<_>>();
        let value = serde_json::to_string(&custom).unwrap_or_else(|_| "[]".to_owned());
        let key = format!("frame-animation.templates.{}", self.project_id);
        if let Err(error) = Database::open().and_then(|mut database| database.set_setting_text(&key, &value)) {
            self.frame_animation_error = Some(format!("Le template est utilisable, mais sa sauvegarde Desktop a échoué : {error}"));
        }
    }

    fn invalidate_frame_animation_jobs(&mut self) {
        self.frame_animation_preflight = None;
        self.frame_animation_session = None;
        self.frame_animation_render = None;
        self.frame_animation_capture_artifacts.clear();
        self.frame_animation_pending_copy = None;
        self.frame_animation_preview = None;
    }

    fn frame_animation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_frame_animation_inputs();
        if !self.script_catalog_requested {
            self.script_catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }}));
        }
        let active = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        let link_ready = active.as_ref().is_some_and(|project| project.draft_id.as_deref() == Some(self.draft_id.as_str())
            && !self.draft_id.is_empty() && project.capcut_title.as_deref() == Some(project.title.as_str()));
        ui.heading("Animation des captures CapCut");
        ui.label("Inspecter la timeline, extraire les captures, choisir un template, rendre le MP4 et l’insérer sur une nouvelle piste d’une copie.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Projet actif verrouillé").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { &self.project_id }));
            ui.label(format!("draftId : {}", if self.draft_id.is_empty() { "aucune liaison" } else { &self.draft_id }));
            if let Some(project) = &active { ui.small(format!("Titre Studio : {} · titre CapCut : {}", project.title, project.capcut_title.as_deref().unwrap_or("non lié"))); }
            if !link_ready { ui.colored_label(egui::Color32::YELLOW, "Choisis un projet lié à un seul draftId dont le titre Studio correspond exactement au titre CapCut."); }
            if ui.button("Changer le projet actif…").clicked() { self.screen = Screen::Projects; }
        });
        if !link_ready {
            self.render_module_action_shortcuts(ui, "frame-animation");
            return;
        }

        let mut invalidate_jobs = false;
        ui.group(|ui| {
            ui.label(egui::RichText::new("Capture de la timeline").strong());
            ui.horizontal_wrapped(|ui| {
                ui.label("Mode");
                egui::ComboBox::from_id_salt("frame-animation-mode").selected_text(&self.frame_animation_mode).show_ui(ui, |ui| {
                    for (id, title) in [("single", "Une vidéo"), ("multi", "Multi-sélection · sortie combinée"), ("batch", "Batch · une sortie par vidéo")] {
                        if ui.selectable_value(&mut self.frame_animation_mode, id.to_owned(), title).changed() {
                            if self.frame_animation_mode == "single" {
                                self.frame_animation_selected_ids = self.frame_animation_selected_ids.iter().take(1).cloned().collect();
                            }
                            invalidate_jobs = true;
                        }
                    }
                });
                ui.label("Densité");
                egui::ComboBox::from_id_salt("frame-animation-density").selected_text(if self.frame_animation_capture_density == "auto" { "Auto · 2 images/s" } else { "Manuelle · 30–150" }).show_ui(ui, |ui| {
                    if ui.selectable_value(&mut self.frame_animation_capture_density, "auto".to_owned(), "Auto · 2 images/s").changed() { invalidate_jobs = true; }
                    if ui.selectable_value(&mut self.frame_animation_capture_density, "manual".to_owned(), "Manuelle · 30–150").changed() { invalidate_jobs = true; }
                });
                if self.frame_animation_capture_density == "manual" && ui.add(egui::Slider::new(&mut self.frame_animation_capture_count, 30..=150).text("Captures par source")).changed() { invalidate_jobs = true; }
                if ui.add(egui::Slider::new(&mut self.frame_animation_duration, 1..=5).text("Durée · secondes")).changed() { invalidate_jobs = true; }
                if ui.checkbox(&mut self.frame_animation_audio, "Extraire les extraits audio").changed() { invalidate_jobs = true; }
            });
        });

        ui.group(|ui| {
            ui.label(egui::RichText::new("Vidéos visibles dans le brouillon").strong());
            ui.small("Inspecte le brouillon puis coche explicitement les médias. Aucune sélection n’est déduite automatiquement.");
            let media = self.frame_animation_report.as_ref().and_then(|report| report.get("media")).and_then(Value::as_array).cloned().unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucun rapport chargé.");
                if ui.button("Inspecter le brouillon CapCut").clicked() {
                    self.module_action_id = "capcut.frame-animation-inspect".to_owned(); self.script_selected_id = self.module_action_id.clone();
                }
            } else {
                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                    for item in &media {
                        let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else { continue };
                        let blockers = item.get("blockers").and_then(Value::as_array).cloned().unwrap_or_default();
                        let blocked = !blockers.is_empty() || item.get("available").and_then(Value::as_bool) != Some(true);
                        let mut selected = self.frame_animation_selected_ids.contains(media_id);
                        let label = format!("{} · {} portion(s) · {}", item.get("name").and_then(Value::as_str).unwrap_or("Vidéo sans nom"),
                            item.get("occurrenceCount").and_then(Value::as_u64).unwrap_or(0),
                            item.get("duration").and_then(Value::as_f64).map(|seconds| format!("{seconds:.1} s")).unwrap_or_else(|| "durée inconnue".to_owned()));
                        if ui.add_enabled(!blocked, egui::Checkbox::new(&mut selected, label)).changed() {
                            if selected {
                                if self.frame_animation_mode == "single" { self.frame_animation_selected_ids.clear(); }
                                self.frame_animation_selected_ids.insert(media_id.to_owned());
                            } else { self.frame_animation_selected_ids.remove(media_id); }
                            invalidate_jobs = true;
                        }
                        if blocked { for blocker in blockers.iter().filter_map(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, blocker); } }
                        if let Some(warnings) = item.get("warnings").and_then(Value::as_array) {
                            for warning in warnings.iter().filter_map(Value::as_str) { ui.colored_label(egui::Color32::YELLOW, warning); }
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.frame_animation_selected_ids = media.iter().filter(|item| item.get("available").and_then(Value::as_bool) == Some(true)
                            && item.get("blockers").and_then(Value::as_array).is_none_or(Vec::is_empty))
                            .filter_map(|item| item.get("mediaId").and_then(Value::as_str).map(str::to_owned)).collect();
                        if self.frame_animation_mode == "single" { self.frame_animation_selected_ids = self.frame_animation_selected_ids.iter().take(1).cloned().collect(); }
                        invalidate_jobs = true;
                    }
                    if ui.button("Tout désélectionner").clicked() { self.frame_animation_selected_ids.clear(); invalidate_jobs = true; }
                    ui.label(format!("{} vidéo(s) sélectionnée(s)", self.frame_animation_selected_ids.len()));
                });
            }
        });

        ui.group(|ui| {
            ui.label(egui::RichText::new("Templates et réglages").strong());
            ui.horizontal_wrapped(|ui| {
                for template in &self.frame_animation_templates {
                    if ui.selectable_label(self.frame_animation_template.id == template.id, &template.name).clicked() {
                        self.frame_animation_template = template.clone(); invalidate_jobs = true;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut changed = false;
                ui.label("Nom"); changed |= ui.add(egui::TextEdit::singleline(&mut self.frame_animation_template.name).desired_width(180.0)).changed();
                ui.label("Mise en page");
                egui::ComboBox::from_id_salt("frame-animation-layout").selected_text(&self.frame_animation_template.layout).show_ui(ui, |ui| {
                    for value in ["flipbook", "photo-montage", "collage", "filmstrip", "cards", "grid"] { changed |= ui.selectable_value(&mut self.frame_animation_template.layout, value.to_owned(), value).changed(); }
                });
                ui.label("Ordre");
                egui::ComboBox::from_id_salt("frame-animation-order").selected_text(&self.frame_animation_template.order).show_ui(ui, |ui| {
                    for value in ["chronological", "reverse", "ping-pong"] { changed |= ui.selectable_value(&mut self.frame_animation_template.order, value.to_owned(), value).changed(); }
                });
                changed |= ui.add(egui::Slider::new(&mut self.frame_animation_template.intensity, 0.0..=1.0).text("Intensité")).changed();
                ui.label("Mouvement");
                egui::ComboBox::from_id_salt("frame-animation-motion").selected_text(&self.frame_animation_template.motion).show_ui(ui, |ui| {
                    for value in ["none", "zoom-in", "zoom-out", "pan"] { changed |= ui.selectable_value(&mut self.frame_animation_template.motion, value.to_owned(), value).changed(); }
                });
                ui.label("Transition");
                egui::ComboBox::from_id_salt("frame-animation-transition").selected_text(&self.frame_animation_template.transition).show_ui(ui, |ui| {
                    for value in ["cut", "crossfade", "flash", "slide"] { changed |= ui.selectable_value(&mut self.frame_animation_template.transition, value.to_owned(), value).changed(); }
                });
                changed |= ui.add(egui::Slider::new(&mut self.frame_animation_template.gap, 0..=80).text("Espacement")).changed();
                changed |= ui.add(egui::Slider::new(&mut self.frame_animation_template.hero_count, 4..=30).text("Images fortes")).changed();
                let mut background = parse_hex_color(&self.frame_animation_template.background).unwrap_or(egui::Color32::from_rgb(9, 9, 11));
                let mut accent = parse_hex_color(&self.frame_animation_template.accent).unwrap_or(egui::Color32::WHITE);
                ui.label("Fond");
                if ui.color_edit_button_srgba(&mut background).changed() { self.frame_animation_template.background = format!("#{:02x}{:02x}{:02x}", background.r(), background.g(), background.b()); changed = true; }
                ui.label("Accent");
                if ui.color_edit_button_srgba(&mut accent).changed() { self.frame_animation_template.accent = format!("#{:02x}{:02x}{:02x}", accent.r(), accent.g(), accent.b()); changed = true; }
                if changed {
                    if !self.frame_animation_template.id.starts_with("custom-") { self.frame_animation_template.id = format!("custom-{}", uuid::Uuid::new_v4()); }
                    self.frame_animation_template.clamp();
                    if let Some(existing) = self.frame_animation_templates.iter_mut().find(|item| item.id == self.frame_animation_template.id) { *existing = self.frame_animation_template.clone(); }
                    else { self.frame_animation_templates.push(self.frame_animation_template.clone()); }
                    self.persist_frame_animation_templates(); invalidate_jobs = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Importer JSON depuis");
                ui.add(egui::TextEdit::singleline(&mut self.frame_animation_import_path).desired_width(300.0).hint_text("Chemin d’un template JSON"));
                if ui.button("Importer et enregistrer").clicked() {
                    let imported = std::fs::read_to_string(&self.frame_animation_import_path).map_err(|error| error.to_string())
                        .and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|error| error.to_string()))
                        .and_then(|value| crate::frame_animation::from_engine_json(&value));
                    match imported {
                        Ok(mut template) => {
                            template.id = format!("custom-{}", uuid::Uuid::new_v4()); self.frame_animation_template = template.clone();
                            self.frame_animation_templates.push(template); self.persist_frame_animation_templates(); invalidate_jobs = true;
                            self.frame_animation_notice = Some("Template importé et enregistré dans Desktop.".to_owned()); self.frame_animation_error = None;
                        }
                        Err(error) => self.frame_animation_error = Some(format!("Import du template impossible : {error}")),
                    }
                }
                ui.label("Exporter vers");
                ui.add(egui::TextEdit::singleline(&mut self.frame_animation_export_path).desired_width(300.0).hint_text("Chemin .json"));
                if ui.button("Exporter JSON").clicked() {
                    let destination = if self.frame_animation_export_path.trim().is_empty() {
                        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|root| root.join("TrackContent/Desktop/exports").join(format!("{}.json", self.frame_animation_template.id)))
                    } else { Some(PathBuf::from(self.frame_animation_export_path.trim())) };
                    let result = destination.ok_or_else(|| "LOCALAPPDATA est absent.".to_owned()).and_then(|path| {
                        if path.exists() { return Err(format!("Le fichier existe déjà : {}", path.display())); }
                        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|error| error.to_string())?; }
                        let body = serde_json::to_string_pretty(&self.frame_animation_template.to_engine_json()).map_err(|error| error.to_string())?;
                        std::fs::write(&path, format!("{body}\n")).map_err(|error| error.to_string())?; Ok(path)
                    });
                    match result {
                        Ok(path) => { self.frame_animation_export_path = path.display().to_string(); self.frame_animation_notice = Some(format!("Template exporté : {}", path.display())); self.frame_animation_error = None; }
                        Err(error) => self.frame_animation_error = Some(error),
                    }
                }
            });
        });

        let selected_duration = self.frame_animation_report.as_ref().and_then(|report| report.get("media")).and_then(Value::as_array).map(|media| {
            media.iter().filter(|item| item.get("mediaId").and_then(Value::as_str).is_some_and(|id| self.frame_animation_selected_ids.contains(id)))
                .flat_map(|item| item.get("occurrences").and_then(Value::as_array).cloned().unwrap_or_default())
                .filter(|occurrence| occurrence.get("visible").and_then(Value::as_bool) != Some(false))
                .map(|occurrence| occurrence.get("targetDuration").and_then(Value::as_f64).unwrap_or_default()).sum::<f64>()
        }).unwrap_or_default();
        let captures = if self.frame_animation_capture_density == "manual" { self.frame_animation_capture_count } else { (selected_duration * 2.0).ceil().clamp(30.0, 150.0) as u32 };
        let total_captures = captures * if self.frame_animation_mode == "batch" { self.frame_animation_selected_ids.len().max(1) as u32 } else { 1 };
        ui.label(format!("{total_captures} capture(s) prévues · {selected_duration:.1} s de timeline · sortie {} s", self.frame_animation_duration));
        ui.horizontal_wrapped(|ui| {
            ui.label("Titre de copie CapCut"); ui.add(egui::TextEdit::singleline(&mut self.frame_animation_output_title).desired_width(340.0));
            ui.label("Insertion");
            egui::ComboBox::from_id_salt("frame-animation-insert-at").selected_text(if self.frame_animation_insert_at == "end" { "Fin du montage" } else { "Timecode manuel" }).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.frame_animation_insert_at, "end".to_owned(), "Fin du montage");
                ui.selectable_value(&mut self.frame_animation_insert_at, "manual".to_owned(), "Timecode manuel");
            });
            if self.frame_animation_insert_at == "manual" { ui.add(egui::DragValue::new(&mut self.frame_animation_insert_time).range(0.0..=1_000_000.0).speed(0.1).suffix(" s")); }
        });
        if invalidate_jobs { self.invalidate_frame_animation_jobs(); }
        self.sync_frame_animation_inputs();
        if let Some(preflight) = &self.frame_animation_preflight {
            ui.group(|ui| {
                ui.label(egui::RichText::new(if preflight.get("status").and_then(Value::as_str) == Some("ready") { "Précontrôle prêt" } else { "Précontrôle bloqué" }).strong());
                for blocker in preflight.get("blockers").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, blocker); }
                if let Some(resources) = preflight.get("resources") { ui.small(format!("Ressources RAM/CPU/locks : {resources}")); }
            });
        }
        self.render_module_action_shortcuts(ui, "frame-animation");
        self.render_frame_animation_result(ui);
        if let Some(notice) = &self.frame_animation_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if let Some(error) = &self.frame_animation_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(module) = crate::tool_catalog::find_module("frame-animation") { ui.colored_label(egui::Color32::YELLOW, module.native_status); }
    }

    fn render_frame_animation_result(&mut self, ui: &mut egui::Ui) {
        if let Some(session) = &self.frame_animation_session {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Session de captures").strong());
                ui.label(format!("{} · {} · {} / {} image(s)", session.get("sessionId").and_then(Value::as_str).unwrap_or("session inconnue"),
                    session.get("status").and_then(Value::as_str).unwrap_or("état inconnu"),
                    session.get("captures").and_then(Value::as_array).map_or(0, Vec::len), session.get("captureCount").and_then(Value::as_u64).unwrap_or(0)));
                if let Some(error) = session.get("error").and_then(Value::as_str).filter(|value| !value.is_empty()) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
            });
        }
        let images = self.frame_animation_capture_artifacts.iter().filter(|item| item.get("kind").and_then(Value::as_str) == Some("image")).cloned().collect::<Vec<_>>();
        if !images.is_empty() {
            ui.group(|ui| {
                ui.label(egui::RichText::new(format!("Captures consultables · {} image(s)", images.len())).strong());
                egui::ScrollArea::horizontal().max_height(48.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (index, image) in images.iter().enumerate() {
                            let title = image.pointer("/metadata/sourceTimestamp").and_then(Value::as_f64).map(|seconds| format!("{seconds:.1} s")).unwrap_or_else(|| format!("Image {}", index + 1));
                            if ui.selectable_label(self.frame_animation_selected_capture == index, title).clicked() {
                                self.frame_animation_selected_capture = index; self.frame_animation_preview = None;
                            }
                        }
                    });
                });
                if let Some(item) = images.get(self.frame_animation_selected_capture.min(images.len() - 1)) {
                    let storage_ref = item.get("storageRef").and_then(Value::as_str).unwrap_or_default().to_owned();
                    self.load_frame_animation_preview(ui.ctx(), &storage_ref);
                    if let Some((_, texture)) = &self.frame_animation_preview {
                        ui.add(egui::Image::new((texture.id(), texture.size_vec2())).max_width(800.0).max_height(520.0));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copier le chemin").clicked() { ui.ctx().copy_text(storage_ref.clone()); }
                        if ui.button("Ouvrir l’image").clicked() { self.open_frame_animation_path(&storage_ref); }
                        ui.add(egui::TextEdit::singleline(&mut self.frame_animation_save_path).desired_width(400.0).hint_text("Enregistrer sous… chemin de destination"));
                        if ui.button("Enregistrer une copie").clicked() { self.save_frame_animation_artifact(&storage_ref); }
                    });
                }
            });
        }
        if let Some(render) = self.frame_animation_render.clone() {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Rendu MP4").strong());
                ui.label(format!("{} · {} · {:.0} %", render.get("renderId").and_then(Value::as_str).unwrap_or("rendu inconnu"),
                    render.get("status").and_then(Value::as_str).unwrap_or("état inconnu"), render.get("progress").and_then(Value::as_f64).unwrap_or_default() * 100.0));
                if let Some(error) = render.get("error").and_then(Value::as_str).filter(|value| !value.is_empty()) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                for item in render.get("artifacts").and_then(Value::as_array).into_iter().flatten().filter(|item| item.get("kind").and_then(Value::as_str) == Some("video")) {
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("animation.mp4").to_owned();
                    let path = item.get("storageRef").and_then(Value::as_str).unwrap_or_default().to_owned();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(name);
                        if ui.button("Ouvrir la vidéo").clicked() { self.open_frame_animation_path(&path); }
                        if ui.button("Copier le chemin vidéo").clicked() { ui.ctx().copy_text(path.clone()); }
                        ui.add(egui::TextEdit::singleline(&mut self.frame_animation_save_path).desired_width(350.0).hint_text("Enregistrer sous…"));
                        if ui.button("Enregistrer une copie").clicked() { self.save_frame_animation_artifact(&path); }
                    });
                }
            });
        }
        if let Some(result) = self.frame_animation_insert_result.clone() {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Insertion sur une copie CapCut").strong());
                let copy = result.pointer("/result/copy").or_else(|| result.pointer("/copy"));
                if let Some(copy) = copy {
                    ui.label(format!("{} · draftId {}", copy.get("name").and_then(Value::as_str).unwrap_or("copie"), copy.get("draftId").and_then(Value::as_str).unwrap_or("—")));
                    ui.small(format!("Original inchangé : {} · timelines synchronisées : {}",
                        result.pointer("/result/audit/originalUnchanged").or_else(|| result.pointer("/audit/originalUnchanged")).and_then(Value::as_bool).unwrap_or(false),
                        result.pointer("/result/audit/mirrorsInSync").or_else(|| result.pointer("/audit/mirrorsInSync")).and_then(Value::as_bool).unwrap_or(false)));
                    if let Some(pending) = &self.frame_animation_pending_copy {
                        let same_title = self.projects.iter().find(|project| project.project_id == self.project_id)
                            .is_some_and(|project| pending.get("name").and_then(Value::as_str) == Some(project.title.as_str()));
                        if !same_title { ui.colored_label(egui::Color32::YELLOW, "Le titre de cette copie ne correspond pas au projet Studio; elle ne peut pas remplacer sa liaison."); }
                        if ui.add_enabled(same_title, egui::Button::new("Remplacer la liaison après validation humaine")).clicked() { self.link_frame_animation_copy(); }
                    }
                }
            });
        }
        if let Some(report) = &self.frame_animation_report {
            let mut text = serde_json::to_string_pretty(report).unwrap_or_default();
            ui.collapsing("Rapport complet d’inspection", |ui| {
                if ui.button("Copier le rapport JSON").clicked() { ui.ctx().copy_text(text.clone()); }
                egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| { ui.add(egui::TextEdit::multiline(&mut text).interactive(false).code_editor().desired_width(f32::INFINITY)); });
            });
        }
    }

    fn load_frame_animation_preview(&mut self, ctx: &egui::Context, storage_ref: &str) {
        if self.frame_animation_preview.as_ref().is_some_and(|(path, _)| path == storage_ref) { return; }
        let decoded = local_desktop_artifact_path(storage_ref).ok().and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|image| image.to_rgba8());
        let Some(rgba) = decoded else { self.frame_animation_error = Some("La capture manque ou ne peut pas être lue depuis les données Desktop.".to_owned()); return; };
        let size = [rgba.width() as usize, rgba.height() as usize];
        if size[0] == 0 || size[1] == 0 || size[0].saturating_mul(size[1]) > 24_000_000 { self.frame_animation_error = Some("La capture dépasse la limite de prévisualisation.".to_owned()); return; }
        let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let texture = ctx.load_texture("frame-animation-capture-preview", image, egui::TextureOptions::LINEAR);
        self.frame_animation_preview = Some((storage_ref.to_owned(), texture));
    }

    fn open_frame_animation_path(&mut self, storage_ref: &str) {
        let result = local_desktop_artifact_path(storage_ref).and_then(|path| Command::new("explorer.exe").arg(path).spawn().map(|_| ()).map_err(|error| format!("Impossible d’ouvrir le fichier : {error}")));
        if let Err(error) = result { self.frame_animation_error = Some(error); }
    }

    fn save_frame_animation_artifact(&mut self, storage_ref: &str) {
        let destination = PathBuf::from(self.frame_animation_save_path.trim());
        let result = local_desktop_artifact_path(storage_ref).and_then(|source| {
            if destination.as_os_str().is_empty() { return Err("Saisis un chemin de destination pour enregistrer une copie.".to_owned()); }
            if destination.exists() { return Err(format!("La destination existe déjà : {}", destination.display())); }
            if let Some(parent) = destination.parent() { std::fs::create_dir_all(parent).map_err(|error| format!("Impossible de préparer le dossier : {error}"))?; }
            std::fs::copy(source, &destination).map_err(|error| format!("Impossible d’enregistrer l’artefact : {error}"))?;
            Ok(destination)
        });
        match result {
            Ok(path) => { self.frame_animation_save_path = path.display().to_string(); self.frame_animation_notice = Some(format!("Copie enregistrée : {}", path.display())); self.frame_animation_error = None; }
            Err(error) => self.frame_animation_error = Some(error),
        }
    }

    fn process_compilation_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !script_id.starts_with("capcut.compilation-") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.compilation_registered_run_id == run_id { return; }
        self.compilation_registered_run_id = run_id.to_owned();
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let draft_id = run.pointer("/inputs/draftId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let failure = (|| -> Result<(Option<Value>, Vec<ArtifactRecord>), String> {
            let summary = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
                .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                .find_map(|entry| entry.get("message").and_then(Value::as_str).and_then(|text| serde_json::from_str::<Value>(text).ok()));
            let Some(summary) = summary else {
                if status == "failed" || status == "cancelled" { return Ok((None, Vec::new())); }
                return Err(run.get("error").and_then(Value::as_str).unwrap_or("Le script Compilation n’a pas produit de reçu JSON.").to_owned());
            };
            if summary.get("format").and_then(Value::as_str) != Some("track-content-compilation-cli-receipt")
                || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || summary.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str()) {
                return Err("Le reçu résumé Compilation ne correspond pas au projectId/draftId actif.".to_owned());
            }
            let summary_path = summary.get("receiptPath").and_then(Value::as_str).ok_or_else(|| "Le reçu Compilation n’indique pas son fichier Desktop.".to_owned())?;
            let receipt_path = local_desktop_artifact_path(summary_path)?;
            let bytes = std::fs::read(&receipt_path).map_err(|error| format!("Impossible de lire le reçu Compilation : {error}"))?;
            let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
            if sha != summary.get("sha256").and_then(Value::as_str).unwrap_or_default()
                || Some(bytes.len() as u64) != summary.get("sizeBytes").and_then(Value::as_u64) {
                return Err("L’empreinte ou la taille du reçu Compilation est invalide.".to_owned());
            }
            let receipt: Value = serde_json::from_slice(&bytes).map_err(|error| format!("Le reçu Compilation n’est pas du JSON valide : {error}"))?;
            if receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1) {
                return Err("Le reçu complet Compilation vise un autre projet ou brouillon.".to_owned());
            }
            let expected_format = match script_id {
                "capcut.compilation-inspect" => "track-content-compilation-inspect",
                "capcut.compilation-preflight" => "track-content-compilation-preflight",
                "capcut.compilation-run" => "track-content-compilation-run",
                _ => return Err("Commande Compilation inconnue.".to_owned()),
            };
            if receipt.get("format").and_then(Value::as_str) != Some(expected_format) {
                return Err(format!("Le reçu ne respecte pas le contrat attendu ({expected_format})."));
            }
            let project = self.projects.iter().find(|item| item.project_id == project_id)
                .ok_or_else(|| "Le projet natif Compilation n’existe plus.".to_owned())?;
            let expected_title = run.pointer("/inputs/projectTitle").and_then(Value::as_str).unwrap_or_default();
            if project.draft_id.as_deref() != Some(draft_id.as_str()) || project.title != expected_title
                || project.capcut_title.as_deref() != Some(expected_title) {
                return Err("La liaison CapCut a changé depuis le lancement; le reçu n’est pas enregistré comme résultat actif.".to_owned());
            }
            if script_id == "capcut.compilation-run" && receipt.get("status").and_then(Value::as_str) == Some("completed") {
                let copy = receipt.get("copy").ok_or_else(|| "Le résultat Compilation ne fournit pas la copie CapCut.".to_owned())?;
                if copy.get("draftId").and_then(Value::as_str).is_none_or(str::is_empty)
                    || copy.get("name").and_then(Value::as_str) != receipt.get("outputTitle").and_then(Value::as_str)
                    || receipt.pointer("/audit/originalUnchanged").and_then(Value::as_bool) != Some(true)
                    || receipt.pointer("/audit/originalTracksPreserved").and_then(Value::as_bool) != Some(true)
                    || receipt.pointer("/audit/mirrorsInSync").and_then(Value::as_bool) != Some(true) {
                    return Err("La copie Compilation n’a pas passé la vérification du titre, des pistes d’origine et des miroirs.".to_owned());
                }
            }
            let mut artifacts = Vec::new();
            for (index, item) in receipt.get("artifacts").and_then(Value::as_array).into_iter().flatten().enumerate() {
                let storage_ref = item.get("storageRef").and_then(Value::as_str).ok_or_else(|| format!("L’artefact Compilation {} ne fournit aucun chemin Desktop.", index + 1))?;
                let path = local_desktop_artifact_path(storage_ref)?;
                let artifact_bytes = std::fs::read(&path).map_err(|error| format!("Impossible de vérifier l’artefact Compilation : {error}"))?;
                let actual_sha = format!("{:x}", sha2::Sha256::digest(&artifact_bytes));
                if actual_sha != item.get("sha256").and_then(Value::as_str).unwrap_or_default()
                    || Some(artifact_bytes.len() as u64) != item.get("sizeBytes").and_then(Value::as_u64) {
                    return Err(format!("L’empreinte de l’artefact Compilation {} est invalide.", index + 1));
                }
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("compilation-agent-{run_id}-{index}"), project_id: project_id.clone(), tool_id: "compilation".to_owned(),
                    kind: item.get("kind").and_then(Value::as_str).unwrap_or("report").to_owned(),
                    name: item.get("name").and_then(Value::as_str).unwrap_or("Rapport Compilation").to_owned(),
                    mime_type: item.get("mimeType").and_then(Value::as_str).unwrap_or("application/json").to_owned(),
                    storage_ref: path.display().to_string(), sha256: actual_sha, prompt: None,
                    metadata: item.get("metadata").cloned().unwrap_or_else(|| json!({"agentRunId":run_id})),
                    created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                });
            }
            artifacts.push(ArtifactRecord {
                artifact_id: format!("compilation-agent-{run_id}-receipt"), project_id: project_id.clone(), tool_id: "compilation".to_owned(),
                kind: "report".to_owned(), name: format!("Reçu complet · {script_id}"), mime_type: "application/json".to_owned(),
                storage_ref: receipt_path.display().to_string(), sha256: sha, prompt: None,
                metadata: json!({"scriptId":script_id,"agentRunId":run_id}), created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
            });
            Ok((Some(receipt), artifacts))
        })();

        let (receipt, artifacts, failure_message) = match failure {
            Ok((receipt, artifacts)) => (receipt, artifacts, None),
            Err(error) => (None, Vec::new(), Some(error)),
        };
        let receipt_status = receipt.as_ref().and_then(|value| value.get("status")).and_then(Value::as_str).unwrap_or_default().to_owned();
        let operation_status = if receipt_status == "blocked" { "blocked" }
            else if status == "cancelled" { "cancelled" }
            else if status != "completed" || failure_message.is_some() { "failed" }
            else { "completed" };
        let output = receipt.clone().unwrap_or_else(|| json!({
            "scriptId": script_id,
            "status": operation_status,
            "error": failure_message.as_deref().or_else(|| run.get("error").and_then(Value::as_str)),
            "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])),
        }));
        let operation = OperationRecord {
            operation_id: format!("compilation-agent-{run_id}"), project_id: project_id.clone(), draft_id: Some(draft_id.clone()), tool_id: "compilation".to_owned(),
            status: operation_status.to_owned(), settings: json!({"scriptId":script_id}), inputs: run.get("inputs").cloned().unwrap_or(Value::Null), outputs: output.clone(),
            error: (operation_status == "failed" || operation_status == "blocked" || operation_status == "cancelled")
                .then(|| failure_message.clone().or_else(|| receipt.as_ref().and_then(|value| value.get("blockers").and_then(Value::as_array).map(|items| items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")))).or_else(|| run.get("error").and_then(Value::as_str).map(str::to_owned)))
                .flatten(),
            created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        let save_result = Database::open().and_then(|mut database| {
            if artifacts.is_empty() { database.save_operation_record(&operation)?; }
            else { database.save_operation_and_artifacts(&operation, &artifacts)?; }
            Ok((database.list_operations(&project_id)?, database.list_artifacts(&project_id)?))
        });
        match save_result {
            Ok((operations, registered_artifacts)) => {
                self.operations = operations;
                self.artifacts = registered_artifacts;
                if project_id == self.project_id {
                    if let Some(receipt) = receipt {
                        match script_id {
                            "capcut.compilation-inspect" => {
                                self.compilation_report = receipt.get("report").cloned();
                                self.compilation_preflight = None;
                                if let Some(media) = receipt.pointer("/report/media").and_then(Value::as_array) {
                                    self.compilation_selected_ids = media.iter().filter(|item| {
                                        item.get("available").and_then(Value::as_bool) == Some(true)
                                            && item.get("readable").and_then(Value::as_bool) == Some(true)
                                            && item.get("occurrences").and_then(Value::as_array).is_some_and(|items| items.iter().any(|occurrence| {
                                                occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                                                    && occurrence.get("sourceDuration").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                                            }))
                                    }).filter_map(|item| item.get("mediaId").and_then(Value::as_str).map(str::to_owned)).collect();
                                }
                                self.compilation_notice = Some("Inspection CapCut enregistrée. Vérifie les sources puis précontrôle la sélection.".to_owned());
                            }
                            "capcut.compilation-preflight" => {
                                self.compilation_preflight = Some(receipt.clone());
                                self.compilation_notice = Some(if receipt_status == "ready" {
                                    "Précontrôle prêt. Les réglages sont verrouillés par leur empreinte logique; confirme ensuite la création de la copie.".to_owned()
                                } else { "Le précontrôle a détecté des blocages; corrige-les puis relance-le.".to_owned() });
                            }
                            "capcut.compilation-run" if receipt_status == "completed" => {
                                self.compilation_pending_copy = receipt.get("copy").cloned();
                                self.compilation_notice = Some("Copie CapCut prête. La liaison du projet d’origine est restée inchangée.".to_owned());
                            }
                            _ => {}
                        }
                    } else {
                        self.compilation_error = failure_message.or_else(|| run.get("error").and_then(Value::as_str).map(str::to_owned));
                        self.compilation_notice = None;
                    }
                    if operation_status == "failed" && self.compilation_error.is_none() {
                        self.compilation_error = operation.error.clone();
                        self.compilation_notice = None;
                    }
                }
            }
            Err(error) => {
                let message = format!("Le résultat Compilation n’a pas été enregistré dans SQLite : {error}");
                self.compilation_error = Some(message.clone());
                self.error = Some(message);
            }
        }
    }

    fn process_hyperframes_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !matches!(script_id, "hyperframes.preflight" | "hyperframes.render") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.hyperframes_registered_run_id == run_id { return; }
        self.hyperframes_registered_run_id = run_id.to_owned();
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let registration = (|| -> Result<(Value, Vec<ArtifactRecord>, String, String), String> {
            if project_id.is_empty() || !self.projects.iter().any(|project| project.project_id == project_id) {
                return Err("Le projectId HyperFrames n’existe plus dans la bibliothèque Desktop.".to_owned());
            }
            if run.pointer("/inputs/projectId").and_then(Value::as_str) != Some(project_id.as_str()) {
                return Err("Les entrées du run et son projectId de portée ne correspondent pas.".to_owned());
            }
            let quality = run.pointer("/inputs/quality").and_then(Value::as_str).unwrap_or_default();
            if !matches!(quality, "preview" | "final") { return Err("La qualité dans le reçu HyperFrames est inconnue.".to_owned()); }
            let summary = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
                .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                .find_map(|entry| entry.get("message").and_then(Value::as_str).and_then(|line| {
                    line.lines().rev().find_map(|line| serde_json::from_str::<Value>(line).ok())
                }));
            let mut artifacts = Vec::new();
            let operation_status;
            let output;
            let failure;
            if script_id == "hyperframes.preflight" {
                let Some(summary) = summary else {
                    if status == "failed" || status == "cancelled" {
                        operation_status = if status == "cancelled" { "cancelled" } else { "failed" };
                        output = json!({ "scriptId": script_id, "status": operation_status, "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])) });
                        failure = run.get("error").and_then(Value::as_str).map(str::to_owned);
                        return Ok((output, artifacts, operation_status.to_owned(), failure.unwrap_or_default()));
                    }
                    return Err("Le précontrôle HyperFrames n’a pas produit son rapport JSON v1.".to_owned());
                };
                if summary.get("format").and_then(Value::as_str) != Some("track-content-hyperframes-preflight")
                    || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || summary.get("quality").and_then(Value::as_str) != Some(quality) {
                    return Err("Le rapport de précontrôle HyperFrames ne correspond pas au projectId, à la qualité ou au schéma v1.".to_owned());
                }
                let ready = summary.get("ready").and_then(Value::as_bool).unwrap_or(false);
                operation_status = if ready { "completed" } else { "blocked" };
                output = summary;
                failure = if ready { None } else {
                    Some(output.get("blockers").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join("; "))
                };
            } else {
                let Some(summary) = summary else {
                    if status == "failed" || status == "cancelled" {
                        operation_status = if status == "cancelled" { "cancelled" } else { "failed" };
                        output = json!({ "scriptId": script_id, "status": operation_status, "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])) });
                        failure = run.get("error").and_then(Value::as_str).map(str::to_owned);
                        return Ok((output, artifacts, operation_status.to_owned(), failure.unwrap_or_default()));
                    }
                    return Err("Le rendu HyperFrames n’a pas produit son reçu JSON v1.".to_owned());
                };
                if summary.get("format").and_then(Value::as_str) != Some("track-content-hyperframes-cli-receipt")
                    || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || summary.get("quality").and_then(Value::as_str) != Some(quality)
                    || summary.get("status").and_then(Value::as_str) != Some("completed") {
                    return Err("Le reçu HyperFrames ne correspond pas au projet, à la qualité ou au statut terminé.".to_owned());
                }
                let report_path = summary.get("reportPath").and_then(Value::as_str).ok_or_else(|| "Le reçu HyperFrames ne donne pas le rapport Desktop.".to_owned())?;
                let report_path = local_desktop_artifact_path(report_path)?;
                let report_bytes = std::fs::read(&report_path).map_err(|error| format!("Impossible de lire le rapport HyperFrames : {error}"))?;
                let report_sha = format!("{:x}", sha2::Sha256::digest(&report_bytes));
                if report_sha != summary.get("sha256").and_then(Value::as_str).unwrap_or_default()
                    || Some(report_bytes.len() as u64) != summary.get("sizeBytes").and_then(Value::as_u64) {
                    return Err("L’empreinte ou la taille du rapport HyperFrames ne correspond pas au reçu.".to_owned());
                }
                let report: Value = serde_json::from_slice(&report_bytes).map_err(|error| format!("Le rapport HyperFrames est un JSON invalide : {error}"))?;
                if report.get("format").and_then(Value::as_str) != Some("track-content-hyperframes-render")
                    || report.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || report.get("quality").and_then(Value::as_str) != Some(quality) {
                    return Err("Le rapport complet HyperFrames vise un autre projet, une autre qualité ou un schéma inconnu.".to_owned());
                }
                for (index, item) in summary.get("artifacts").and_then(Value::as_array).into_iter().flatten().enumerate() {
                    let storage_ref = item.get("storageRef").and_then(Value::as_str).ok_or_else(|| format!("L’artefact HyperFrames {} ne donne aucun chemin.", index + 1))?;
                    let file_path = local_desktop_artifact_path(storage_ref)?;
                    let bytes = std::fs::read(&file_path).map_err(|error| format!("Impossible de vérifier l’artefact HyperFrames : {error}"))?;
                    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
                    if digest != item.get("sha256").and_then(Value::as_str).unwrap_or_default()
                        || Some(bytes.len() as u64) != item.get("sizeBytes").and_then(Value::as_u64) {
                        return Err(format!("L’empreinte ou la taille de l’artefact {} est invalide.", item.get("name").and_then(Value::as_str).unwrap_or("inconnu")));
                    }
                    artifacts.push(ArtifactRecord {
                        artifact_id: format!("hyperframes-agent-{run_id}-{index}"), project_id: project_id.clone(), tool_id: "hyperframes".to_owned(),
                        kind: item.get("kind").and_then(Value::as_str).unwrap_or("report").to_owned(),
                        name: item.get("name").and_then(Value::as_str).unwrap_or("Résultat HyperFrames").to_owned(),
                        mime_type: item.get("mimeType").and_then(Value::as_str).unwrap_or("application/octet-stream").to_owned(),
                        storage_ref: file_path.display().to_string(), sha256: digest, prompt: None,
                        metadata: json!({ "quality": quality, "agentRunId": run_id }),
                        created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                    });
                }
                operation_status = "completed";
                output = report;
                failure = None;
            }
            Ok((output, artifacts, operation_status.to_owned(), failure.unwrap_or_default()))
        })();

        let (output, artifacts, operation_status, failure_message) = match registration {
            Ok((output, artifacts, status, failure)) => (output, artifacts, status, failure),
            Err(error) => (json!({ "scriptId": script_id, "status": "failed", "registrationError": error, "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])) }), Vec::new(), "failed".to_owned(), error),
        };
        let error = (!failure_message.is_empty()).then_some(failure_message);
        let operation = OperationRecord {
            operation_id: format!("hyperframes-agent-{run_id}"), project_id: project_id.clone(), draft_id: None, tool_id: "hyperframes".to_owned(),
            status: operation_status.clone(), settings: json!({ "scriptId": script_id }), inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: output.clone(), error: error.clone(), created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        let saved = Database::open().and_then(|mut database| {
            if artifacts.is_empty() { database.save_operation_record(&operation)?; }
            else { database.save_operation_and_artifacts(&operation, &artifacts)?; }
            Ok((database.list_operations(&project_id)?, database.list_artifacts(&project_id)?))
        });
        match saved {
            Ok((operations, all_artifacts)) => {
                self.operations = operations;
                self.artifacts = all_artifacts;
                self.hyperframes_error = error;
                self.hyperframes_notice = Some(match operation_status.as_str() {
                    "completed" if script_id == "hyperframes.preflight" => "Précontrôle HyperFrames enregistré dans l’historique.".to_owned(),
                    "completed" => format!("Rendu HyperFrames enregistré : {} artefact(s) vérifié(s).", artifacts.len()),
                    "blocked" => "Le précontrôle HyperFrames a relevé des blocages; consulte le rapport avant de continuer.".to_owned(),
                    _ => "L’exécution HyperFrames est enregistrée avec son état et son erreur.".to_owned(),
                });
            }
            Err(save_error) => {
                let visible = format!("Le résultat HyperFrames n’a pas été enregistré dans SQLite : {save_error}");
                self.hyperframes_error = Some(visible.clone());
                self.error = Some(visible);
            }
        }
    }

    fn process_frame_animation_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !script_id.starts_with("capcut.frame-animation-") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.frame_animation_registered_run_id == run_id { return; }
        self.frame_animation_registered_run_id = run_id.to_owned();
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let draft_id = run.pointer("/inputs/draftId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let failure = (|| -> Result<(Value, Vec<ArtifactRecord>, PathBuf), String> {
            let summary = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
                .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                .find_map(|entry| entry.get("message").and_then(Value::as_str).and_then(|text| serde_json::from_str::<Value>(text).ok()))
                .ok_or_else(|| run.get("error").and_then(Value::as_str).unwrap_or("Le run n’a pas produit de reçu JSON natif.").to_owned())?;
            if summary.get("format").and_then(Value::as_str) != Some("track-content-frame-animation-cli-receipt")
                || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || summary.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str()) {
                return Err("Le reçu résumé ne correspond pas au projet Desktop et au brouillon lié.".to_owned());
            }
            let summary_path = summary.get("receiptPath").and_then(Value::as_str).ok_or_else(|| "Le reçu ne fournit pas son chemin Desktop.".to_owned())?;
            let receipt_path = local_desktop_artifact_path(summary_path)?;
            let receipt_bytes = std::fs::read(&receipt_path).map_err(|error| format!("Impossible de lire le reçu complet : {error}"))?;
            let receipt_sha = format!("{:x}", sha2::Sha256::digest(&receipt_bytes));
            if receipt_sha != summary.get("sha256").and_then(Value::as_str).unwrap_or_default()
                || Some(receipt_bytes.len() as u64) != summary.get("sizeBytes").and_then(Value::as_u64) {
                return Err("L’empreinte ou la taille du reçu complet ne correspond pas au reçu résumé.".to_owned());
            }
            let receipt: Value = serde_json::from_slice(&receipt_bytes).map_err(|error| format!("Le reçu complet est JSON invalide : {error}"))?;
            if receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt.get("draftId").and_then(Value::as_str).or_else(|| receipt.get("sourceDraftId").and_then(Value::as_str)) != Some(draft_id.as_str()) {
                return Err("Le reçu complet vise un autre projectId ou draftId.".to_owned());
            }
            let expected_format = match script_id {
                "capcut.frame-animation-inspect" => "track-content-frame-animation-inspect",
                "capcut.frame-animation-preflight" => "track-content-frame-animation-preflight",
                "capcut.frame-animation-capture" => "track-content-frame-animation-session",
                "capcut.frame-animation-render" => "track-content-frame-animation-render",
                "capcut.frame-animation-insert" => "track-content-frame-animation-insert",
                _ => return Err("Commande d’animation frame inconnue.".to_owned()),
            };
            if receipt.get("format").and_then(Value::as_str) != Some(expected_format) || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1) {
                return Err(format!("Le reçu ne correspond pas au contrat v1 attendu ({expected_format})."));
            }
            let project = self.projects.iter().find(|item| item.project_id == project_id)
                .ok_or_else(|| "Le projet natif n’existe plus dans la bibliothèque.".to_owned())?;
            let expected_title = run.pointer("/inputs/projectTitle").and_then(Value::as_str).unwrap_or_default();
            if project.draft_id.as_deref() != Some(draft_id.as_str()) || project.title != expected_title
                || project.capcut_title.as_deref() != Some(expected_title) {
                return Err("Le reçu ne correspond plus à la liaison persistante et aux titres exacts du projet.".to_owned());
            }
            if script_id == "capcut.frame-animation-inspect"
                && (receipt.pointer("/report/draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                    || receipt.pointer("/report/name").and_then(Value::as_str) != Some(expected_title)) {
                return Err("Le rapport d’inspection ne correspond pas au brouillon et au titre lié.".to_owned());
            }
            if script_id == "capcut.frame-animation-insert" {
                let result = receipt.get("result").ok_or_else(|| "Le reçu d’insertion ne contient aucun résultat.".to_owned())?;
                if receipt.get("status").and_then(Value::as_str) != Some("completed")
                    || result.get("safeCopy").and_then(Value::as_bool) != Some(true)
                    || result.pointer("/audit/originalUnchanged").and_then(Value::as_bool) != Some(true)
                    || result.pointer("/audit/mirrorsInSync").and_then(Value::as_bool) != Some(true) {
                    return Err("La copie CapCut n’a pas passé le contrôle de l’original et des timelines.".to_owned());
                }
                let copy = result.get("copy").ok_or_else(|| "Le résultat ne donne pas le draftId de la copie.".to_owned())?;
                if copy.get("draftId").and_then(Value::as_str).is_none_or(str::is_empty) { return Err("Le draftId de la copie est absent.".to_owned()); }
            }
            let mut artifacts = Vec::new();
            for (index, item) in receipt.get("artifacts").and_then(Value::as_array).into_iter().flatten().enumerate() {
                let storage_ref = item.get("storageRef").and_then(Value::as_str).ok_or_else(|| format!("L’artefact {} ne donne pas de chemin Desktop.", index + 1))?;
                let path = local_desktop_artifact_path(storage_ref)?;
                let bytes = std::fs::read(&path).map_err(|error| format!("Impossible de vérifier {} : {error}", path.display()))?;
                let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
                if actual_sha != item.get("sha256").and_then(Value::as_str).unwrap_or_default()
                    || Some(bytes.len() as u64) != item.get("sizeBytes").and_then(Value::as_u64) {
                    return Err(format!("L’empreinte de l’artefact {} est invalide.", item.get("name").and_then(Value::as_str).unwrap_or("sans nom")));
                }
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("frame-animation-agent-{run_id}-{index}"), project_id: project_id.clone(), tool_id: "frame-animation".to_owned(),
                    kind: item.get("kind").and_then(Value::as_str).unwrap_or("report").to_owned(),
                    name: item.get("name").and_then(Value::as_str).unwrap_or("Résultat Frame Animation").to_owned(),
                    mime_type: item.get("mimeType").and_then(Value::as_str).unwrap_or("application/json").to_owned(),
                    storage_ref: path.display().to_string(), sha256: actual_sha, prompt: None,
                    metadata: item.get("metadata").cloned().unwrap_or_else(|| json!({"agentRunId": run_id})),
                    created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                });
            }
            artifacts.push(ArtifactRecord {
                artifact_id: format!("frame-animation-agent-{run_id}-receipt"), project_id: project_id.clone(), tool_id: "frame-animation".to_owned(),
                kind: "report".to_owned(), name: format!("Reçu complet · {script_id}"), mime_type: "application/json".to_owned(),
                storage_ref: receipt_path.display().to_string(), sha256: receipt_sha, prompt: None,
                metadata: json!({"scriptId": script_id, "agentRunId": run_id}), created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
            });
            Ok((receipt, artifacts, receipt_path))
        })();

        let (receipt, artifacts) = match failure {
            Ok((receipt, artifacts, _receipt_path)) => (receipt, artifacts),
            Err(reason) => { self.record_frame_animation_failure(run, &reason, &project_id, &draft_id, created_at_ms, started_at_ms, completed_at_ms); return; }
        };
        let receipt_status = receipt.get("status").and_then(Value::as_str).unwrap_or("completed");
        let operation_status = if status != "completed" || receipt_status == "failed" { "failed" }
            else if receipt_status == "blocked" { "blocked" } else { "completed" };
        let operation = OperationRecord {
            operation_id: format!("frame-animation-agent-{run_id}"), project_id: project_id.clone(), draft_id: Some(draft_id.clone()), tool_id: "frame-animation".to_owned(),
            status: operation_status.to_owned(), settings: json!({"scriptId": script_id}), inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: receipt.clone(), error: if operation_status == "failed" { receipt.get("error").and_then(Value::as_str).or_else(|| run.get("error").and_then(Value::as_str)).map(str::to_owned) } else { None },
            created_at_ms, started_at_ms, completed_at_ms, duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        let save_result = Database::open().and_then(|mut database| {
            if artifacts.is_empty() { database.save_operation_record(&operation)?; } else { database.save_operation_and_artifacts(&operation, &artifacts)?; }
            Ok((database.list_operations(&project_id)?, database.list_artifacts(&project_id)?))
        });
        match save_result {
            Ok((operations, registered_artifacts)) => {
                self.operations = operations; self.artifacts = registered_artifacts;
                self.frame_animation_error = None;
                if project_id == self.project_id {
                    match script_id {
                        "capcut.frame-animation-inspect" => { self.frame_animation_report = receipt.get("report").cloned(); self.frame_animation_preflight = None; }
                        "capcut.frame-animation-preflight" => self.frame_animation_preflight = Some(receipt.clone()),
                        "capcut.frame-animation-capture" => {
                            self.frame_animation_session = Some(receipt.clone());
                            self.frame_animation_capture_artifacts = receipt.get("artifacts").and_then(Value::as_array).cloned().unwrap_or_default();
                            self.frame_animation_render = None;
                            self.frame_animation_selected_capture = 0;
                            self.frame_animation_preview = None;
                        }
                        "capcut.frame-animation-render" => self.frame_animation_render = Some(receipt.clone()),
                        "capcut.frame-animation-insert" => {
                            self.frame_animation_insert_result = Some(receipt.clone());
                            if let Some(copy) = receipt.pointer("/result/copy") {
                                let mut pending = copy.clone();
                                if let Some(object) = pending.as_object_mut() {
                                    object.insert("sourceDraftId".to_owned(), json!(draft_id)); object.insert("agentRunId".to_owned(), json!(run_id));
                                }
                                self.frame_animation_pending_copy = Some(pending);
                            }
                        }
                        _ => {}
                    }
                    self.frame_animation_notice = Some(if operation_status == "blocked" { "Précontrôle enregistré; des gardes bloquent cette action.".to_owned() }
                        else if operation_status == "failed" { "L’opération Frame Animation a échoué; consulte son message et ses journaux.".to_owned() }
                        else { "Résultat, fichiers et empreintes enregistrés dans le centre d’opérations Desktop.".to_owned() });
                    if operation_status == "failed" { self.frame_animation_error = operation.error.clone(); }
                }
                self.refresh_operations();
            }
            Err(error) => self.record_frame_animation_failure(run, &format!("Le résultat existe, mais son enregistrement atomique dans SQLite a échoué : {error}"), &project_id, &draft_id, created_at_ms, started_at_ms, completed_at_ms),
        }
    }

    fn record_frame_animation_failure(&mut self, run: &Value, reason: &str, project_id: &str, draft_id: &str, created_at_ms: i64, started_at_ms: Option<i64>, completed_at_ms: Option<i64>) {
        self.frame_animation_error = Some(reason.to_owned());
        if project_id.is_empty() || project_id == "desktop-global" { return; }
        let operation = OperationRecord {
            operation_id: format!("frame-animation-agent-{}", run.get("runId").and_then(Value::as_str).unwrap_or("unknown")),
            project_id: project_id.to_owned(), draft_id: (!draft_id.is_empty()).then(|| draft_id.to_owned()), tool_id: "frame-animation".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") { "cancelled" } else { "failed" }.to_owned(),
            settings: json!({"scriptId": run.get("scriptId")}), inputs: run.get("inputs").cloned().unwrap_or(Value::Null), outputs: Value::Null,
            error: Some(reason.to_owned()), created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => self.refresh_operations(),
            Err(error) => self.frame_animation_error = Some(format!("{reason} · échec aussi de l’enregistrement dans SQLite : {error}")),
        }
    }

    fn link_frame_animation_copy(&mut self) {
        let Some(copy) = self.frame_animation_pending_copy.clone() else { return };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id).cloned() else {
            self.frame_animation_error = Some("Le projet Desktop actif est absent.".to_owned()); return;
        };
        let previous_draft = copy.get("sourceDraftId").and_then(Value::as_str).unwrap_or_default();
        let new_draft = copy.get("draftId").and_then(Value::as_str).unwrap_or_default();
        if previous_draft != self.draft_id || new_draft.is_empty() || copy.get("name").and_then(Value::as_str) != Some(project.title.as_str())
            || project.capcut_title.as_deref() != Some(project.title.as_str()) {
            self.frame_animation_error = Some("La copie ne peut remplacer la liaison : draftId source, draftId copie et titre Studio/CapCut doivent passer les contrôles exacts.".to_owned()); return;
        }
        let run_id = copy.get("agentRunId").and_then(Value::as_str).unwrap_or("copy");
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let decision = OperationRecord {
            operation_id: format!("frame-animation-link-{run_id}"), project_id: self.project_id.clone(), draft_id: Some(new_draft.to_owned()),
            tool_id: "frame-animation".to_owned(), status: "completed".to_owned(),
            settings: json!({"decision": "replace-capcut-link", "explicitDesktopConfirmation": true}),
            inputs: json!({"previousDraftId": previous_draft, "newDraftId": new_draft, "exactTitle": project.title, "agentRunId": run_id}),
            outputs: json!({"copy": copy}), error: None, created_at_ms: now_ms, started_at_ms: Some(now_ms), completed_at_ms: Some(now_ms), duration_ms: Some(0),
        };
        match Database::open().and_then(|mut database| database.replace_capcut_link_with_decision(&self.project_id, previous_draft, new_draft, &project.title, &decision))
            .and_then(|()| Database::open().and_then(|database| Ok((database.list_projects()?, database.list_operations(&self.project_id)?, database.list_artifacts(&self.project_id)?)))) {
            Ok((projects, operations, artifacts)) => {
                self.projects = projects; self.operations = operations; self.artifacts = artifacts; self.draft_id = new_draft.to_owned();
                self.frame_animation_pending_copy = None; self.frame_animation_notice = Some("La liaison et la décision humaine ont été enregistrées ensemble.".to_owned()); self.frame_animation_error = None;
            }
            Err(error) => self.frame_animation_error = Some(format!("La liaison n’a pas été modifiée : {error}")),
        }
    }

    fn compilation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_compilation_inputs();
        ui.heading("Compilation rapide");
        ui.label("Sélection explicite des plans, modèle réglable et création contrôlée d’une copie CapCut.");
        ui.group(|ui| {
            let project = self.projects.iter().find(|project| project.project_id == self.project_id);
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { &self.project_id }));
            ui.label(format!("draftId lié : {}", project.and_then(|item| item.draft_id.as_deref()).unwrap_or("aucune liaison")));
            if let Some(project) = project {
                ui.label(format!("Titre Studio : {} · titre CapCut : {}", project.title, project.capcut_title.as_deref().unwrap_or("—")));
            }
            if project.is_none() { ui.colored_label(egui::Color32::YELLOW, "Choisis un projet natif lié au brouillon CapCut exact."); }
            if let Some(project) = project {
                if project.draft_id.is_none() || project.capcut_title.as_deref() != Some(project.title.as_str()) {
                    ui.colored_label(egui::Color32::LIGHT_RED, "La compilation reste bloquée tant que la liaison un-à-un ou les titres exacts ne sont pas valides.");
                }
            }
        });

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Inspecter le draft et ses médias").clicked() { self.start_compilation_action("inspect"); }
            if ui.add_enabled(self.compilation_report.is_some(), egui::Button::new("Actualiser l’inspection")).clicked() { self.start_compilation_action("inspect"); }
        });

        if let Some(report) = self.compilation_report.clone() {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Inventaire CapCut · lecture seule").strong());
                ui.label(format!("{} · {} · {:.2} s · {} fps · {}×{}",
                    report.get("name").and_then(Value::as_str).unwrap_or("Projet CapCut"),
                    report.get("draftId").and_then(Value::as_str).unwrap_or("draftId absent"),
                    report.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
                    report.get("fps").and_then(Value::as_f64).unwrap_or(30.0),
                    report.get("width").and_then(Value::as_u64).unwrap_or(0), report.get("height").and_then(Value::as_u64).unwrap_or(0)));
                let media: Vec<Value> = report.get("media").and_then(Value::as_array).cloned().unwrap_or_default();
                let available_count = media.iter().filter(|item| {
                    item.get("available").and_then(Value::as_bool) == Some(true)
                        && item.get("readable").and_then(Value::as_bool) == Some(true)
                        && item.get("occurrences").and_then(Value::as_array).is_some_and(|occurrences| occurrences.iter().any(|occurrence| {
                            occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                                && occurrence.get("sourceDuration").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                        }))
                }).count();
                ui.label(format!("{available_count} vidéo(s) lisible(s) avec portions visibles · la sélection est explicite."));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.compilation_selected_ids = media.iter().filter(|item| {
                            item.get("available").and_then(Value::as_bool) == Some(true)
                                && item.get("readable").and_then(Value::as_bool) == Some(true)
                                && item.get("occurrences").and_then(Value::as_array).is_some_and(|occurrences| occurrences.iter().any(|occurrence| {
                                    occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                                        && occurrence.get("sourceDuration").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                                }))
                        }).filter_map(|item| item.get("mediaId").and_then(Value::as_str).map(str::to_owned)).collect();
                        self.compilation_preflight = None;
                    }
                    if ui.button("Vider la sélection").clicked() { self.compilation_selected_ids.clear(); self.compilation_preflight = None; }
                });
                egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                    for item in &media {
                        let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else { continue };
                        let id = media_id.to_owned();
                        let usable = item.get("available").and_then(Value::as_bool) == Some(true)
                            && item.get("readable").and_then(Value::as_bool) == Some(true)
                            && item.get("occurrences").and_then(Value::as_array).is_some_and(|occurrences| occurrences.iter().any(|occurrence| {
                                occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                                    && occurrence.get("sourceDuration").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                            }));
                        let mut selected = self.compilation_selected_ids.contains(&id);
                        let label = format!("{} · {:.2} s · {} portion(s) · {}×{}",
                            item.get("name").and_then(Value::as_str).unwrap_or("Média sans nom"),
                            item.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
                            item.get("occurrenceCount").and_then(Value::as_u64).unwrap_or(0),
                            item.get("width").and_then(Value::as_u64).unwrap_or(0), item.get("height").and_then(Value::as_u64).unwrap_or(0));
                        ui.horizontal(|ui| {
                            let response = ui.add_enabled(usable, egui::Checkbox::new(&mut selected, label));
                            if !usable { response.on_hover_text("Cette source n’est pas lisible ou ne possède aucune portion visible."); }
                            if selected != self.compilation_selected_ids.contains(&id) {
                                if selected { self.compilation_selected_ids.push(id.clone()); }
                                else { self.compilation_selected_ids.retain(|value| value != &id); }
                                self.compilation_preflight = None;
                            }
                            if let Some(index) = self.compilation_selected_ids.iter().position(|value| value == &id) {
                                if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() { self.compilation_selected_ids.swap(index, index - 1); self.compilation_preflight = None; }
                                if ui.add_enabled(index + 1 < self.compilation_selected_ids.len(), egui::Button::new("↓")).clicked() { self.compilation_selected_ids.swap(index, index + 1); self.compilation_preflight = None; }
                            }
                        });
                    }
                });
                ui.small(format!("Ordre de sortie : {}", self.compilation_selected_ids.iter().enumerate().map(|(index, id)| {
                    let name = media.iter().find(|item| item.get("mediaId").and_then(Value::as_str) == Some(id.as_str())).and_then(|item| item.get("name")).and_then(Value::as_str).unwrap_or(id);
                    format!("{}. {name}", index + 1)
                }).collect::<Vec<_>>().join(" → ")));
            });

            ui.add_space(8.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("Modèle de montage").strong());
                ui.horizontal_wrapped(|ui| {
                    for template in self.compilation_templates.clone() {
                        let id = template.get("id").and_then(Value::as_str).unwrap_or("custom");
                        let name = template.get("name").and_then(Value::as_str).unwrap_or("Modèle");
                        let selected = self.compilation_template.get("id").and_then(Value::as_str) == Some(id);
                        if ui.selectable_label(selected, name).clicked() {
                            self.compilation_template = template;
                            self.compilation_preflight = None;
                        }
                    }
                });
                let mut template_name = self.compilation_template.get("name").and_then(Value::as_str).unwrap_or("Mon modèle").to_owned();
                let mut clip_seconds = self.compilation_template.get("clipSeconds").and_then(Value::as_f64).unwrap_or(1.5);
                let mut rhythm = self.compilation_template.get("rhythm").and_then(Value::as_str).unwrap_or("steady").to_owned();
                let mut transition = self.compilation_template.get("transition").and_then(Value::as_str).unwrap_or("cut").to_owned();
                let mut template_changed = false;
                ui.horizontal(|ui| {
                    ui.label("Nom");
                    template_changed |= ui.text_edit_singleline(&mut template_name).changed();
                    ui.label("Durée par plan");
                    template_changed |= ui.add(egui::DragValue::new(&mut clip_seconds).range(0.6..=4.0).speed(0.05).suffix(" s")).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Rythme");
                    egui::ComboBox::from_id_salt("compilation-rhythm").selected_text(match rhythm.as_str() { "alternating" => "Alterné", "build" => "Progressif", _ => "Régulier" }).show_ui(ui, |ui| {
                        template_changed |= ui.selectable_value(&mut rhythm, "steady".to_owned(), "Régulier").changed();
                        template_changed |= ui.selectable_value(&mut rhythm, "alternating".to_owned(), "Alterné").changed();
                        template_changed |= ui.selectable_value(&mut rhythm, "build".to_owned(), "Progressif").changed();
                    });
                    ui.label("Transition");
                    egui::ComboBox::from_id_salt("compilation-transition").selected_text(match transition.as_str() { "flash" => "Flash", "border" => "Contour", _ => "Coupe" }).show_ui(ui, |ui| {
                        template_changed |= ui.selectable_value(&mut transition, "cut".to_owned(), "Coupe").changed();
                        template_changed |= ui.selectable_value(&mut transition, "flash".to_owned(), "Flash").changed();
                        template_changed |= ui.selectable_value(&mut transition, "border".to_owned(), "Contour").changed();
                    });
                });
                if template_changed {
                    if let Some(object) = self.compilation_template.as_object_mut() {
                        object.insert("name".to_owned(), json!(template_name));
                        object.insert("clipSeconds".to_owned(), json!(clip_seconds.clamp(0.6, 4.0)));
                        object.insert("rhythm".to_owned(), json!(rhythm));
                        object.insert("transition".to_owned(), json!(transition));
                    }
                    self.compilation_preflight = None;
                }
                let mut save_template = false;
                if ui.button("Enregistrer mon modèle").clicked() { save_template = true; }
                if save_template {
                    let mut saved = self.compilation_template.clone();
                    if let Some(object) = saved.as_object_mut() {
                        object.insert("id".to_owned(), json!("my-compilation"));
                        object.insert("kind".to_owned(), json!("custom"));
                        object.insert("name".to_owned(), json!(template_name.trim()));
                    }
                    match serde_json::to_string(&saved).map_err(|error| error.to_string())
                        .and_then(|raw| Database::open().and_then(|mut database| database.set_setting_text("compilation_custom_template", &raw))) {
                        Ok(()) => {
                            self.compilation_template = saved.clone();
                            self.compilation_templates.retain(|item| item.get("id").and_then(Value::as_str) != Some("my-compilation"));
                            self.compilation_templates.insert(0, saved);
                            self.compilation_notice = Some("Modèle personnalisé enregistré sur cet ordinateur.".to_owned());
                            self.compilation_error = None;
                        }
                        Err(error) => self.compilation_error = Some(format!("Le modèle n’a pas été enregistré : {error}")),
                    }
                }
            });

            ui.add_space(8.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("Sortie").strong());
                ui.horizontal(|ui| {
                    ui.label("Durée");
                    egui::ComboBox::from_id_salt("compilation-duration").selected_text(format!("{} secondes", self.compilation_duration)).show_ui(ui, |ui| {
                        for duration in [15_u32, 30, 45, 60] {
                            if ui.selectable_value(&mut self.compilation_duration, duration, format!("{duration} secondes")).changed() { self.compilation_preflight = None; }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label("Nom exact de la copie CapCut");
                    if ui.text_edit_singleline(&mut self.compilation_output_title).changed() { self.compilation_preflight = None; }
                });
                ui.small("La compilation est ajoutée après les pistes existantes dans une nouvelle copie. La liaison du projet actif ne change pas automatiquement.");
            });

            let selection_ready = !self.compilation_selected_ids.is_empty() && !self.compilation_output_title.trim().is_empty();
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(selection_ready, egui::Button::new("Précontrôler sélection, CapCut et ressources")).clicked() {
                    self.start_compilation_action("preflight");
                }
                if ui.add_enabled(self.compilation_preflight_matches_current(), egui::Button::new("Créer la copie CapCut")).clicked() {
                    self.start_compilation_action("run");
                }
                if ui.button("Afficher les opérations du projet →").clicked() {
                    self.operations_search = "compilation".to_owned();
                    self.screen = Screen::History;
                    self.refresh_operations();
                }
            });
            if let Some(preflight) = &self.compilation_preflight {
                ui.group(|ui| {
                    ui.label(format!("Précontrôle : {} · sélection {} · segments {} · cible {:.1} s",
                        preflight.get("status").and_then(Value::as_str).unwrap_or("—"),
                        preflight.get("selectedMedia").and_then(Value::as_array).map_or(0, Vec::len),
                        preflight.get("segments").and_then(Value::as_array).map_or(0, Vec::len),
                        preflight.get("timelineDuration").and_then(Value::as_f64).unwrap_or(0.0)));
                    if let Some(blockers) = preflight.get("blockers").and_then(Value::as_array) {
                        for blocker in blockers.iter().filter_map(Value::as_str) { ui.colored_label(egui::Color32::YELLOW, blocker); }
                    }
                    if let Some(resources) = preflight.get("resources") { ui.small(format!("Ressources et disques : {}", serde_json::to_string(resources).unwrap_or_default())); }
                    if ui.button("Copier le rapport de précontrôle").clicked() { ui.ctx().copy_text(serde_json::to_string_pretty(preflight).unwrap_or_default()); }
                });
            }
        }

        if let Some(error) = &self.compilation_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.compilation_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if let Some(job) = self.compilation_job.clone() {
            let job_status = job.get("status").and_then(Value::as_str).unwrap_or("inconnu");
            ui.group(|ui| {
                ui.label(egui::RichText::new("Job Compilation durable").strong());
                ui.label(format!("{} · {} · {}", job.get("jobId").and_then(Value::as_str).unwrap_or("—"), job_status,
                    job.get("phase").and_then(Value::as_str).unwrap_or("—")));
                let progress = job.get("progress").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                ui.add(egui::ProgressBar::new(progress).show_percentage());
                if let Some(error) = job.get("error").and_then(Value::as_str).filter(|value| !value.is_empty()) {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
                if matches!(job_status, "queued" | "running" | "Annulation demandée") {
                    ui.small("L’état est relu depuis le stockage Desktop pendant l’exécution; Annuler reste disponible dans le panneau du script agent.");
                }
            });
        }
        if let Some(copy) = self.compilation_pending_copy.clone() {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Copie CapCut prête · décision de liaison explicite").strong());
                ui.label(format!("{} · draftId {}", copy.get("name").and_then(Value::as_str).unwrap_or("Copie"), copy.get("draftId").and_then(Value::as_str).unwrap_or("—")));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copier draftId de la copie").clicked() {
                        ui.ctx().copy_text(copy.get("draftId").and_then(Value::as_str).unwrap_or_default().to_owned());
                    }
                    if let Some(path) = copy.get("projectPath").and_then(Value::as_str) {
                        if ui.button("Ouvrir le dossier CapCut de la copie").clicked() { self.reveal_desktop_path(&PathBuf::from(path), false); }
                    }
                });
            });
        }

        ui.add_space(10.0);
        let compilation_ops: Vec<OperationRecord> = self.operations.iter().filter(|operation| operation.tool_id == "compilation").cloned().collect();
        if !compilation_ops.is_empty() {
            ui.collapsing("Historique Compilation", |ui| {
                for operation in compilation_ops.iter().take(12) {
                    ui.group(|ui| {
                        ui.label(format!("{} · {} · {}", operation.status, operation.operation_id, operation.created_at_ms));
                        if let Some(error) = &operation.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                        if let Some(copy) = operation.outputs.get("copy") {
                            ui.label(format!("Copie {} · draftId {}", copy.get("name").and_then(Value::as_str).unwrap_or("—"), copy.get("draftId").and_then(Value::as_str).unwrap_or("—")));
                        }
                    });
                }
            });
        }
        let compilation_artifacts: Vec<ArtifactRecord> = self.artifacts.iter().filter(|artifact| artifact.tool_id == "compilation").cloned().collect();
        if !compilation_artifacts.is_empty() {
            ui.collapsing("Rapports et reçus", |ui| {
                for artifact in &compilation_artifacts {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} · {}", artifact.name, artifact.sha256));
                        if ui.button("Ouvrir").clicked() { self.reveal_desktop_path(&PathBuf::from(&artifact.storage_ref), true); }
                        if ui.button("Copier le contenu").clicked() {
                            match std::fs::read_to_string(&artifact.storage_ref) {
                                Ok(content) => ui.ctx().copy_text(content),
                                Err(error) => self.compilation_error = Some(format!("Lecture du rapport impossible : {error}")),
                            }
                        }
                        if ui.button("Enregistrer une copie…").clicked() {
                            match std::fs::read_to_string(&artifact.storage_ref) {
                                Ok(content) => self.export_dossier_copy(&artifact.name, &content),
                                Err(error) => self.compilation_error = Some(format!("Lecture du rapport impossible : {error}")),
                            }
                        }
                    });
                }
            });
        }
        if !self.module_action_id.is_empty() && crate::tool_catalog::available_script_ids("compilation").contains(&self.module_action_id.as_str()) {
            ui.add_space(8.0);
            self.render_module_action_form(ui, "compilation");
        }
    }

    fn refresh_hyperframes_progress(&mut self, ctx: &egui::Context) {
        let Some(run) = self.script_run.as_ref() else { return };
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if run.get("scriptId").and_then(Value::as_str) != Some("hyperframes.render")
            || !matches!(status, "queued" | "running")
            || !run_id.starts_with("agent-run-") || project_id != self.project_id { return; }
        if Instant::now() < self.hyperframes_progress_poll_at { return; }
        self.hyperframes_progress_poll_at = Instant::now() + Duration::from_millis(400);
        ctx.request_repaint_after(Duration::from_millis(400));
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return };
        let desktop_root = local_app_data.join("TrackContent").join("Desktop");
        let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
        let progress_path = desktop_root.join("agent-progress").join("hyperframes").join(format!("{}-{run_id}.json", &project_hash[..24]));
        let Ok(file_info) = std::fs::symlink_metadata(&progress_path) else { return };
        if !file_info.is_file() || file_info.file_type().is_symlink() || file_info.len() > 16 * 1024 { return; }
        let (Ok(root), Ok(file)) = (desktop_root.canonicalize(), progress_path.canonicalize()) else { return };
        if !file.starts_with(root) { return; }
        let Ok(contents) = std::fs::read_to_string(file) else { return };
        let Ok(value) = serde_json::from_str::<Value>(&contents) else { return };
        if value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
            && value.get("toolId").and_then(Value::as_str) == Some("hyperframes")
            && value.get("projectId").and_then(Value::as_str) == Some(project_id)
            && value.get("runId").and_then(Value::as_str) == Some(run_id) {
            self.hyperframes_progress = Some(value);
        }
    }

    fn hyperframes_module_screen(&mut self, ui: &mut egui::Ui) {
        self.refresh_hyperframes_progress(ui.ctx());
        ui.heading("HyperFrames");
        ui.label("Composition verticale livrée avec Desktop · rendu HTML local · aucun téléchargement au lancement.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte actif").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun projet" } else { self.project_id.as_str() }));
            if let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) {
                ui.label(format!("{} · révision {} · source {}", project.title, project.current_revision, project.source));
            }
            if ui.button("Changer de projet…").clicked() { self.screen = Screen::Projects; }
        });
        if self.project_id.trim().is_empty() {
            ui.colored_label(egui::Color32::YELLOW, "Choisis un projet Desktop avant le précontrôle HyperFrames.");
        }
        let mut quality = self.script_inputs.get("quality").cloned().unwrap_or_else(|| "preview".to_owned());
        ui.horizontal(|ui| {
            ui.label("Qualité");
            egui::ComboBox::from_id_salt("native-hyperframes-quality")
                .selected_text(if quality == "final" { "Standard" } else { "Aperçu rapide" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut quality, "preview".to_owned(), "Aperçu rapide");
                    ui.selectable_value(&mut quality, "final".to_owned(), "Standard");
                });
            ui.label("Composition de référence · 10 s · 1080 × 1920 · 30 fps");
        });
        let quality_changed = self.script_inputs.get("quality").is_some_and(|value| value != &quality);
        if quality_changed {
            self.script_inputs.insert("quality".to_owned(), quality.clone());
            self.script_plan = None;
            self.script_write_confirmed = false;
        }
        if self.module_action_id.starts_with("hyperframes.") {
            let project_changed = self.script_inputs.get("projectId").is_some_and(|value| value != &self.project_id);
            self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
            self.script_inputs.insert("quality".to_owned(), quality.clone());
            if project_changed { self.script_plan = None; self.script_write_confirmed = false; }
        }

        if let Some(run) = self.script_run.as_ref().filter(|run| run.get("scriptId").and_then(Value::as_str).is_some_and(|id| id.starts_with("hyperframes."))) {
            let status = run.get("status").and_then(Value::as_str).unwrap_or("inconnu");
            let script = run.get("scriptId").and_then(Value::as_str).unwrap_or("HyperFrames");
            ui.group(|ui| {
                ui.label(egui::RichText::new("Dernière exécution").strong());
                ui.label(format!("{script} · {status} · projet {}", run.get("projectId").and_then(Value::as_str).unwrap_or("—")));
                if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                if script == "hyperframes.render" && matches!(status, "queued" | "running") {
                    if let Some(progress) = self.hyperframes_progress.as_ref().filter(|progress| progress.get("runId").and_then(Value::as_str) == run.get("runId").and_then(Value::as_str)) {
                        let fraction = progress.get("progress").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                        ui.add(egui::ProgressBar::new(fraction).show_percentage());
                        ui.small(progress.get("phase").and_then(Value::as_str).unwrap_or("Rendu en cours…"));
                    } else { ui.small("Préparation du rendu HyperFrames…"); }
                }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    if let Some(last) = logs.last().and_then(|entry| entry.get("message")).and_then(Value::as_str) {
                        ui.small(last.chars().take(240).collect::<String>());
                    }
                }
            });
        }
        if let Some(notice) = &self.hyperframes_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if let Some(error) = &self.hyperframes_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        self.render_module_action_shortcuts(ui, "hyperframes");
        let action = if self.module_action_id == "hyperframes.render" { "hyperframes.render" } else { "hyperframes.preflight" };
        let agent_request = json!({
            "schema_version": 1,
            "script_id": action,
            "project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() },
            "inputs": { "projectId": self.project_id, "quality": quality },
        });
        let agent_request_text = serde_json::to_string_pretty(&agent_request).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!self.project_id.is_empty(), egui::Button::new("Copier la requête agent v1")).clicked() {
                ui.ctx().copy_text(agent_request_text.clone());
            }
            ui.small("Le rendu conserve l’approbation humaine et ne peut pas être autorisé par cette requête CLI.");
        });

        let current_artifacts: Vec<ArtifactRecord> = self.artifacts.iter()
            .filter(|artifact| artifact.project_id == self.project_id && artifact.tool_id == "hyperframes")
            .cloned().collect();
        ui.add_space(10.0);
        ui.heading("Résultats récupérables");
        if current_artifacts.is_empty() {
            ui.label("Aucun rendu enregistré pour ce projet.");
        } else {
            for artifact in current_artifacts {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&artifact.name);
                        ui.small(format!("{} · {}", artifact.kind, artifact.mime_type));
                        if ui.button("Ouvrir le fichier").clicked() { self.reveal_desktop_path(std::path::Path::new(&artifact.storage_ref), false); }
                        if ui.button("Afficher le dossier").clicked() { self.reveal_desktop_path(std::path::Path::new(&artifact.storage_ref), true); }
                        if ui.button("Copier le chemin").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                    });
                    ui.small(format!("SHA-256 {}", artifact.sha256));
                    if artifact.mime_type == "application/json" {
                        if let Ok(contents) = std::fs::read_to_string(&artifact.storage_ref) {
                            if ui.button(format!("Copier le rapport · {} caractères", contents.len())).clicked() { ui.ctx().copy_text(contents.clone()); }
                        }
                    }
                });
            }
        }
        let recent: Vec<OperationRecord> = self.operations.iter().filter(|operation| operation.project_id == self.project_id && operation.tool_id == "hyperframes").take(6).cloned().collect();
        if !recent.is_empty() {
            ui.add_space(8.0);
            ui.heading("Historique du projet");
            for operation in recent {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {} · {} ms", operation.status, operation.operation_id, operation.duration_ms.unwrap_or_default()));
                    if let Some(error) = operation.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                });
            }
        }
    }

    fn request_vectorize_sources(&mut self) {
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id).cloned() else {
            self.vectorize_error = Some("Choisis un projet Desktop avant d’inspecter ses images CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project.draft_id.as_deref().filter(|draft_id| !draft_id.trim().is_empty()) else {
            self.vectorize_error = Some("Ce projet n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str()) || self.draft_id != draft_id {
            self.vectorize_error = Some("Inspection bloquée : le titre Studio et CapCut doit être identique et le draftId doit être celui de la liaison persistante.".to_owned());
            return;
        }
        let Some(bridge) = &self.script_bridge else {
            self.vectorize_error = Some("Le moteur local du registre et des adaptateurs n’est pas disponible.".to_owned());
            return;
        };
        self.vectorize_sources_report = None;
        self.vectorize_selected_media_id.clear();
        self.vectorize_preview = None;
        self.vectorize_error = None;
        self.vectorize_notice = None;
        self.vectorize_loading = true;
        self.vectorize_request_started_at = Some(Instant::now());
        if let Err(error) = bridge.send(json!({
            "id": "vectorize.sources",
            "command": "vectorize.sources",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            self.vectorize_loading = false;
            self.vectorize_request_started_at = None;
            self.vectorize_error = Some(error);
        }
    }

    fn record_vectorize_sources_operation(&mut self, report: &Value, duration_ms: i64) {
        let Some(project_id) = report.get("projectId").and_then(Value::as_str) else { return; };
        let draft_id = report.get("draftId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let images = report.get("images").and_then(Value::as_array).into_iter().flatten()
            .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
            .map(|image| json!({
                "mediaId": image.get("mediaId"),
                "fileName": image.get("fileName"),
                "width": image.get("width"),
                "height": image.get("height"),
                "available": image.get("available"),
            }))
            .collect::<Vec<_>>();
        let fallback_now_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let completed_at_ms = report.get("checkedAt").and_then(parse_run_timestamp_ms).unwrap_or(fallback_now_ms);
        let operation = OperationRecord {
            operation_id: format!("vectorize-sources-{}", uuid::Uuid::new_v4()),
            project_id: project_id.to_owned(), draft_id: Some(draft_id.clone()), tool_id: "vectorize".to_owned(),
            status: "completed".to_owned(), settings: json!({"action": "list-capcut-images"}),
            inputs: json!({"draftId": draft_id, "projectTitle": report.get("projectTitle")}),
            outputs: json!({
                "schemaVersion": 1,
                "fingerprint": report.get("fingerprint"),
                "checkedAt": report.get("checkedAt"),
                "photoCount": images.len(),
                "availablePhotoCount": images.iter().filter(|image| image.get("available").and_then(Value::as_bool) == Some(true)).count(),
                "images": images,
            }),
            error: None, created_at_ms: completed_at_ms, started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
            completed_at_ms: Some(completed_at_ms), duration_ms: Some(duration_ms.max(0)),
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_record(&operation)?;
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        }) {
            Ok((operations, artifacts)) => {
                self.operations = operations;
                self.artifacts = artifacts;
            }
            Err(error) => self.vectorize_error = Some(format!("Images inspectées, mais l’opération n’a pas été inscrite dans Opérations et résultats : {error}")),
        }
    }

    fn process_vectorize_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !matches!(script_id, "vectorize.preflight" | "vectorize.run" | "vectorize.export") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || !self.vectorize_registered_runs.insert(run_id.to_owned()) { return; }
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let draft_id = inputs.get("draftId").and_then(Value::as_str).unwrap_or_default().to_owned();
        let project_title = inputs.get("projectTitle").and_then(Value::as_str).unwrap_or_default();
        let expected_revision = inputs.get("expectedRevision").and_then(Value::as_str).and_then(|value| value.parse::<i64>().ok());
        let profile = inputs.get("profile").and_then(Value::as_str).unwrap_or_default();
        let source_media_id = inputs.get("sourceMediaId").and_then(Value::as_str).unwrap_or_default();
        let prompt = inputs.get("prompt").and_then(Value::as_str).unwrap_or_default();
        let active = self.projects.iter().find(|project| project.project_id == project_id);
        let link_matches = active.is_some_and(|project| project.draft_id.as_deref() == Some(draft_id.as_str())
            && project.title == project_title && project.capcut_title.as_deref() == Some(project.title.as_str())
            && Some(project.current_revision) == expected_revision);
        let receipt = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| entry.get("message").and_then(Value::as_str).and_then(|line| serde_json::from_str::<Value>(line).ok()))
            .and_then(|value| {
                if value.get("format").and_then(Value::as_str) != Some("track-content-vectorize-result-pointer-v1") { return Some(value); }
                if value.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || value.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || value.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str()) { return None; }
                let path = local_desktop_artifact_path(value.get("receiptPath").and_then(Value::as_str)?).ok()?;
                let bytes = std::fs::read(path).ok()?;
                if bytes.len() > 64 * 1024 { return None; }
                serde_json::from_slice::<Value>(&bytes).ok()
            });
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let mut operation_status = if status == "completed" { "completed" } else { "failed" };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let mut artifacts = Vec::new();

        if status == "completed" && !link_matches {
            operation_status = "failed";
            operation_error = Some("Le projet actif ou sa liaison CapCut a changé pendant Vectorize; résultat rejeté.".to_owned());
        }
        if status == "completed" && receipt.is_none() {
            operation_status = "failed";
            operation_error = Some("La commande Vectorize s’est terminée sans reçu JSON vérifiable.".to_owned());
        }
        if let Some(receipt) = receipt.as_ref().filter(|_| status == "completed" && operation_status != "failed") {
            if script_id == "vectorize.preflight" {
                let expected_prompt_hash = format!("{:x}", Sha256::digest(prompt.as_bytes()));
                let valid = receipt.get("format").and_then(Value::as_str) == Some("track-content-vectorize-preflight-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                    && receipt.get("projectTitle").and_then(Value::as_str) == Some(project_title)
                    && receipt.get("expectedRevision").and_then(Value::as_i64) == expected_revision
                    && receipt.get("sourceMediaId").and_then(Value::as_str) == Some(source_media_id)
                    && receipt.get("profile").and_then(Value::as_str) == Some(profile)
                    && receipt.get("promptSha256").and_then(Value::as_str) == Some(expected_prompt_hash.as_str());
                if !valid {
                    operation_status = "failed";
                    operation_error = Some("Le préflight Vectorize ne correspond pas aux paramètres Desktop affichés.".to_owned());
                }
            } else if script_id == "vectorize.run" {
                let expected_prompt_hash = format!("{:x}", Sha256::digest(prompt.as_bytes()));
                let job_id = receipt.get("jobId").and_then(Value::as_str).unwrap_or_default();
                let source_name = match receipt.get("sourceMimeType").and_then(Value::as_str) {
                    Some("image/jpeg") => "source.jpg",
                    Some("image/webp") => "source.webp",
                    _ => "source.png",
                };
                let expected_names: BTreeSet<String> = [source_name, "traced.svg", "cleaned.svg", "optimized.svg", "output.mp4", "report.json"]
                    .into_iter().map(str::to_owned).chain((1..=9).map(|index| format!("pose-{index}.png"))).collect();
                let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()));
        let expected_directory = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
                    .map(|root| root.join("TrackContent").join("Desktop").join("artifacts").join("vectorize").join(&project_key[..24]).join(job_id));
        let expected_directory = expected_directory.as_ref().and_then(|path| path.canonicalize().ok());
        let receipt_directory = receipt.get("resultDirectory").and_then(Value::as_str)
            .and_then(|path| PathBuf::from(path).canonicalize().ok());
        let result_directory_matches = expected_directory.is_some() && expected_directory == receipt_directory;
                let mut seen = BTreeSet::new();
                let output_items = receipt.get("artifacts").and_then(Value::as_array);
                let identity_valid = receipt.get("format").and_then(Value::as_str) == Some("track-content-vectorize-result-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("status").and_then(Value::as_str) == Some("completed")
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                    && receipt.get("projectTitle").and_then(Value::as_str) == Some(project_title)
                    && receipt.get("expectedRevision").and_then(Value::as_i64) == expected_revision
                    && receipt.get("sourceMediaId").and_then(Value::as_str) == Some(source_media_id)
                    && matches!(receipt.get("sourceMimeType").and_then(Value::as_str), Some("image/png" | "image/jpeg" | "image/webp"))
                    && receipt.get("profile").and_then(Value::as_str) == Some(profile)
                    && receipt.get("prompt").and_then(Value::as_str) == Some(prompt)
                    && receipt.get("promptSha256").and_then(Value::as_str) == Some(expected_prompt_hash.as_str())
                    && job_id.len() == 36 && job_id.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
                    && receipt.get("sourceSha256").and_then(Value::as_str).is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
                    && result_directory_matches;
                if !identity_valid || output_items.is_none_or(|items| items.len() != expected_names.len()) {
                    operation_status = "failed";
                    operation_error = Some("Le reçu Vectorize est incomplet ou n’est pas rattaché au projet, au brouillon, au profil et au prompt actifs.".to_owned());
                } else if let (Some(items), Some(expected_directory)) = (output_items, expected_directory.as_ref()) {
                    for (index, item) in items.iter().enumerate() {
                        if operation_status == "failed" { break; }
                        let storage_ref = item.get("storageRef").and_then(Value::as_str).unwrap_or_default();
                        let name = item.get("name").and_then(Value::as_str).unwrap_or_default();
                        let artifact_path = match local_desktop_artifact_path(storage_ref) {
                            Ok(path) => path,
                            Err(error) => { operation_error = Some(error); operation_status = "failed"; break; }
                        };
                        let expected_kind = if name.ends_with(".mp4") { "video" } else if name.ends_with(".svg") { "vector" } else if [".png", ".jpg", ".webp"].iter().any(|extension| name.ends_with(extension)) { "image" } else { "report" };
                        let expected_mime = if name.ends_with(".mp4") { "video/mp4" } else if name.ends_with(".svg") { "image/svg+xml" } else if name.ends_with(".jpg") { "image/jpeg" } else if name.ends_with(".webp") { "image/webp" } else if name.ends_with(".png") { "image/png" } else { "application/json" };
                        if !expected_names.contains(name) || !seen.insert(name.to_owned()) || artifact_path.parent() != Some(expected_directory.as_path())
                            || artifact_path.file_name().and_then(|value| value.to_str()) != Some(name)
                            || item.get("kind").and_then(Value::as_str) != Some(expected_kind)
                            || item.get("mimeType").and_then(Value::as_str) != Some(expected_mime)
                        {
                            operation_error = Some(format!("L’artefact Vectorize {} est hors du dossier attendu ou possède un type inattendu.", index + 1));
                            operation_status = "failed"; break;
                        }
                        let bytes = match std::fs::read(&artifact_path) {
                            Ok(bytes) => bytes,
                            Err(error) => { operation_error = Some(format!("Impossible de lire la sortie Vectorize {} : {error}", index + 1)); operation_status = "failed"; break; }
                        };
                        let actual_sha = format!("{:x}", Sha256::digest(&bytes));
                        if item.get("sizeBytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
                            || item.get("sha256").and_then(Value::as_str) != Some(actual_sha.as_str())
                            || (name.starts_with("source.") && receipt.get("sourceSha256").and_then(Value::as_str) != Some(actual_sha.as_str()))
                        {
                            operation_error = Some(format!("La taille ou l’empreinte de l’artefact Vectorize {} ne correspond pas au reçu.", index + 1));
                            operation_status = "failed"; break;
                        }
                        artifacts.push(ArtifactRecord {
                            artifact_id: format!("vectorize-{job_id}-{index}"), project_id: project_id.clone(), tool_id: "vectorize".to_owned(),
                            kind: expected_kind.to_owned(), name: name.to_owned(), mime_type: expected_mime.to_owned(),
                            storage_ref: artifact_path.to_string_lossy().into_owned(), sha256: actual_sha, prompt: Some(prompt.to_owned()),
                            metadata: json!({"jobId": job_id, "profile": profile, "sourceMediaId": source_media_id, "sizeBytes": bytes.len()}),
                            created_at_ms, updated_at_ms: created_at_ms,
                        });
                    }
                    if operation_status != "failed" && seen != expected_names {
                        operation_status = "failed";
                        operation_error = Some("Le rendu Vectorize n’a pas livré les six fichiers de chaîne et les neuf poses attendues.".to_owned());
                        artifacts.clear();
                    }
                }
            } else if receipt.get("format").and_then(Value::as_str) != Some("track-content-vectorize-capcut-export-v1")
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || receipt.get("projectTitle").and_then(Value::as_str) != Some(project_title)
                || receipt.get("expectedRevision").and_then(Value::as_i64) != expected_revision
                || receipt.get("jobId").and_then(Value::as_str) != inputs.get("jobId").and_then(Value::as_str)
            {
                operation_status = "failed";
                operation_error = Some("Le reçu d’export CapCut Vectorize ne correspond pas à la liaison Desktop active.".to_owned());
            }
        }

        let operation = OperationRecord {
            operation_id: format!("vectorize-agent-{run_id}"), project_id: project_id.clone(), draft_id: Some(draft_id.clone()),
            tool_id: "vectorize".to_owned(), status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id, "profile": profile, "sourceMediaId": source_media_id}),
            inputs, outputs: receipt.clone().unwrap_or(Value::Null), error: operation_error.clone(), created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(start, end)| (end - start).max(0)),
        };
        let saved = Database::open().and_then(|mut database| {
            if artifacts.is_empty() { database.save_operation_record(&operation)?; }
            else { database.save_operation_and_artifacts(&operation, &artifacts)?; }
            Ok((database.list_operations(&project_id)?, database.list_artifacts(&project_id)?))
        });
        match saved {
            Ok((operations, registered_artifacts)) => {
                if project_id == self.project_id {
                    self.operations = operations;
                    self.artifacts = registered_artifacts;
                    if let Some(receipt) = receipt.as_ref() {
                        match script_id {
                            "vectorize.preflight" if operation_status == "completed" => {
                                self.vectorize_preflight = Some(receipt.clone());
                                self.vectorize_notice = Some(if receipt.get("ready").and_then(Value::as_bool) == Some(true) { "Précontrôle Vectorize prêt; le rendu reste soumis à confirmation Desktop.".to_owned() }
                                    else { "Le précontrôle Vectorize a trouvé des blocages; aucun rendu n’a démarré.".to_owned() });
                            }
                            "vectorize.run" if operation_status == "completed" => {
                                self.vectorize_job_id = receipt.get("jobId").and_then(Value::as_str).unwrap_or_default().to_owned();
                                self.vectorize_result = Some(receipt.clone());
                                self.vectorize_notice = Some("SVG, MP4 et images de référence vérifiés puis inscrits dans Opérations et résultats.".to_owned());
                            }
                            "vectorize.export" if operation_status == "completed" => {
                                let created = receipt.pointer("/result/created").and_then(Value::as_bool) == Some(true);
                                self.vectorize_notice = Some(if created { "Nouvelle piste Vectorize ajoutée et vérifiée; les pistes existantes restent intactes.".to_owned() }
                                    else { "La piste Vectorize existe déjà; l’export idempotent n’a rien ajouté.".to_owned() });
                            }
                            _ => {}
                        }
                    }
                    self.vectorize_error = operation_error;
                }
            }
            Err(error) => {
                if let Ok(mut database) = Database::open() {
                    let mut failed = operation.clone(); failed.status = "failed".to_owned();
                    failed.error = Some(format!("Résultat Vectorize non inscrit dans SQLite : {error}"));
                    let _ = database.save_operation_record(&failed);
                }
                if project_id == self.project_id { self.vectorize_error = Some(format!("Le résultat Vectorize n’a pas été inscrit dans Opérations et résultats : {error}")); }
            }
        }
    }

    fn process_audacity_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !script_id.starts_with("audacity.") { return; }
        let script_status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(script_status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || project_id.is_empty() || project_id == "desktop-global" { return; }
        let operation_id = format!("audacity-agent-{run_id}");
        match Database::open().and_then(|database| database.has_operation(&operation_id, project_id, "audio")) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => { self.error = Some(format!("Impossible de vérifier l’historique du résultat Audacity : {error}")); return; }
        }

        let mut operation_status = if script_status == "completed" { "completed" } else { script_status };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let mut output = if script_status == "completed" { script_stdout_json(run) } else { None };
        if script_status == "completed" && output.is_none() {
            operation_status = "failed";
            operation_error = Some("L’action Audacity s’est terminée sans résultat JSON structuré vérifiable.".to_owned());
        }
        if let Some(operation_id) = output.as_ref().and_then(|result| result.get("operationId")).and_then(Value::as_str) {
            match Database::open().and_then(|database| database.has_operation(operation_id, project_id, "audio")) {
                Ok(true) => {
                    match Database::open().and_then(|database| Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))) {
                        Ok((operations, artifacts)) => { self.operations = operations; self.artifacts = artifacts; }
                        Err(error) => self.error = Some(format!("L’action Audacity a été journalisée, mais l’historique SQLite ne se recharge pas : {error}")),
                    }
                    return;
                }
                Ok(false) => {}
                Err(error) => { self.error = Some(format!("Impossible de vérifier l’opération Audacity {operation_id} : {error}")); return; }
            }
        }
        let created_at_ms = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_else(|| {
            SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default()
        });
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let mut artifacts = Vec::new();

        if operation_status == "completed" && script_id == "audacity.run-files" {
            let files = output.as_ref().and_then(|result| result.get("files")).and_then(Value::as_array).cloned().unwrap_or_default();
            for item in files.iter().filter(|item| item.get("available").and_then(Value::as_bool) == Some(true)) {
                let Some(kind) = item.get("kind").and_then(Value::as_str) else {
                    operation_status = "failed";
                    operation_error = Some("Une sortie du run Audacity n’a pas de type d’artefact.".to_owned());
                    break;
                };
                let Some(name) = item.get("name").and_then(Value::as_str) else {
                    operation_status = "failed";
                    operation_error = Some("Une sortie du run Audacity n’a pas de nom de fichier.".to_owned());
                    break;
                };
                let Some(storage_ref) = item.get("storageRef").and_then(Value::as_str) else {
                    operation_status = "failed";
                    operation_error = Some(format!("Le fichier Audacity {name} n’a pas de référence Desktop."));
                    break;
                };
                let file_path = match local_desktop_artifact_path(storage_ref) {
                    Ok(path) if path.file_name().and_then(|value| value.to_str()) == Some(name) => path,
                    Ok(_) => {
                        operation_status = "failed";
                        operation_error = Some(format!("Le chemin du fichier Audacity {name} ne correspond pas à son nom déclaré."));
                        break;
                    }
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(format!("Résultat Audacity ignoré : {error}"));
                        break;
                    }
                };
                let mut file = match std::fs::File::open(&file_path) {
                    Ok(file) => file,
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(format!("Impossible de lire le résultat Audacity {name} : {error}"));
                        break;
                    }
                };
                let mut digest = Sha256::new();
                let mut buffer = [0u8; 64 * 1024];
                loop {
                    match file.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(count) => digest.update(&buffer[..count]),
                        Err(error) => {
                            operation_status = "failed";
                            operation_error = Some(format!("Lecture interrompue pendant la vérification de {name} : {error}"));
                            break;
                        }
                    }
                }
                if operation_status != "completed" { break; }
                let actual_sha = format!("{:x}", digest.finalize());
                let expected_sha = item.get("sha256").and_then(Value::as_str).unwrap_or_default();
                let size_bytes = match std::fs::metadata(&file_path) {
                    Ok(metadata) => metadata.len(),
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(format!("Métadonnées du fichier Audacity {name} indisponibles : {error}"));
                        break;
                    }
                };
                if actual_sha != expected_sha || item.get("sizeBytes").and_then(Value::as_u64) != Some(size_bytes) {
                    operation_status = "failed";
                    operation_error = Some(format!("L’empreinte ou la taille du fichier Audacity {name} ne correspond pas au catalogue reçu."));
                    break;
                }
                let mime_type = item.get("mimeType").and_then(Value::as_str).unwrap_or("application/octet-stream").to_owned();
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("audacity-agent-{run_id}-{kind}"), project_id: project_id.to_owned(), tool_id: "audio".to_owned(),
                    kind: kind.to_owned(), name: name.to_owned(), mime_type, storage_ref: file_path.display().to_string(), sha256: actual_sha,
                    prompt: None, metadata: json!({ "agentRunId": run_id, "runId": output.as_ref().and_then(|result| result.get("runId")), "sizeBytes": size_bytes }),
                    created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                });
            }
        }
        if operation_status != "completed" { artifacts.clear(); }
        let output = output.take().unwrap_or_else(|| json!({
            "schemaVersion": 1, "scriptId": script_id, "status": script_status,
            "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])),
        }));
        let project = match Database::open().and_then(|database| {
            database.list_projects().map(|projects| projects.into_iter().find(|project| project.project_id == project_id))
        }) {
            Ok(Some(project)) => project,
            Ok(None) => { self.error = Some(format!("Projet {project_id} introuvable : le résultat Audacity n’a pas pu être enregistré.")); return; }
            Err(error) => { self.error = Some(format!("Impossible de vérifier le projet du résultat Audacity : {error}")); return; }
        };
        let operation = OperationRecord {
            operation_id, project_id: project_id.to_owned(), draft_id: project.draft_id,
            tool_id: "audio".to_owned(), status: operation_status.to_owned(), settings: json!({ "scriptId": script_id }),
            inputs: run.get("inputs").cloned().unwrap_or_else(|| json!({})), outputs: output, error: operation_error.clone(),
            created_at_ms, started_at_ms, completed_at_ms,
            duration_ms: started_at_ms.zip(completed_at_ms).map(|(started, completed)| completed.saturating_sub(started).max(0)),
        };
        let saved = Database::open().and_then(|mut database| {
            if artifacts.is_empty() { database.save_operation_record(&operation)?; }
            else { database.save_operation_and_artifacts(&operation, &artifacts)?; }
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        });
        match saved {
            Ok((operations, saved_artifacts)) => {
                self.operations = operations;
                self.artifacts = saved_artifacts;
                if self.project_id == project_id {
                    self.error = operation_error.clone();
                    if operation_status == "completed" {
                        self.notice = Some(format!("Résultat Audacity inscrit dans Opérations et résultats : {}.", operation.operation_id));
                    }
                }
            }
            Err(error) => self.error = Some(format!("L’action Audacity est terminée, mais son opération ou ses artefacts n’ont pas été inscrits dans Desktop : {error}")),
        }
    }

    fn load_vectorize_preview(&mut self, ctx: &egui::Context) {
        if self.vectorize_preview.as_ref().is_some_and(|(media_id, _)| media_id == &self.vectorize_selected_media_id) { return; }
        let Some(image) = self.vectorize_sources_report.as_ref()
            .and_then(|report| report.get("images")).and_then(Value::as_array)
            .and_then(|images| images.iter().find(|image| image.get("mediaId").and_then(Value::as_str) == Some(self.vectorize_selected_media_id.as_str()))) else { return; };
        if image.get("kind").and_then(Value::as_str) != Some("photo") || image.get("available").and_then(Value::as_bool) != Some(true) {
            self.vectorize_error = Some("Cette image CapCut n’est pas disponible pour l’aperçu.".to_owned());
            return;
        }
        let Some(path) = image.get("path").and_then(Value::as_str).map(PathBuf::from) else { return; };
        let decoded = (|| -> Result<image::DynamicImage, String> {
            let reader = image::ImageReader::open(&path).map_err(|error| format!("Impossible d’ouvrir l’image CapCut : {error}"))?
                .with_guessed_format().map_err(|error| format!("Format d’image CapCut illisible : {error}"))?;
            let (width, height) = reader.into_dimensions().map_err(|error| format!("Dimensions d’image CapCut illisibles : {error}"))?;
            if width == 0 || height == 0 || u64::from(width).saturating_mul(u64::from(height)) > 24_000_000 {
                return Err("L’image dépasse la limite de 24 millions de pixels pour l’aperçu Desktop.".to_owned());
            }
            let bytes = std::fs::read(&path).map_err(|error| format!("Impossible de lire l’image CapCut : {error}"))?;
            if bytes.len() > 10 * 1024 * 1024 { return Err("L’image dépasse la limite d’aperçu de 10 Mio.".to_owned()); }
            image::load_from_memory(&bytes).map_err(|error| format!("Image CapCut invalide : {error}"))
        })();
        let decoded = match decoded {
            Ok(decoded) => decoded.to_rgba8(),
            Err(error) => { self.vectorize_error = Some(error); return; }
        };
        let size = [decoded.width() as usize, decoded.height() as usize];
        let texture_image = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(format!("vectorize-source-{}", self.vectorize_selected_media_id), texture_image, egui::TextureOptions::LINEAR);
        self.vectorize_preview = Some((self.vectorize_selected_media_id.clone(), texture));
        self.vectorize_error = None;
    }

    fn refresh_vectorize_progress(&mut self, ctx: &egui::Context) {
        let Some(run) = self.script_run.as_ref() else { return };
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if run.get("scriptId").and_then(Value::as_str) != Some("vectorize.run")
            || !run_id.starts_with("agent-run-") || project_id != self.project_id { return; }
        if self.vectorize_progress.as_ref().and_then(|value| value.get("runId")).and_then(Value::as_str) != Some(run_id) {
            self.vectorize_progress = None;
        }
        if Instant::now() < self.vectorize_progress_poll_at { return; }
        self.vectorize_progress_poll_at = Instant::now() + Duration::from_millis(400);
        ctx.request_repaint_after(Duration::from_millis(400));
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return };
        let desktop_root = local_app_data.join("TrackContent").join("Desktop");
        let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
        let progress_path = desktop_root.join("agent-progress").join("vectorize").join(format!("{}-{run_id}.json", &project_hash[..24]));
        let Ok(file_info) = std::fs::symlink_metadata(&progress_path) else { return };
        if !file_info.is_file() || file_info.file_type().is_symlink() || file_info.len() > 16 * 1024 { return; }
        let (Ok(root), Ok(file)) = (desktop_root.canonicalize(), progress_path.canonicalize()) else { return };
        if !file.starts_with(root) { return; }
        let Ok(contents) = std::fs::read_to_string(file) else { return };
        let Ok(value) = serde_json::from_str::<Value>(&contents) else { return };
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        if value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
            && value.get("toolId").and_then(Value::as_str) == Some("vectorize")
            && value.get("projectId").and_then(Value::as_str) == Some(project_id)
            && value.get("draftId").and_then(Value::as_str) == inputs.get("draftId").and_then(Value::as_str)
            && value.get("expectedRevision").and_then(Value::as_i64) == inputs.get("expectedRevision").and_then(Value::as_str).and_then(|text| text.parse::<i64>().ok())
            && value.get("runId").and_then(Value::as_str) == Some(run_id)
            && value.get("sourceMediaId").and_then(Value::as_str) == inputs.get("sourceMediaId").and_then(Value::as_str)
            && value.get("profile").and_then(Value::as_str) == inputs.get("profile").and_then(Value::as_str) {
            self.vectorize_progress = Some(value);
        }
    }

    fn vectorize_module_screen(&mut self, ui: &mut egui::Ui) {
        self.refresh_vectorize_progress(ui.ctx());
        let active = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        let context_key = active.as_ref().map(|project| format!("{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}", project.project_id,
            project.draft_id.as_deref().unwrap_or_default(), project.title, project.capcut_title.as_deref().unwrap_or_default(), project.current_revision))
            .unwrap_or_else(|| self.project_id.clone());
        if self.vectorize_loaded_project_id != context_key {
            self.vectorize_loaded_project_id = context_key;
            self.vectorize_sources_report = None;
            self.vectorize_selected_media_id.clear();
            self.vectorize_preview = None;
            self.vectorize_error = None;
            self.vectorize_notice = None;
            self.vectorize_preflight = None;
            self.vectorize_job_id.clear();
            self.vectorize_result = None;
            self.vectorize_progress = None;
        }
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.draft_id.as_str()) && !self.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Vectoriser une illustration");
        ui.label("Choisis une image déjà présente dans le brouillon CapCut lié. L’inspection ne modifie pas le brouillon.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Projet lié").strong());
            ui.label(format!("projectId : {} · draftId : {}", if self.project_id.is_empty() { "aucun" } else { &self.project_id }, if self.draft_id.is_empty() { "aucune liaison" } else { &self.draft_id }));
            if let Some(project) = &active {
                ui.small(format!("Titre Studio : {} · titre CapCut : {}", project.title, project.capcut_title.as_deref().unwrap_or("non lié")));
            }
            if !link_ready { ui.colored_label(egui::Color32::YELLOW, "Choisis un projet lié au brouillon CapCut exact et dont les titres Studio/CapCut correspondent."); }
            if ui.button("Changer de projet actif…").clicked() { self.screen = Screen::Projects; }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(link_ready && !self.vectorize_loading, egui::Button::new(if self.vectorize_loading { "Lecture du brouillon…" } else { "Actualiser les images CapCut" })).clicked() {
                self.request_vectorize_sources();
            }
            if let Some(report) = &self.vectorize_sources_report {
                ui.small(format!("Lecture confirmée : {} · empreinte {}", report.get("checkedAt").and_then(Value::as_str).unwrap_or("—"), report.get("fingerprint").and_then(Value::as_str).unwrap_or("—")));
            }
        });
        if let Some(report) = &self.vectorize_sources_report {
            let photos = report.get("images").and_then(Value::as_array).into_iter().flatten()
                .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo")).cloned().collect::<Vec<_>>();
            ui.add_space(8.0);
            ui.heading("Images du brouillon CapCut");
            if photos.is_empty() {
                ui.label("Aucune image n’a été trouvée dans les ressources du brouillon lié.");
            } else {
                let context = ui.ctx().clone();
                ui.columns(2, |columns| {
                    egui::ScrollArea::vertical().max_height(390.0).show(&mut columns[0], |ui| {
                        for image in &photos {
                            let media_id = image.get("mediaId").and_then(Value::as_str).unwrap_or_default();
                            let file_name = image.get("fileName").and_then(Value::as_str).unwrap_or("Image sans nom");
                            let available = image.get("available").and_then(Value::as_bool) == Some(true);
                            let dimensions = match (image.get("width").and_then(Value::as_u64), image.get("height").and_then(Value::as_u64)) {
                                (Some(width), Some(height)) if width > 0 && height > 0 => format!("{width}×{height}"),
                                _ => "dimensions inconnues".to_owned(),
                            };
                            let label = format!("{file_name} · {dimensions} · {}", if available { "disponible" } else { "introuvable" });
                            if ui.selectable_label(self.vectorize_selected_media_id == media_id, label).clicked() {
                                if self.vectorize_selected_media_id != media_id {
                                    self.vectorize_selected_media_id = media_id.to_owned();
                                    self.vectorize_preview = None;
                                    self.vectorize_error = None;
                                    self.invalidate_vectorize_preflight();
                                }
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button("Copier le nom").clicked() { ui.ctx().copy_text(file_name.to_owned()); }
                                if ui.small_button("Copier l’identifiant").clicked() { ui.ctx().copy_text(media_id.to_owned()); }
                            });
                        }
                    });
                    let selected = photos.iter().find(|image| image.get("mediaId").and_then(Value::as_str) == Some(self.vectorize_selected_media_id.as_str()));
                    if let Some(selected) = selected {
                        self.load_vectorize_preview(&context);
                        columns[1].vertical(|ui| {
                            ui.heading(selected.get("fileName").and_then(Value::as_str).unwrap_or("Image sélectionnée"));
                            if let Some((_, texture)) = &self.vectorize_preview {
                                ui.add(egui::Image::new((texture.id(), texture.size_vec2())).max_width(600.0).max_height(520.0));
                            } else if selected.get("available").and_then(Value::as_bool) != Some(true) {
                                ui.label("Le fichier source est introuvable sur le disque.");
                            } else {
                                ui.label("L’aperçu de l’image n’est pas disponible.");
                            }
                            ui.small(format!("{} × {} px", selected.get("width").and_then(Value::as_u64).map(|value| value.to_string()).unwrap_or_else(|| "?".to_owned()), selected.get("height").and_then(Value::as_u64).map(|value| value.to_string()).unwrap_or_else(|| "?".to_owned())));
                        });
                    }
                });
            }
        }
        if let Some(error) = &self.vectorize_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.vectorize_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if let Some(progress) = self.vectorize_progress.as_ref() {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.heading("Progression du rendu");
                let fraction = progress.get("progress").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                ui.add(egui::ProgressBar::new(fraction).show_percentage());
                ui.label(progress.get("phase").and_then(Value::as_str).unwrap_or("Traitement Vectorize…"));
                let status = progress.get("status").and_then(Value::as_str).unwrap_or("running");
                ui.small(format!("État : {status} · job {}", progress.get("jobId").and_then(Value::as_str).unwrap_or("en préparation")));
                if let Some(error) = progress.get("error").and_then(Value::as_str).filter(|error| !error.is_empty()) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
            });
        }
        let selected_photo_available = self.vectorize_sources_report.as_ref()
            .and_then(|report| report.get("images")).and_then(Value::as_array).into_iter().flatten()
            .any(|image| image.get("mediaId").and_then(Value::as_str) == Some(self.vectorize_selected_media_id.as_str())
                && image.get("kind").and_then(Value::as_str) == Some("photo")
                && image.get("available").and_then(Value::as_bool) == Some(true));
        ui.add_space(10.0);
        ui.group(|ui| {
            ui.heading("Réglages du traitement");
            let mut settings_changed = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Profil");
                egui::ComboBox::from_id_salt("native-vectorize-profile")
                    .selected_text(match self.vectorize_profile.as_str() {
                        "personnage-plat" => "Personnage plat",
                        "logo" => "Logo",
                        "noir-et-blanc" => "Noir et blanc",
                        _ => "Illustration couleur",
                    })
                    .show_ui(ui, |ui| {
                        for (id, label) in [("illustration-couleur", "Illustration couleur"), ("personnage-plat", "Personnage plat"), ("logo", "Logo"), ("noir-et-blanc", "Noir et blanc")] {
                            settings_changed |= ui.selectable_value(&mut self.vectorize_profile, id.to_owned(), label).changed();
                        }
                    });
            });
            ui.label("Prompt associé (facultatif)");
            settings_changed |= ui.add(egui::TextEdit::multiline(&mut self.vectorize_prompt)
                .desired_rows(3).desired_width(f32::INFINITY)
                .hint_text("Décris l’illustration, son usage et l’étape de production…")).changed();
            if self.vectorize_prompt.encode_utf16().count() > 600 {
                let mut used = 0;
                self.vectorize_prompt.retain(|character| {
                    let character_units = character.len_utf16();
                    if used + character_units > 600 { return false; }
                    used += character_units;
                    true
                });
                settings_changed = true;
            }
            ui.small(format!("{} / 600 unités", self.vectorize_prompt.encode_utf16().count()));
            if ui.button("Copier le prompt").clicked() { ui.ctx().copy_text(self.vectorize_prompt.clone()); }
            if settings_changed { self.invalidate_vectorize_preflight(); }
        });

        if let Some(preflight) = &self.vectorize_preflight {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.heading("Précontrôle local");
                ui.label(if preflight.get("ready").and_then(Value::as_bool) == Some(true) { "Prêt pour un rendu après confirmation Desktop." } else { "Des blocages doivent être résolus avant tout rendu." });
                if let Some(dependencies) = preflight.get("dependencies") {
                    ui.small(format!("Dépendances : {dependencies}"));
                }
                for blocker in preflight.get("blockers").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    ui.colored_label(egui::Color32::LIGHT_RED, blocker);
                }
                for warning in preflight.get("warnings").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    ui.small(warning);
                }
            });
        }
        if let Some(result) = self.vectorize_result.clone() {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.heading("Dernier rendu Vectorize");
                ui.label(format!("Job {} · profil {} · {} couleur(s)", result.get("jobId").and_then(Value::as_str).unwrap_or("—"), result.get("profile").and_then(Value::as_str).unwrap_or("—"), result.pointer("/colors/distinctColors").and_then(Value::as_u64).map(|value| value.to_string()).unwrap_or_else(|| "—".to_owned())));
                ui.label(format!("SVG optimisé : {} chemin(s) · MP4 {}×{} · {} s", result.pointer("/optimized/paths").and_then(Value::as_u64).map(|value| value.to_string()).unwrap_or_else(|| "—".to_owned()), result.pointer("/mp4/width").and_then(Value::as_u64).map(|value| value.to_string()).unwrap_or_else(|| "—".to_owned()), result.pointer("/mp4/height").and_then(Value::as_u64).map(|value| value.to_string()).unwrap_or_else(|| "—".to_owned()), result.pointer("/mp4/durationSeconds").and_then(Value::as_f64).map(|value| format!("{value:.2}")).unwrap_or_else(|| "—".to_owned())));
                if let Some(prompt) = result.get("prompt").and_then(Value::as_str).filter(|prompt| !prompt.is_empty()) {
                    ui.label("Prompt du rendu");
                    ui.label(prompt);
                    if ui.button("Copier le prompt du rendu").clicked() { ui.ctx().copy_text(prompt.to_owned()); }
                }
                if ui.button("Opérations et résultats →").clicked() { self.screen = Screen::History; self.operations_search = "vectorize".to_owned(); self.refresh_operations(); }
            });
        }
        let vectorize_artifacts = self.artifacts.iter().filter(|artifact| artifact.project_id == self.project_id && artifact.tool_id == "vectorize").cloned().collect::<Vec<_>>();
        if !vectorize_artifacts.is_empty() {
            ui.add_space(8.0);
            ui.heading("Fichiers du projet");
            for artifact in vectorize_artifacts {
                ui.group(|ui| {
                    ui.label(egui::RichText::new(&artifact.name).strong());
                    ui.small(format!("{} · {} · SHA-256 {}", artifact.kind, artifact.mime_type, artifact.sha256));
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                        if ui.small_button("Afficher le fichier").clicked() {
                            match local_desktop_artifact_path(&artifact.storage_ref) {
                                Ok(path) => self.reveal_desktop_path(&path, true),
                                Err(error) => self.vectorize_error = Some(error),
                            }
                        }
                        if ui.small_button("Enregistrer une copie…").clicked() {
                            if let Some(destination) = rfd::FileDialog::new().set_title("Enregistrer une copie du résultat Vectorize").set_file_name(&artifact.name).save_file() {
                                let result = local_desktop_artifact_path(&artifact.storage_ref).and_then(|source| {
                                    if destination.exists() { return Err("Le fichier choisi existe déjà; sélectionne une nouvelle destination.".to_owned()); }
                                    let bytes = std::fs::read(source).map_err(|error| format!("Lecture du résultat impossible : {error}"))?;
                                    let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&destination)
                                        .map_err(|error| format!("Impossible de créer la copie : {error}"))?;
                                    let write_result = std::io::Write::write_all(&mut output, &bytes)
                                        .and_then(|_| output.sync_all());
                                    if let Err(error) = write_result {
                                        drop(output);
                                        let _ = std::fs::remove_file(&destination);
                                        return Err(format!("La copie du résultat est incomplète : {error}"));
                                    }
                                    Ok(())
                                });
                                match result {
                                    Ok(()) => self.vectorize_notice = Some(format!("Copie enregistrée : {}", destination.display())),
                                    Err(error) => self.vectorize_error = Some(error),
                                }
                            }
                        }
                    });
                });
            }
        }
        ui.add_space(8.0);
        if !selected_photo_available { ui.colored_label(egui::Color32::YELLOW, "Sélectionne une photo disponible du brouillon pour lancer le précontrôle Vectorize."); }
        self.render_module_action_shortcuts(ui, "vectorize");
    }

    fn import_speech_analysis(&mut self) {
        self.speech_error = None;
        self.speech_notice = None;
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id).cloned() else {
            self.speech_error = Some("Sélectionne un projet natif avant d’importer une analyse speech.".to_owned());
            return;
        };
        let Some(draft_id) = project.draft_id.as_deref().filter(|draft_id| !draft_id.trim().is_empty()) else {
            self.speech_error = Some("Le projet natif ne possède pas de draftId CapCut lié.".to_owned());
            return;
        };
        let Some(path) = comparison_pick_file("Importer un rapport d’analyse speech", "Rapport JSON", &["json"]) else { return; };
        let parsed = std::fs::read(&path).map_err(|error| format!("Lecture du rapport impossible : {error}"))
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).map_err(|error| format!("Le rapport JSON est invalide : {error}")));
        match parsed.and_then(|value| crate::speech::ReviewRequest::from_analysis_json(
            &value, &project.project_id, draft_id, project.current_revision, "")) {
            Ok(request) => {
                self.speech_import_path = path.display().to_string();
                self.speech_selected_media_id = request.source_media_id.clone().unwrap_or_default();
                self.speech_preflight = None;
                self.speech_review = request;
                self.speech_notice = Some(format!("{} segment(s) importé(s). Vérifie la source et chaque décision avant l’export.", self.speech_review.segments.len()));
            }
            Err(error) => self.speech_error = Some(error),
        }
    }

    fn process_speech_script_result(&mut self, run: &Value) {
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !matches!(script_id, "speech.sources" | "speech.preflight" | "speech.analyze") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || !self.speech_registered_runs.insert(run_id.to_owned()) { return; }
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let draft_id = inputs.get("draftId").and_then(Value::as_str).unwrap_or_default();
        let source_media_id = inputs.get("sourceMediaId").and_then(Value::as_str).unwrap_or_default();
        let current_project = self.projects.iter().find(|project| project.project_id == project_id);
        let link_still_matches = current_project.is_some_and(|project| {
            project.draft_id.as_deref() == Some(draft_id)
                && project.title == inputs.get("projectTitle").and_then(Value::as_str).unwrap_or_default()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        if status != "completed" {
            let message = run.get("error").and_then(Value::as_str).unwrap_or("L’action Paroles a échoué.").to_owned();
            if self.project_id == project_id { self.speech_error = Some(message); }
            return;
        }
        let receipt = run.get("logs").and_then(Value::as_array).into_iter().flatten().rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| entry.get("message").and_then(Value::as_str).and_then(|line| serde_json::from_str::<Value>(line).ok()));
        let Some(receipt) = receipt else {
            if self.project_id == project_id { self.speech_error = Some("L’action Paroles s’est terminée sans reçu JSON vérifiable.".to_owned()); }
            return;
        };
        if !link_still_matches {
            if self.project_id == project_id { self.speech_error = Some("Le lien ou le titre CapCut a changé depuis le lancement; ce résultat n’est pas chargé dans la revue.".to_owned()); }
            return;
        }
        match script_id {
            "speech.sources" => {
                let valid = receipt.get("format").and_then(Value::as_str) == Some("track-content-speech-sources-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("projectTitle").and_then(Value::as_str) == inputs.get("projectTitle").and_then(Value::as_str)
                    && receipt.get("sources").and_then(Value::as_array).is_some();
                if !valid {
                    self.speech_error = Some("L’inventaire reçu ne correspond pas au projet Desktop et à son brouillon lié.".to_owned());
                    return;
                }
                self.speech_sources = receipt.get("sources").and_then(Value::as_array).cloned().unwrap_or_default();
                self.speech_preflight = None;
                self.speech_error = None;
                self.speech_notice = Some(format!("{} vidéo(s) trouvée(s) dans le brouillon CapCut lié.", self.speech_sources.len()));
            }
            "speech.preflight" => {
                let valid = receipt.get("format").and_then(Value::as_str) == Some("track-content-speech-preflight-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("sourceMediaId").and_then(Value::as_str) == Some(source_media_id)
                    && receipt.get("sensitivity").and_then(Value::as_str) == inputs.get("sensitivity").and_then(Value::as_str)
                    && receipt.get("keepAmbiguous").and_then(Value::as_bool) == inputs.get("keepAmbiguous").and_then(Value::as_str).map(|value| value == "true")
                    && receipt.get("mergeShortGaps").and_then(Value::as_bool) == inputs.get("mergeShortGaps").and_then(Value::as_str).map(|value| value == "true");
                if !valid {
                    self.speech_preflight = None;
                    self.speech_error = Some("Le précontrôle reçu ne correspond plus au projet, à la vidéo ou aux réglages actifs.".to_owned());
                    return;
                }
                self.speech_preflight = Some(receipt.clone());
                self.speech_error = None;
                if receipt.get("ready").and_then(Value::as_bool) == Some(true) {
                    self.speech_notice = Some("Précontrôle prêt. Le lancement de l’analyse réservera séparément les ressources du scheduler.".to_owned());
                } else {
                    self.speech_error = Some(receipt.get("blockers").and_then(Value::as_array).map(|items| items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))
                        .filter(|message| !message.is_empty()).unwrap_or_else(|| "Le précontrôle bloque l’analyse.".to_owned()));
                }
            }
            "speech.analyze" => {
                let valid = receipt.get("format").and_then(Value::as_str) == Some("track-content-speech-analysis-output-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("sourceMediaId").and_then(Value::as_str) == Some(source_media_id);
                if !valid {
                    self.speech_error = Some("Le reçu d’analyse ne correspond pas au projet et à la vidéo choisis.".to_owned());
                    return;
                }
                let started = run.get("startedAt").and_then(parse_run_timestamp_ms);
                let completed = run.get("completedAt").and_then(parse_run_timestamp_ms);
                match crate::speech::save_analysis_output(&receipt, started, completed) {
                    Ok(saved) => {
                        self.speech_error = None;
                        if self.project_id == project_id {
                            self.speech_review = saved.request;
                            self.speech_selected_media_id = source_media_id.to_owned();
                            self.speech_import_path = saved.artifact.storage_ref.clone();
                            self.speech_preflight = None;
                            self.speech_notice = Some(format!("{} segment(s) analysé(s); le rapport est inscrit dans l’opération {}.", self.speech_review.segments.len(), saved.operation.operation_id));
                            if let Ok(database) = Database::open() {
                                self.artifacts = database.list_artifacts(project_id).unwrap_or_default();
                                self.refresh_operations();
                            }
                        } else {
                            self.speech_notice = Some(format!("L’analyse du projet {project_id} est enregistrée dans Opérations et résultats."));
                        }
                    }
                    Err(error) => self.speech_error = Some(format!("Rapport d’analyse conservé mais non inscrit dans Desktop : {error}")),
                }
            }
            _ => {}
        }
    }

    fn sync_speech_script_inputs(&mut self) {
        let active = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        let active_draft = active.as_ref().and_then(|project| project.draft_id.clone()).unwrap_or_default();
        let active_revision = active.as_ref().map(|project| project.current_revision).unwrap_or_default();
        let context = format!("{}|{}|{}", self.project_id, active_draft, active_revision);
        if self.speech_loaded_context != context {
            self.speech_loaded_context = context;
            self.speech_sources.clear();
            self.speech_selected_media_id.clear();
            self.speech_preflight = None;
            if self.speech_review.project_id != self.project_id
                || self.speech_review.draft_id != active_draft
                || self.speech_review.expected_revision != active_revision {
                self.speech_review = crate::speech::ReviewRequest::empty();
                self.speech_import_path.clear();
            }
            if self.module_action_id.starts_with("speech.") {
                self.script_plan = None;
                self.script_write_confirmed = false;
            }
        }
        for key in ["projectId", "draftId", "projectTitle", "sourceMediaId", "sensitivity", "keepAmbiguous", "mergeShortGaps"] {
            self.script_inputs.remove(key);
        }
        let active_title = active.as_ref().map(|project| project.title.clone()).unwrap_or_default();
        self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
        self.script_inputs.insert("draftId".to_owned(), active_draft);
        self.script_inputs.insert("projectTitle".to_owned(), active_title);
        if self.module_action_id != "speech.sources" {
            self.script_inputs.insert("sourceMediaId".to_owned(), self.speech_selected_media_id.clone());
            self.script_inputs.insert("sensitivity".to_owned(), self.speech_review.sensitivity.clone());
            self.script_inputs.insert("keepAmbiguous".to_owned(), self.speech_review.keep_ambiguous.to_string());
            self.script_inputs.insert("mergeShortGaps".to_owned(), self.speech_review.merge_short_gaps.to_string());
        }
    }

    fn plan_speech_action(&mut self, script_id: &str) {
        self.module_action_id = script_id.to_owned();
        self.script_selected_id = script_id.to_owned();
        self.script_inputs.clear();
        self.sync_speech_script_inputs();
        self.script_plan = None;
        self.script_write_confirmed = false;
        let inputs = self.script_inputs.iter().map(|(key, value)| (key.clone(), json!(value))).collect::<serde_json::Map<_, _>>();
        self.send_script_request("module-action.plan", "plan", json!({ "script_id": script_id, "inputs": inputs }));
    }

    fn speech_analysis_preflight_matches(&self) -> bool {
        let Some(preflight) = &self.speech_preflight else { return false };
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else { return false };
        preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str) == Some(project.project_id.as_str())
            && preflight.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
            && preflight.get("expectedRevision").and_then(Value::as_i64) == Some(project.current_revision)
            && preflight.get("sourceMediaId").and_then(Value::as_str) == Some(self.speech_selected_media_id.as_str())
            && preflight.get("sensitivity").and_then(Value::as_str) == Some(self.speech_review.sensitivity.as_str())
            && preflight.get("keepAmbiguous").and_then(Value::as_bool) == Some(self.speech_review.keep_ambiguous)
            && preflight.get("mergeShortGaps").and_then(Value::as_bool) == Some(self.speech_review.merge_short_gaps)
    }

    fn save_speech_review(&mut self) {
        self.speech_error = None;
        self.speech_notice = None;
        match crate::speech::save_outputs(&self.speech_review) {
            Ok(saved) => {
                if let Ok(database) = Database::open() {
                    self.artifacts = database.list_artifacts(&self.project_id).unwrap_or_default();
                }
                self.refresh_operations();
                self.speech_notice = Some(format!("{} artefact(s) de revue enregistrés dans {} · opération {}.", saved.artifacts.len(), saved.result_dir.display(), saved.operation.operation_id));
            }
            Err(error) => self.speech_error = Some(error),
        }
    }

    fn speech_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_speech_script_inputs();
        ui.heading("Paroles et transcription");
        ui.label("Choisis une vidéo du brouillon lié, précontrôle le moteur local, analyse les paroles puis révise chaque plage avant d’enregistrer les résultats.");
        ui.add_space(8.0);
        let active = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte explicite").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { self.project_id.as_str() }));
            ui.label(format!("draftId : {}", if self.draft_id.is_empty() { "aucune liaison" } else { self.draft_id.as_str() }));
            if let Some(project) = &active {
                ui.small(format!("{} · révision {} · titre CapCut {}", project.title, project.current_revision,
                    if project.capcut_title.as_deref() == Some(project.title.as_str()) { "exact" } else { "à corriger" }));
            }
            if ui.button("Changer le projet actif…").clicked() { self.screen = Screen::Projects; }
        });

        let mut inspect_sources = false;
        let mut preflight_analysis = false;
        let mut start_analysis_form = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Actualiser les vidéos CapCut liées").clicked() { inspect_sources = true; }
            if ui.add_enabled(!self.speech_selected_media_id.is_empty(), egui::Button::new("Précontrôler l’analyse")).clicked() { preflight_analysis = true; }
            if ui.add_enabled(!self.speech_selected_media_id.is_empty(), egui::Button::new("Préparer le lancement de l’analyse")).clicked() { start_analysis_form = true; }
            if ui.button("Importer une analyse JSON…").clicked() { self.import_speech_analysis(); }
            if !self.speech_import_path.is_empty() {
                ui.label(format!("Rapport : {}", PathBuf::from(&self.speech_import_path).file_name().and_then(|name| name.to_str()).unwrap_or("JSON")));
                if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(self.speech_import_path.clone()); }
            }
        });
        if inspect_sources { self.plan_speech_action("speech.sources"); }
        if preflight_analysis { self.plan_speech_action("speech.preflight"); }
        if start_analysis_form { self.plan_speech_action("speech.analyze"); }

        ui.group(|ui| {
            ui.label(egui::RichText::new(format!("Vidéos du projet CapCut lié · {}", self.speech_sources.len())).strong());
            if self.speech_sources.is_empty() {
                ui.small("Actualise les vidéos pour charger les sources du brouillon lié. Aucune vidéo externe n’est acceptée par cette analyse.");
            }
            let sources = self.speech_sources.clone();
            egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                for source in &sources {
                    let media_id = source.get("mediaId").and_then(Value::as_str).unwrap_or_default();
                    let file_name = source.get("fileName").and_then(Value::as_str).unwrap_or("Vidéo CapCut");
                    let duration = source.get("duration").and_then(Value::as_f64).unwrap_or_default();
                    let width = source.get("width").and_then(Value::as_u64).unwrap_or_default();
                    let height = source.get("height").and_then(Value::as_u64).unwrap_or_default();
                    ui.horizontal_wrapped(|ui| {
                        if ui.selectable_label(self.speech_selected_media_id == media_id, file_name).clicked() {
                            self.speech_selected_media_id = media_id.to_owned();
                            self.speech_preflight = None;
                        }
                        ui.small(format!("{duration:.2} s · {width}×{height} · {} occurrence(s)", source.get("occurrenceCount").and_then(Value::as_u64).unwrap_or_default()));
                        if !media_id.is_empty() && ui.small_button("Copier mediaId").clicked() { ui.ctx().copy_text(media_id.to_owned()); }
                    });
                }
            });
            if let Some(source) = self.speech_sources.iter().find(|item| item.get("mediaId").and_then(Value::as_str) == Some(self.speech_selected_media_id.as_str())) {
                ui.small(format!("Sélection : {} · mediaId {}", source.get("fileName").and_then(Value::as_str).unwrap_or("Vidéo"), self.speech_selected_media_id));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Copie locale de la vidéo pour la revue");
            ui.monospace(if self.speech_review.source_path.is_empty() { "pas encore créée" } else { &self.speech_review.source_path });
        });
        ui.horizontal(|ui| {
            ui.label("Sensibilité");
            egui::ComboBox::from_id_salt("native-speech-sensitivity")
                .selected_text(self.speech_review.sensitivity.as_str())
                .show_ui(ui, |ui| {
                    for value in ["prudent", "normal", "agressif"] { ui.selectable_value(&mut self.speech_review.sensitivity, value.to_owned(), value); }
                });
            ui.checkbox(&mut self.speech_review.keep_ambiguous, "Conserver les segments ambigus");
            ui.checkbox(&mut self.speech_review.merge_short_gaps, "Fusionner les silences courts");
        });
        ui.small("Les réglages s’appliquent au prochain précontrôle et à l’analyse. La lecture du rapport importé reste distincte de l’analyse locale.");
        if let Some(preflight) = &self.speech_preflight {
            ui.group(|ui| {
                let ready = preflight.get("ready").and_then(Value::as_bool) == Some(true);
                ui.label(egui::RichText::new(if ready { "Précontrôle moteur/source/espace prêt" } else { "Précontrôle bloquant" }).strong());
                if let Some(engine) = preflight.get("engine") {
                    let whisper = engine.get("ready").and_then(Value::as_bool) == Some(true);
                    let ffmpeg = engine.get("ffmpeg").and_then(Value::as_bool) == Some(true);
                    let version = engine.get("analysisVersion").and_then(Value::as_str).unwrap_or("version inconnue");
                    ui.small(format!("Whisper {} · FFmpeg {} · analyse {version}", if whisper { "prêt" } else { "indisponible" }, if ffmpeg { "prêt" } else { "indisponible" }));
                    if let Some(optional) = engine.get("optionalTools").and_then(Value::as_object) {
                        let labels = optional.iter().map(|(name, value)| format!("{name} {}", if value.as_bool() == Some(true) { "prêt" } else { "absent" })).collect::<Vec<_>>().join(" · ");
                        ui.small(format!("Assistants locaux : {labels}"));
                    }
                }
                let source_mib = preflight.get("sourceBytes").and_then(Value::as_u64).unwrap_or_default() as f64 / (1024.0 * 1024.0);
                let free_mib = preflight.get("freeBytes").and_then(Value::as_u64).unwrap_or_default() as f64 / (1024.0 * 1024.0);
                ui.small(format!("Source : {} · {:.1} Mio · bibliothèque Desktop : {:.0} Mio libres", preflight.get("sourceName").and_then(Value::as_str).unwrap_or("—"), source_mib, free_mib));
                for blocker in preflight.get("blockers").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    ui.colored_label(egui::Color32::LIGHT_RED, blocker);
                }
                for warning in preflight.get("warnings").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    ui.colored_label(egui::Color32::YELLOW, warning);
                }
            });
        }

        let preflight = self.speech_review.preflight();
        let context_matches = active.as_ref().is_some_and(|project| {
            project.project_id == self.speech_review.project_id
                && project.draft_id.as_deref() == Some(self.speech_review.draft_id.as_str())
                && project.current_revision == self.speech_review.expected_revision
                && self.speech_review.source_media_id.as_deref().is_none_or(|media_id| media_id == self.speech_selected_media_id)
        });
        ui.add_space(8.0);
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new(if preflight.ready && context_matches { "Précontrôle prêt" } else { "Précontrôle bloquant" }).strong());
                ui.label(format!("{:.3} s · {} segment(s) à retirer · {} à conserver · {:.3} s préparées", self.speech_review.duration_seconds, preflight.remove_count, preflight.keep_count, preflight.removed_duration_seconds));
                if !context_matches { ui.colored_label(egui::Color32::LIGHT_RED, "Le projet actif, le brouillon lié ou sa révision ne correspond pas au contexte importé."); }
                for blocker in &preflight.blockers { ui.colored_label(egui::Color32::LIGHT_RED, blocker); }
            });
            columns[1].group(|ui| {
                ui.label(egui::RichText::new("Empreinte et action").strong());
                ui.label(format!("SHA-256 source : {}", self.speech_review.source_sha256.as_deref().unwrap_or("absente")));
                ui.small("Une empreinte fournie est recalculée sur la vidéo avant l’enregistrement.");
                ui.small("Cette revue n’écrit jamais dans le brouillon CapCut.");
            });
        });
        for warning in &preflight.warnings { ui.colored_label(egui::Color32::YELLOW, warning); }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Rechercher dans les segments");
            ui.add(egui::TextEdit::singleline(&mut self.speech_search).desired_width(280.0));
            if ui.button("Copier la demande CLI JSON").clicked() {
                ui.ctx().copy_text(serde_json::to_string_pretty(&self.speech_review).unwrap_or_default());
            }
            if ui.button("Enregistrer la demande CLI…").clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title("Enregistrer la demande speech CLI").set_file_name("speech-review-request.json").save_file() {
                    match serde_json::to_vec_pretty(&self.speech_review).map_err(|error| error.to_string())
                        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|error| error.to_string())) {
                        Ok(()) => self.speech_notice = Some(format!("Demande CLI enregistrée : {}", path.display())),
                        Err(error) => self.speech_error = Some(format!("Écriture de la demande CLI impossible : {error}")),
                    }
                }
            }
        });
        let query = self.speech_search.trim().to_lowercase();
        let mut remove_ids = Vec::new();
        egui::ScrollArea::vertical().max_height(350.0).show(ui, |ui| {
            egui::Grid::new("native-speech-review-segments").striped(true).min_col_width(54.0).show(ui, |ui| {
                ui.strong("Début s"); ui.strong("Fin s"); ui.strong("Décision"); ui.strong("Confiance"); ui.strong("Texte / motif"); ui.strong(""); ui.end_row();
                for segment in &mut self.speech_review.segments {
                    if !query.is_empty() && !segment.text.to_lowercase().contains(&query) && !segment.reason.to_lowercase().contains(&query) && !segment.segment_id.to_lowercase().contains(&query) { continue; }
                    ui.add(egui::DragValue::new(&mut segment.start_seconds).speed(0.05).range(0.0..=self.speech_review.duration_seconds).fixed_decimals(3));
                    ui.add(egui::DragValue::new(&mut segment.end_seconds).speed(0.05).range(0.0..=self.speech_review.duration_seconds).fixed_decimals(3));
                    egui::ComboBox::from_id_salt(format!("speech-decision-{}", segment.segment_id)).selected_text(segment.decision.label()).show_ui(ui, |ui| {
                        ui.selectable_value(&mut segment.decision, crate::speech::Decision::Remove, "retirer");
                        ui.selectable_value(&mut segment.decision, crate::speech::Decision::Keep, "conserver");
                    });
                    ui.label(segment.confidence.map(|value| format!("{value:.2}")).unwrap_or_else(|| "—".to_owned()));
                    ui.vertical(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut segment.text).desired_width(300.0).hint_text("Texte transcrit"));
                        ui.add(egui::TextEdit::singleline(&mut segment.reason).desired_width(300.0).hint_text("Motif"));
                    });
                    if ui.small_button("Supprimer").clicked() { remove_ids.push(segment.segment_id.clone()); }
                    ui.end_row();
                }
            });
        });
        if !remove_ids.is_empty() { self.speech_review.segments.retain(|segment| !remove_ids.contains(&segment.segment_id)); }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le rapport JSON").clicked() { ui.ctx().copy_text(serde_json::to_string_pretty(&self.speech_review.report()).unwrap_or_default()); }
            if ui.button("Copier le plan Markdown").clicked() { ui.ctx().copy_text(self.speech_review.markdown()); }
            if ui.button("Télécharger le rapport de revue…").clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title("Enregistrer le rapport speech").set_file_name("speech-review-report.json").save_file() {
                    match serde_json::to_vec_pretty(&self.speech_review.report()).map_err(|error| error.to_string())
                        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|error| error.to_string())) {
                        Ok(()) => self.speech_notice = Some(format!("Rapport enregistré : {}", path.display())),
                        Err(error) => self.speech_error = Some(format!("Écriture du rapport impossible : {error}")),
                    }
                }
            }
            if ui.add_enabled(preflight.ready && context_matches, egui::Button::new("Enregistrer la revue dans Opérations et résultats")).clicked() { self.save_speech_review(); }
        });
        if let Some(error) = &self.speech_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.speech_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if !self.speech_review.project_id.is_empty() {
            ui.add_space(6.0);
            ui.label(format!("Contexte importé : projectId {} · draftId {} · révision {}", self.speech_review.project_id, self.speech_review.draft_id, self.speech_review.expected_revision));
        }
        self.render_module_action_shortcuts(ui, "speech");
    }

    fn request_capcut_audit(&mut self) {
        if self.capcut_audit_loading { return; }
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id).cloned() else {
            self.capcut_audit_error = Some("Choisis un projet Desktop avant de lancer l’audit CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project.draft_id.as_deref().filter(|value| !value.trim().is_empty()) else {
            self.capcut_audit_error = Some("Le projet Desktop actif n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str()) || self.draft_id != draft_id {
            self.capcut_audit_error = Some("Audit bloqué : le draftId lié et les titres Studio/CapCut doivent correspondre exactement.".to_owned());
            return;
        }
        let Some(bridge) = &self.script_bridge else {
            self.capcut_audit_error = Some("Le moteur local des adaptateurs CapCut n’est pas disponible.".to_owned());
            return;
        };
        let context = (project.project_id.clone(), draft_id.to_owned(), project.title.clone());
        self.capcut_audit_report = None;
        self.capcut_audit_report_path = None;
        self.capcut_audit_error = None;
        self.capcut_audit_notice = None;
        self.capcut_audit_loading = true;
        self.capcut_audit_started_at = Some(Instant::now());
        self.capcut_audit_requested_context = Some(context);
        if let Err(error) = bridge.send(json!({
            "id": "capcut.audit",
            "command": "capcut.audit",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            let duration_ms = self.capcut_audit_started_at.take()
                .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                .unwrap_or_default();
            let context = self.capcut_audit_requested_context.take();
            self.capcut_audit_loading = false;
            self.capcut_audit_error = Some(error.clone());
            if let Some(context) = context { self.record_capcut_audit_failure(&context, &error, duration_ms); }
        }
    }

    fn record_capcut_audit_operation(&mut self, report: &Value, duration_ms: i64) {
        let (Some(project_id), Some(draft_id), Some(project_title)) = (
            report.get("projectId").and_then(Value::as_str),
            report.get("draftId").and_then(Value::as_str),
            report.get("projectTitle").and_then(Value::as_str),
        ) else {
            self.capcut_audit_error = Some("Le reçu d’audit n’a pas les identifiants du projet et du brouillon.".to_owned());
            return;
        };
        let bytes = match serde_json::to_vec_pretty(report) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.capcut_audit_error = Some(format!("Impossible de sérialiser le rapport CapCut : {error}"));
                return;
            }
        };
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            self.capcut_audit_error = Some("LOCALAPPDATA est absent; le rapport CapCut ne peut pas être conservé.".to_owned());
            return;
        };
        let artifact_dir = local_app_data.join("TrackContent").join("Desktop").join("artifacts").join("capcut");
        if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
            self.capcut_audit_error = Some(format!("Impossible de créer le dossier du rapport CapCut : {error}"));
            return;
        }
        let completed_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let operation_id = format!("capcut-audit-{}", uuid::Uuid::new_v4());
        let artifact_id = format!("{operation_id}-report");
        let artifact_path = artifact_dir.join(format!("{artifact_id}.json"));
        let write_result = OpenOptions::new().write(true).create_new(true).open(&artifact_path)
            .and_then(|mut file| file.write_all(&bytes));
        if let Err(error) = write_result {
            self.capcut_audit_error = Some(format!("Audit terminé, mais le rapport JSON n’a pas pu être écrit : {error}"));
            return;
        }
        let storage_ref = artifact_path.to_string_lossy().into_owned();
        self.capcut_audit_report_path = Some(artifact_path);
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        let summary = report.get("summary").cloned().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.to_owned()),
            tool_id: "capcut".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"action": "audit-transitions", "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id}),
            outputs: json!({"artifactId": artifact_id, "storageRef": storage_ref, "sha256": sha256, "summary": summary}),
            error: None,
            created_at_ms: completed_at_ms.saturating_sub(duration_ms.max(0)),
            started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(duration_ms.max(0)),
        };
        let artifact = ArtifactRecord {
            artifact_id,
            project_id: project_id.to_owned(),
            tool_id: "capcut".to_owned(),
            kind: "report".to_owned(),
            name: format!("{}-audit-transitions.json", project_title),
            mime_type: "application/json".to_owned(),
            storage_ref,
            sha256,
            prompt: None,
            metadata: json!({"action": "audit-transitions", "draftId": draft_id, "projectTitle": project_title, "summary": summary}),
            created_at_ms: completed_at_ms,
            updated_at_ms: completed_at_ms,
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_and_artifact(&operation, &artifact)?;
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        }) {
            Ok((operations, artifacts)) => {
                self.operations = operations;
                self.artifacts = artifacts;
                self.capcut_audit_notice = Some("Audit CapCut enregistré dans Opérations et résultats.".to_owned());
            }
            Err(error) => {
                self.capcut_audit_error = Some(format!("Rapport conservé à {} mais son enregistrement dans Opérations et résultats a échoué : {error}", self.capcut_audit_report_path.as_ref().map(|path| path.display().to_string()).unwrap_or_default()));
            }
        }
    }

    fn record_capcut_audit_failure(&mut self, context: &(String, String, String), error: &str, duration_ms: i64) {
        let (project_id, draft_id, project_title) = context;
        let completed_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("capcut-audit-{}", uuid::Uuid::new_v4()),
            project_id: project_id.clone(), draft_id: Some(draft_id.clone()), tool_id: "capcut".to_owned(),
            status: "failed".to_owned(), settings: json!({"action": "audit-transitions", "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id}), outputs: Value::Null,
            error: Some(error.to_owned()), created_at_ms: completed_at_ms.saturating_sub(duration_ms.max(0)),
            started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
            completed_at_ms: Some(completed_at_ms), duration_ms: Some(duration_ms.max(0)),
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_record(&operation)?;
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        }) {
            Ok((operations, artifacts)) => { self.operations = operations; self.artifacts = artifacts; }
            Err(save_error) => self.capcut_audit_error = Some(format!("{error} L’échec n’a pas pu être inscrit dans Opérations et résultats : {save_error}")),
        }
    }

    fn process_capcut_transition_script_result(&mut self, run: &Value) {
        let Some(script_id) = run.get("scriptId").and_then(Value::as_str) else { return; };
        if !matches!(script_id, "capcut.transitions-apply" | "capcut.transitions-remove-all" | "capcut.transitions-restore") { return; }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") { return; }
        let Some(run_id) = run.get("runId").and_then(Value::as_str) else { return; };
        let inputs = run.get("inputs").unwrap_or(&Value::Null);
        let project_id = inputs.get("projectId").and_then(Value::as_str)
            .or_else(|| run.get("projectId").and_then(Value::as_str)).unwrap_or_default();
        let draft_id = inputs.get("draftId").and_then(Value::as_str).unwrap_or_default();
        let project_title = inputs.get("projectTitle").and_then(Value::as_str).unwrap_or_default();
        if project_id.is_empty() || draft_id.is_empty() || project_title.is_empty() { return; }
        let operation_id = format!("capcut-transition-{run_id}");
        match Database::open().and_then(|database| database.has_operation(&operation_id, project_id, "capcut")) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => { self.capcut_audit_error = Some(format!("Impossible de vérifier l’historique des transitions CapCut : {error}")); return; }
        }
        let fallback_now_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let action = script_id.strip_prefix("capcut.transitions-").unwrap_or("unknown");
        let result = if status == "completed" { script_stdout_json(run) } else { None };
        let result_matches = result.as_ref().is_some_and(|value| {
            value.get("format").and_then(Value::as_str) == Some("track-content-capcut-transition-result-v1")
                && value.get("projectId").and_then(Value::as_str) == Some(project_id)
                && value.get("draftId").and_then(Value::as_str) == Some(draft_id)
                && value.get("projectTitle").and_then(Value::as_str) == Some(project_title)
        });
        let mut record_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms).unwrap_or(fallback_now_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms).unwrap_or(fallback_now_ms);
        let mut artifact_path = None;
        let mut artifact = None;
        let mut outputs = Value::Null;
        let mut loaded_report: Option<Value> = None;
        let mut result_verified = false;
        if status == "completed" && !result_matches {
            record_error = Some("L’exécution CapCut est terminée, mais son reçu ne correspond pas au projet et au brouillon liés.".to_owned());
        }
        if result_matches {
            let envelope = result.as_ref().expect("reçu CapCut vérifié");
            let reference = envelope.get("report");
            let storage_ref = reference.and_then(|item| item.get("storageRef")).and_then(Value::as_str).unwrap_or_default();
            let expected_hash = reference.and_then(|item| item.get("sha256")).and_then(Value::as_str).unwrap_or_default();
            let expected_size = reference.and_then(|item| item.get("sizeBytes")).and_then(Value::as_u64).unwrap_or(u64::MAX);
            let verified = (|| -> Result<(PathBuf, Vec<u8>, Value), String> {
                let path = local_desktop_artifact_path(storage_ref)?;
                let metadata = std::fs::symlink_metadata(&path).map_err(|error| format!("Impossible de vérifier le rapport CapCut : {error}"))?;
                if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() != expected_size || metadata.len() > 32 * 1024 * 1024 {
                    return Err("Le rapport des transitions n’est pas un fichier Desktop ordinaire de la taille annoncée.".to_owned());
                }
                let bytes = std::fs::read(&path).map_err(|error| format!("Impossible de lire le rapport des transitions : {error}"))?;
                let actual_hash = format!("{:x}", Sha256::digest(&bytes));
                if actual_hash != expected_hash { return Err("L’empreinte SHA-256 du rapport de transitions ne correspond pas au reçu.".to_owned()); }
                let report: Value = serde_json::from_slice(&bytes).map_err(|error| format!("Le rapport des transitions n’est pas un JSON valide : {error}"))?;
                if report.get("format").and_then(Value::as_str) != Some("track-content-capcut-transition-report-v1")
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id)
                    || report.get("draftId").and_then(Value::as_str) != Some(draft_id)
                    || report.get("projectTitle").and_then(Value::as_str) != Some(project_title)
                    || report.get("action").and_then(Value::as_str) != Some(action)
                { return Err("Le rapport détaillé ne correspond pas à l’action ou à la liaison CapCut active.".to_owned()); }
                Ok((path, bytes, report))
            })();
            match verified {
                Ok((path, bytes, report)) => {
                    let artifact_id = format!("{operation_id}-report");
                    let sha256 = format!("{:x}", Sha256::digest(&bytes));
                    let backup = envelope.get("backup").cloned().unwrap_or(Value::Null);
                    let summary = envelope.get("after").cloned().unwrap_or(Value::Null);
                    let storage_ref = path.to_string_lossy().into_owned();
                    outputs = json!({"artifactId": artifact_id, "storageRef": storage_ref, "sha256": sha256,
                        "backup": backup, "summary": summary});
                    artifact = Some(ArtifactRecord {
                        artifact_id, project_id: project_id.to_owned(), tool_id: "capcut".to_owned(), kind: "report".to_owned(),
                        name: format!("{}-transitions-{action}.json", project_title), mime_type: "application/json".to_owned(),
                        storage_ref, sha256, prompt: None,
                        metadata: json!({"action": action, "draftId": draft_id, "projectTitle": project_title, "backup": backup, "summary": summary}),
                        created_at_ms: completed_at_ms, updated_at_ms: completed_at_ms,
                    });
                    artifact_path = Some(path);
                    loaded_report = Some(report);
                    result_verified = true;
                }
                Err(error) => record_error = Some(error),
            }
        }
        let final_status = match status { "cancelled" => "cancelled", "completed" if result_verified => "completed", _ => "failed" };
        let operation = OperationRecord {
            operation_id, project_id: project_id.to_owned(), draft_id: Some(draft_id.to_owned()), tool_id: "capcut".to_owned(),
            status: final_status.to_owned(), settings: json!({"action": action, "scriptId": script_id, "explicitDesktopConfirmation": true}),
            inputs: inputs.clone(), outputs, error: record_error.clone(), created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms), completed_at_ms: Some(completed_at_ms), duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        let save = Database::open().and_then(|mut database| {
            if let Some(artifact) = artifact.as_ref() { database.save_operation_and_artifact(&operation, artifact)?; }
            else { database.save_operation_record(&operation)?; }
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        });
        match save {
            Ok((operations, artifacts)) => {
                self.operations = operations;
                self.artifacts = artifacts;
                if let Some(report) = loaded_report {
                    self.capcut_audit_report = Some(json!({"projectId": project_id, "projectTitle": project_title, "draftId": draft_id,
                        "summary": report.get("afterSummary").cloned().unwrap_or(Value::Null),
                        "audit": report.get("after").cloned().unwrap_or(Value::Null)}));
                }
                if final_status == "completed" { self.capcut_audit_notice = Some("Action de transitions terminée, vérifiée et enregistrée dans Opérations et résultats.".to_owned()); }
                else if let Some(error) = record_error { self.capcut_audit_error = Some(format!("{error} L’opération est visible dans l’historique.")); }
            }
            Err(error) => {
                self.capcut_audit_error = Some(format!("L’action CapCut n’a pas pu être inscrite dans SQLite : {error}{}", artifact_path.map(|path| format!(" Rapport conservé à {}.", path.display())).unwrap_or_default()));
            }
        }
    }

    fn request_capcut_cut_previews(&mut self, cut: u64) {
        if self.capcut_preview_loading { return; }
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else {
            self.capcut_preview_error = Some("Choisis un projet Desktop avant de demander un aperçu CapCut.".to_owned());
            return;
        };
        let draft_id = project.draft_id.clone().unwrap_or_default();
        if draft_id.is_empty() || self.draft_id != draft_id || project.capcut_title.as_deref() != Some(project.title.as_str()) {
            self.capcut_preview_error = Some("Aperçu bloqué : le draftId lié et les titres Studio/CapCut doivent correspondre exactement.".to_owned());
            return;
        }
        let started_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        self.capcut_preview_loading = true;
        self.capcut_preview_started_at = Some((Instant::now(), started_at_ms));
        self.capcut_preview_context = Some((self.project_id.clone(), draft_id.clone(), project.title.clone(), cut));
        self.capcut_preview_error = None;
        self.capcut_preview_paths = None;
        self.capcut_preview_textures = None;
        self.send_script_request("capcut.cut.preview", "capcut.cut.preview", json!({
            "project_id": self.project_id, "draft_id": draft_id, "project_title": project.title, "cut": cut,
        }));
    }

    fn capcut_preview_artifact(&self, result: &Value, side: &str, project_id: &str, cut: u64, operation_id: &str) -> Result<(ArtifactRecord, PathBuf), String> {
        let item = result.get(side).ok_or_else(|| format!("Le JPEG {side} manque dans le reçu d’aperçu."))?;
        let path = item.get("storageRef").and_then(Value::as_str).map(PathBuf::from)
            .ok_or_else(|| format!("La référence du JPEG {side} est absente."))?;
        let size = item.get("sizeBytes").and_then(Value::as_u64).ok_or_else(|| format!("La taille du JPEG {side} est absente."))?;
        let expected_sha = item.get("sha256").and_then(Value::as_str).unwrap_or_default();
        let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA est absent; l’aperçu ne peut pas être vérifié.".to_owned())?
            .join("TrackContent/Desktop").canonicalize()
            .map_err(|error| format!("Les données Desktop sont introuvables : {error}"))?;
        let canonical = path.canonicalize().map_err(|error| format!("Le JPEG {side} est introuvable : {error}"))?;
        if !canonical.starts_with(root.join("artifacts/capcut/previews")) || !canonical.is_file() {
            return Err(format!("Le JPEG {side} ne se trouve pas dans le stockage d’aperçus CapCut de Desktop."));
        }
        let metadata = std::fs::metadata(&canonical).map_err(|error| format!("Métadonnées du JPEG {side} indisponibles : {error}"))?;
        if size == 0 || size > 10 * 1024 * 1024 || metadata.len() != size {
            return Err(format!("La taille du JPEG {side} ne correspond pas au reçu ou dépasse 10 Mio."));
        }
        let bytes = std::fs::read(&canonical).map_err(|error| format!("Impossible de lire le JPEG {side} : {error}"))?;
        let actual_sha = format!("{:x}", Sha256::digest(&bytes));
        if expected_sha.len() != 64 || actual_sha != expected_sha {
            return Err(format!("L’empreinte SHA-256 du JPEG {side} ne correspond pas au reçu."));
        }
        let decoded = image::load_from_memory(&bytes).map_err(|error| format!("Le JPEG {side} est illisible : {error}"))?;
        let (width, height) = (decoded.width(), decoded.height());
        if width == 0 || height == 0 || u64::from(width).saturating_mul(u64::from(height)) > 24_000_000 {
            return Err(format!("Les dimensions du JPEG {side} dépassent la limite d’aperçu."));
        }
        let record = ArtifactRecord {
            artifact_id: format!("{operation_id}-{side}"), project_id: project_id.to_owned(), tool_id: "capcut".to_owned(),
            kind: "preview".to_owned(), name: format!("raccord-{cut:04}-{side}.jpg"), mime_type: "image/jpeg".to_owned(),
            storage_ref: canonical.display().to_string(), sha256: actual_sha, prompt: None,
            metadata: json!({"action": "preview-cut", "cut": cut, "side": side, "draftId": result.get("draftId"),
                "trackIndex": item.get("trackIndex"), "timeSeconds": item.get("timeSeconds"), "sizeBytes": size}),
            created_at_ms: 0, updated_at_ms: 0,
        };
        Ok((record, canonical))
    }

    fn record_capcut_preview_failure(&mut self, context: &(String, String, String, u64), error: &str, started_at_ms: i64) {
        let (project_id, draft_id, project_title, cut) = context;
        let completed_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("capcut-preview-{}", uuid::Uuid::new_v4()), project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()), tool_id: "capcut".to_owned(), status: "failed".to_owned(),
            settings: json!({"action": "preview-cut", "cut": cut, "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id, "cut": cut}), outputs: Value::Null,
            error: Some(error.to_owned()), created_at_ms: started_at_ms, started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms), duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_record(&operation)?;
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        }) {
            Ok((operations, artifacts)) => { self.operations = operations; self.artifacts = artifacts; }
            Err(save_error) => self.capcut_preview_error = Some(format!("{error} L’échec de l’aperçu n’a pas pu être inscrit dans l’historique : {save_error}")),
        }
    }

    fn record_capcut_preview_result(&mut self, result: &Value) {
        self.capcut_preview_loading = false;
        let context = self.capcut_preview_context.take();
        let started = self.capcut_preview_started_at.take();
        let Some((project_id, draft_id, project_title, cut)) = context else {
            self.capcut_preview_error = Some("Le reçu d’aperçu CapCut ne correspond à aucune demande active.".to_owned());
            return;
        };
        let Some((_, started_at_ms)) = started else {
            self.capcut_preview_error = Some("L’horodatage de départ de l’aperçu CapCut est absent.".to_owned());
            return;
        };
        let completed_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
        let matches = result.get("format").and_then(Value::as_str) == Some("track-content-capcut-cut-preview-v1")
            && result.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
            && result.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
            && result.get("projectTitle").and_then(Value::as_str) == Some(project_title.as_str())
            && result.get("cut").and_then(Value::as_u64) == Some(cut);
        let operation_id = format!("capcut-preview-{}", uuid::Uuid::new_v4());
        let verified = if matches {
            self.capcut_preview_artifact(result, "before", &project_id, cut, &operation_id)
                .and_then(|before| self.capcut_preview_artifact(result, "after", &project_id, cut, &operation_id).map(|after| (before, after)))
        } else { Err("Le reçu d’aperçu ne correspond pas au projet, au brouillon et au raccord demandés.".to_owned()) };
        match verified {
            Ok(((before, before_path), (after, after_path))) => {
                let track_index = before.metadata.get("trackIndex").cloned().unwrap_or(Value::Null);
                let outputs = json!({"cut": cut, "trackIndex": track_index,
                    "before": {"storageRef": before.storage_ref, "sha256": before.sha256, "sizeBytes": before.metadata.get("sizeBytes")},
                    "after": {"storageRef": after.storage_ref, "sha256": after.sha256, "sizeBytes": after.metadata.get("sizeBytes")}});
                let operation = OperationRecord {
                    operation_id: operation_id.clone(), project_id: project_id.clone(), draft_id: Some(draft_id.clone()),
                    tool_id: "capcut".to_owned(), status: "completed".to_owned(),
                    settings: json!({"action": "preview-cut", "cut": cut, "readOnly": true}),
                    inputs: json!({"projectTitle": project_title, "draftId": draft_id, "cut": cut}), outputs,
                    error: None, created_at_ms: started_at_ms, started_at_ms: Some(started_at_ms), completed_at_ms: Some(completed_at_ms),
                    duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
                };
                let mut before = before;
                let mut after = after;
                before.created_at_ms = completed_at_ms; before.updated_at_ms = completed_at_ms;
                after.created_at_ms = completed_at_ms; after.updated_at_ms = completed_at_ms;
                match Database::open().and_then(|mut database| {
                    database.save_operation_and_artifacts(&operation, &[before, after])?;
                    Ok((database.list_operations(&project_id)?, database.list_artifacts(&project_id)?))
                }) {
                    Ok((operations, artifacts)) => {
                        self.operations = operations; self.artifacts = artifacts;
                        self.capcut_preview_paths = Some((cut, before_path, after_path));
                        self.capcut_preview_textures = None;
                        self.capcut_preview_error = None;
                        self.capcut_audit_notice = Some(format!("Aperçus avant/après du raccord {cut} créés, vérifiés et enregistrés dans Opérations et résultats."));
                    }
                    Err(error) => {
                        self.capcut_preview_error = Some(format!("Les aperçus ont été générés mais leur enregistrement SQLite a échoué : {error}"));
                        self.record_capcut_preview_failure(&(project_id, draft_id, project_title, cut), &self.capcut_preview_error.clone().unwrap_or_default(), started_at_ms);
                    }
                }
            }
            Err(error) => {
                self.capcut_preview_error = Some(error.clone());
                self.record_capcut_preview_failure(&(project_id, draft_id, project_title, cut), &error, started_at_ms);
            }
        }
    }

    fn load_capcut_preview_textures(&mut self, ctx: &egui::Context) {
        let Some((cut, before_path, after_path)) = self.capcut_preview_paths.clone() else { return; };
        if self.capcut_preview_textures.as_ref().is_some_and(|(loaded, _, _)| *loaded == cut) { return; }
        let read_image = |path: &std::path::Path| -> Result<(egui::ColorImage, u32, u32), String> {
            let bytes = std::fs::read(path).map_err(|error| format!("Impossible de lire l’aperçu CapCut : {error}"))?;
            let decoded = image::load_from_memory(&bytes).map_err(|error| format!("Image d’aperçu CapCut illisible : {error}"))?.to_rgba8();
            let size = [decoded.width() as usize, decoded.height() as usize];
            Ok((egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw()), size[0] as u32, size[1] as u32))
        };
        let loaded = read_image(&before_path).and_then(|(before, _, _)| {
            read_image(&after_path).map(|(after, _, _)| (before, after))
        });
        match loaded {
            Ok((before, after)) => self.capcut_preview_textures = Some((cut,
                ctx.load_texture(format!("capcut-cut-{cut}-before"), before, egui::TextureOptions::LINEAR),
                ctx.load_texture(format!("capcut-cut-{cut}-after"), after, egui::TextureOptions::LINEAR))),
            Err(error) => self.capcut_preview_error = Some(error),
        }
    }

    fn capcut_templates_workspace(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Templates personnalisés de transitions").default_open(true).show(ui, |ui| {
            ui.label("Compose une séquence locale de 1 à 24 transitions. L’application passe toujours par le précontrôle puis une confirmation Desktop séparée.");
            let available = self.capcut_audit_report.as_ref()
                .and_then(|report| report.pointer("/audit/availableTransitions"))
                .and_then(Value::as_array).cloned().unwrap_or_default();
            let available = if available.is_empty() {
                crate::capcut_workspace::known_transition_slugs().iter().map(|slug| json!({"slug": slug, "name": slug})).collect::<Vec<_>>()
            } else { available };
            let transition_name = |slug: &str| available.iter()
                .find(|item| item.get("slug").and_then(Value::as_str) == Some(slug))
                .and_then(|item| item.get("name").and_then(Value::as_str)).unwrap_or(slug).to_owned();

            ui.horizontal_wrapped(|ui| {
                if ui.button("Nouveau template").clicked() {
                    self.capcut_editing_template_id.clear();
                    self.capcut_template_name.clear();
                    self.capcut_template_steps = vec!["fondu-panneau".to_owned()];
                    self.capcut_pending_template_delete.clear();
                }
                if ui.button("Importer JSON…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_title("Importer des templates CapCut")
                        .add_filter("JSON", &["json"]).pick_file() {
                        match std::fs::read_to_string(&path).map_err(|error| error.to_string())
                            .and_then(|raw| crate::capcut_workspace::parse_template_file(&raw)) {
                            Ok(imported) => {
                                let mut merged = self.capcut_templates.clone();
                                for item in imported {
                                    if let Some(existing) = merged.iter_mut().find(|existing| existing.id == item.id) { *existing = item; }
                                    else { merged.push(item); }
                                }
                                self.capcut_templates = merged;
                                self.save_capcut_templates();
                            }
                            Err(error) => self.capcut_audit_error = Some(format!("Import de template refusé : {error}")),
                        }
                    }
                }
                if ui.button("Exporter JSON…").clicked() {
                    match crate::capcut_workspace::serialize_template_file(&self.capcut_templates) {
                        Ok(raw) => if let Some(path) = rfd::FileDialog::new().set_title("Exporter les templates CapCut")
                            .set_file_name("capcut-transition-templates.json").save_file() {
                            match std::fs::write(&path, raw.as_bytes()) {
                                Ok(()) => self.capcut_audit_notice = Some(format!("{} template(s) exporté(s) : {}", self.capcut_templates.len(), path.display())),
                                Err(error) => self.capcut_audit_error = Some(format!("Écriture des templates impossible : {error}")),
                            }
                        },
                        Err(error) => self.capcut_audit_error = Some(error),
                    }
                }
            });

            if self.capcut_templates.is_empty() { ui.small("Aucun template personnalisé enregistré sur cet ordinateur."); }
            let templates = self.capcut_templates.clone();
            for template in templates {
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&template.name);
                        ui.label(format!("{} étape(s)", template.steps.len()));
                        if ui.button("Modifier").clicked() { self.edit_capcut_template(&template); }
                        if ui.button("Préparer l’application").clicked() { self.prepare_capcut_template_run(&template); }
                        if self.capcut_pending_template_delete == template.id {
                            if ui.button("Confirmer la suppression").clicked() {
                                self.capcut_templates.retain(|item| item.id != template.id);
                                self.capcut_pending_template_delete.clear();
                                if self.capcut_editing_template_id == template.id {
                                    self.capcut_editing_template_id.clear();
                                    self.capcut_template_name.clear();
                                    self.capcut_template_steps = vec!["fondu-panneau".to_owned()];
                                }
                                self.save_capcut_templates();
                            }
                            if ui.button("Annuler").clicked() { self.capcut_pending_template_delete.clear(); }
                        } else if ui.button("Supprimer…").clicked() { self.capcut_pending_template_delete = template.id.clone(); }
                    });
                    ui.small(template.steps.iter().map(|step| transition_name(step)).collect::<Vec<_>>().join(" → "));
                });
            }

            ui.separator();
            ui.label(if self.capcut_editing_template_id.is_empty() { "Créer un template" } else { "Modifier un template" });
            ui.horizontal(|ui| {
                ui.label("Nom");
                ui.add(egui::TextEdit::singleline(&mut self.capcut_template_name).desired_width(260.0).hint_text("Ex. Rythme doux"));
                ui.label(format!("{} / 24 transitions", self.capcut_template_steps.len()));
            });
            let mut remove_step = None;
            let current_steps = self.capcut_template_steps.clone();
            for (index, current) in current_steps.into_iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Étape {}", index + 1));
                    let current_name = transition_name(&current);
                    let mut selected = current;
                    egui::ComboBox::from_id_salt(("capcut-template-step", index)).selected_text(current_name).show_ui(ui, |ui| {
                        for transition in &available {
                            let Some(slug) = transition.get("slug").and_then(Value::as_str) else { continue; };
                            let name = transition.get("name").and_then(Value::as_str).unwrap_or(slug);
                            ui.selectable_value(&mut selected, slug.to_owned(), name);
                        }
                    });
                    if selected != self.capcut_template_steps[index] { self.capcut_template_steps[index] = selected; }
                    if ui.add_enabled(self.capcut_template_steps.len() > 1, egui::Button::new("Retirer")).clicked() { remove_step = Some(index); }
                });
            }
            if let Some(index) = remove_step { self.capcut_template_steps.remove(index); }
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(self.capcut_template_steps.len() < 24, egui::Button::new("Ajouter une étape")).clicked() {
                    let slug = self.script_inputs.get("transitionSlug").cloned().unwrap_or_else(|| "fondu-panneau".to_owned());
                    self.capcut_template_steps.push(slug);
                }
                if ui.button(if self.capcut_editing_template_id.is_empty() { "Enregistrer le template" } else { "Enregistrer les modifications" }).clicked() {
                    let name = self.capcut_template_name.trim().to_owned();
                    if name.is_empty() || name.chars().count() > 120 {
                        self.capcut_audit_error = Some("Saisis un nom de template de 1 à 120 caractères.".to_owned());
                    } else {
                        let template = crate::capcut_workspace::CapcutTransitionTemplate {
                            id: if self.capcut_editing_template_id.is_empty() { format!("custom-{}", uuid::Uuid::new_v4()) } else { self.capcut_editing_template_id.clone() },
                            name: name.clone(), steps: self.capcut_template_steps.clone(),
                        };
                        if let Some(existing) = self.capcut_templates.iter_mut().find(|item| item.id == template.id) { *existing = template.clone(); }
                        else { self.capcut_templates.push(template.clone()); }
                        self.capcut_editing_template_id = template.id;
                        self.save_capcut_templates();
                    }
                }
            });
        });
    }

    fn ensure_capcut_workspace_loaded(&mut self) {
        if !self.capcut_templates_loaded {
            self.capcut_templates_loaded = true;
            match Database::open().and_then(|database| database.setting_text("capcut_custom_templates")) {
                Ok(Some(raw)) => match crate::capcut_workspace::parse_stored_templates(&raw) {
                    Ok(templates) => self.capcut_templates = templates,
                    Err(error) => self.capcut_audit_error = Some(error),
                },
                Ok(None) => {},
                Err(error) => self.capcut_audit_error = Some(format!("Impossible de charger les templates CapCut locaux : {error}")),
            }
        }
        let scope = format!("capcut_cut_notes:{}:{}", self.project_id, self.draft_id);
        if self.capcut_notes_scope != scope {
            self.capcut_notes_scope = scope.clone();
            self.capcut_cut_notes.clear();
            self.capcut_cut_note.clear();
            self.capcut_cut_selected = 1;
            if !self.project_id.is_empty() && !self.draft_id.is_empty() {
                match Database::open().and_then(|database| database.setting_text(&scope)) {
                    Ok(Some(raw)) => match serde_json::from_str::<BTreeMap<u64, String>>(&raw) {
                        Ok(notes) => self.capcut_cut_notes = notes,
                        Err(error) => self.capcut_audit_error = Some(format!("Les remarques CapCut locales sont illisibles : {error}")),
                    },
                    Ok(None) => {},
                    Err(error) => self.capcut_audit_error = Some(format!("Impossible de charger les remarques CapCut : {error}")),
                }
            }
            self.capcut_cut_note = self.capcut_cut_notes.get(&self.capcut_cut_selected).cloned().unwrap_or_default();
        }
    }

    fn save_capcut_templates(&mut self) {
        let templates = match crate::capcut_workspace::validate_templates(self.capcut_templates.clone()) {
            Ok(templates) => templates,
            Err(error) => { self.capcut_audit_error = Some(error); return; }
        };
        let raw = match serde_json::to_string(&templates) {
            Ok(raw) => raw,
            Err(error) => { self.capcut_audit_error = Some(format!("Impossible de préparer les templates CapCut : {error}")); return; }
        };
        match Database::open().and_then(|mut database| database.set_setting_text("capcut_custom_templates", &raw)) {
            Ok(()) => {
                self.capcut_templates = templates;
                self.capcut_audit_error = None;
                self.capcut_audit_notice = Some("Templates CapCut enregistrés sur cet ordinateur.".to_owned());
            }
            Err(error) => self.capcut_audit_error = Some(format!("Les templates n’ont pas été enregistrés : {error}")),
        }
    }

    fn save_capcut_cut_note(&mut self) {
        let cut = self.capcut_cut_selected;
        let value = self.capcut_cut_note.trim().to_owned();
        if value.is_empty() { self.capcut_cut_notes.remove(&cut); }
        else { self.capcut_cut_notes.insert(cut, value); }
        let raw = match serde_json::to_string(&self.capcut_cut_notes) {
            Ok(raw) => raw,
            Err(error) => { self.capcut_audit_error = Some(format!("Impossible de préparer la remarque CapCut : {error}")); return; }
        };
        match Database::open().and_then(|mut database| database.set_setting_text(&self.capcut_notes_scope, &raw)) {
            Ok(()) => {
                self.capcut_audit_error = None;
                self.capcut_audit_notice = Some(format!("Remarque du raccord {cut} enregistrée pour ce projet et ce brouillon."));
            }
            Err(error) => self.capcut_audit_error = Some(format!("La remarque du raccord {cut} n’a pas été enregistrée : {error}")),
        }
    }

    fn edit_capcut_template(&mut self, template: &crate::capcut_workspace::CapcutTransitionTemplate) {
        self.capcut_editing_template_id = template.id.clone();
        self.capcut_template_name = template.name.clone();
        self.capcut_template_steps = template.steps.clone();
    }

    fn prepare_capcut_template_run(&mut self, template: &crate::capcut_workspace::CapcutTransitionTemplate) {
        self.module_action_id = "capcut.transitions-plan".to_owned();
        self.script_selected_id = "capcut.transitions-plan".to_owned();
        self.script_inputs.clear();
        self.script_inputs.insert("targetAction".to_owned(), "apply".to_owned());
        self.script_inputs.insert("transitionSequence".to_owned(), serde_json::to_string(&template.steps).unwrap_or_else(|_| "[]".to_owned()));
        self.script_plan = None;
        self.script_write_confirmed = false;
        self.capcut_audit_notice = Some(format!("Template « {} » chargé dans le précontrôle. Vérifie le plan puis confirme l’écriture séparément.", template.name));
    }

    fn ensure_motion_workspace_loaded(&mut self) {
        if self.motion_workspace.loaded_project_id == self.project_id { return; }
        self.motion_workspace.loaded_project_id = self.project_id.clone();
        self.motion_workspace.pending_import = None;
        self.motion_workspace.error = None;
        self.motion_workspace.notice = None;
        self.motion_workspace.last_export_path = None;
        self.motion_workspace.playing_since = None;
        self.motion_workspace.preview_progress = 0.0;
        if self.project_id.is_empty() {
            self.motion_workspace.expected_revision = 0;
            self.motion_workspace.snapshot = Some(crate::motion::MotionSnapshot::empty(""));
            return;
        }
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id) else {
            self.motion_workspace.expected_revision = 0;
            self.motion_workspace.snapshot = Some(crate::motion::MotionSnapshot::empty(&self.project_id));
            self.motion_workspace.error = Some("Le projet natif actif n’est pas chargé dans la bibliothèque Desktop.".to_owned());
            return;
        };
        self.motion_workspace.expected_revision = project.current_revision;
        let key = format!("motion-snapshot:{}", self.project_id);
        match Database::open().and_then(|database| database.setting_text(&key)) {
            Ok(Some(raw)) => match serde_json::from_str::<crate::motion::MotionSnapshot>(&raw)
                .and_then(|snapshot| {
                    snapshot.validate(&self.project_id).map_err(|error| serde_json::Error::io(std::io::Error::new(std::io::ErrorKind::InvalidData, error)))?;
                    Ok(snapshot)
                }) {
                Ok(snapshot) => self.motion_workspace.snapshot = Some(snapshot),
                Err(error) => {
                    self.motion_workspace.snapshot = Some(crate::motion::MotionSnapshot::empty(&self.project_id));
                    self.motion_workspace.error = Some(format!("Brouillon Motion enregistré illisible : {error}"));
                }
            },
            Ok(None) => self.motion_workspace.snapshot = Some(crate::motion::MotionSnapshot::empty(&self.project_id)),
            Err(error) => {
                self.motion_workspace.snapshot = Some(crate::motion::MotionSnapshot::empty(&self.project_id));
                self.motion_workspace.error = Some(error);
            }
        }
    }

    fn persist_motion_snapshot(&mut self) {
        let Some(snapshot) = self.motion_workspace.snapshot.as_ref() else { return; };
        if let Err(error) = snapshot.validate(&self.project_id) {
            self.motion_workspace.error = Some(error);
            return;
        }
        let serialized = match serde_json::to_string(snapshot) {
            Ok(serialized) => serialized,
            Err(error) => { self.motion_workspace.error = Some(format!("Impossible de sérialiser le brouillon Motion : {error}")); return; }
        };
        let key = format!("motion-snapshot:{}", self.project_id);
        match Database::open().and_then(|mut database| database.set_setting_text(&key, &serialized)) {
            Ok(()) => self.motion_workspace.error = None,
            Err(error) => self.motion_workspace.error = Some(error),
        }
    }

    fn import_motion_configuration(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_title("Importer une configuration Motion").add_filter("JSON", &["json"]).pick_file() else { return; };
        let result = std::fs::metadata(&path).map_err(|error| format!("Impossible de lire la configuration : {error}"))
            .and_then(|metadata| {
                if metadata.len() > 2 * 1024 * 1024 { return Err("La configuration Motion dépasse la limite de 2 Mio.".to_owned()); }
                std::fs::read(&path).map_err(|error| format!("Impossible de lire la configuration : {error}"))
            })
            .and_then(|bytes| crate::motion::import_configuration(&bytes, &self.project_id));
        match result {
            Ok((snapshot, needs_media_relink)) => {
                self.motion_workspace.pending_import = Some(snapshot);
                self.motion_workspace.error = None;
                self.motion_workspace.notice = Some(if needs_media_relink {
                    "Aperçu prêt. Les noms de médias de l’ancien export web sont conservés; resélectionnez les fichiers locaux avant le rendu.".to_owned()
                } else { "Aperçu de configuration prêt; confirmez pour remplacer le brouillon Motion de ce projet.".to_owned() });
            }
            Err(error) => self.motion_workspace.error = Some(error),
        }
    }

    fn export_motion_configuration(&mut self) {
        let Some(snapshot) = self.motion_workspace.snapshot.clone() else { return; };
        let request = crate::motion::MotionExportRequest {
            schema_version: 1, project_id: self.project_id.clone(), expected_revision: self.motion_workspace.expected_revision, snapshot,
        };
        match crate::motion::save_outputs(&request) {
            Ok(saved) => {
                let path = saved.result_dir.join(&saved.artifact.name);
                self.motion_workspace.last_export_path = Some(path.clone());
                self.motion_workspace.error = None;
                self.motion_workspace.notice = Some(format!("Configuration sauvegardée comme artefact {} · SHA-256 {}.", saved.artifact.artifact_id, &saved.artifact.sha256[..12]));
                self.refresh_operations();
            }
            Err(error) => self.motion_workspace.error = Some(format!("L’export Motion a échoué : {error}")),
        }
    }

    fn import_motion_media(&mut self, kind: &str) {
        let filter = match kind { "image" => ("Images", vec!["png", "jpg", "jpeg", "webp"]), "video" => ("Vidéos", vec!["mp4", "mov", "webm"]), _ => ("Audio", vec!["mp3", "wav", "m4a", "flac"]) };
        let Some(path) = rfd::FileDialog::new().set_title(format!("Ajouter un média Motion · {kind}")).add_filter(filter.0, &filter.1).pick_file() else { return; };
        let result = copy_motion_asset(&path, &self.project_id, kind);
        match result {
            Ok(asset) => {
                if let Some(snapshot) = self.motion_workspace.snapshot.as_mut() {
                    if let Some(draft) = snapshot.selected_draft_mut() {
                        match kind { "image" => draft.image = Some(asset.clone()), "video" => draft.video = Some(asset.clone()), _ => draft.audio = Some(asset.clone()) }
                    }
                }
                self.motion_workspace.notice = Some(format!("Média copié dans Desktop · {} · SHA-256 {}.", asset.name, &asset.sha256[..12]));
                self.motion_workspace.error = None;
                self.persist_motion_snapshot();
            }
            Err(error) => self.motion_workspace.error = Some(error),
        }
    }

    fn tick_motion_preview(&mut self, ctx: &egui::Context) {
        let Some(started) = self.motion_workspace.playing_since else { return; };
        let duration = self.motion_workspace.snapshot.as_ref().and_then(|snapshot| snapshot.selected_draft()).map(|draft| draft.duration as f64).unwrap_or(1.0).max(0.1);
        let elapsed = started.elapsed().as_secs_f64();
        self.motion_workspace.preview_progress = (elapsed / duration).clamp(0.0, 1.0) as f32;
        if elapsed >= duration { self.motion_workspace.playing_since = None; }
        else { ctx.request_repaint_after(Duration::from_millis(16)); }
    }

    fn motion_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_motion_workspace_loaded();
        let project_id = self.project_id.clone();
        let draft_id = self.draft_id.clone();
        let mut persist = false;
        let mut do_export = false;
        let mut do_import = false;
        let mut confirm_import = false;
        let mut cancel_import = false;
        let mut pick_media: Option<&'static str> = None;
        let workspace = &mut self.motion_workspace;
        ui.heading("Motion Studio");
        ui.label("Éditeur natif · brouillon isolé par projectId · 53 séquences · médias conservés dans Desktop");
        ui.label(format!("projectId : {} · draftId CapCut : {}", if project_id.is_empty() { "aucun" } else { project_id.as_str() }, if draft_id.is_empty() { "aucun" } else { draft_id.as_str() }));
        if project_id.is_empty() {
            ui.colored_label(egui::Color32::YELLOW, "Sélectionnez un projet natif pour créer ou reprendre un brouillon Motion.");
            return;
        }
        if let Some(error) = &workspace.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &workspace.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if let Some(path) = workspace.last_export_path.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Dernier résultat : {}", path.display()));
                if ui.button("Copier le JSON").clicked() {
                    match std::fs::read_to_string(&path) {
                        Ok(raw) if raw.len() <= 4 * 1024 * 1024 => { ui.ctx().copy_text(raw); workspace.notice = Some("JSON Motion copié dans le presse-papiers.".to_owned()); }
                        Ok(_) => workspace.error = Some("Le JSON dépasse la limite de copie de 4 Mio; utilisez le fichier d’artefact.".to_owned()),
                        Err(error) => workspace.error = Some(format!("Impossible de lire l’artefact Motion : {error}")),
                    }
                }
                if ui.button("Ouvrir le dossier du résultat").clicked() {
                    if let Some(parent) = path.parent() {
                        if let Err(error) = Command::new("explorer.exe").arg(parent).spawn() { workspace.error = Some(format!("Impossible d’ouvrir le dossier du résultat : {error}")); }
                    }
                }
            });
        }
        let Some(snapshot) = workspace.snapshot.as_mut() else { ui.colored_label(egui::Color32::LIGHT_RED, "Le brouillon Motion n’a pas pu être chargé."); return; };
        ui.horizontal_wrapped(|ui| {
            if ui.button("Preset pro · Maison 5 s").clicked() {
                let _ = snapshot.select("house-5s-pro"); snapshot.format = "9:16".to_owned(); snapshot.montage = vec!["house-5s-pro".to_owned()]; snapshot.active_view = "editor".to_owned(); persist = true;
            }
            if ui.selectable_label(snapshot.active_view == "editor", "Éditeur de séquence").clicked() { snapshot.active_view = "editor".to_owned(); persist = true; }
            if ui.selectable_label(snapshot.active_view == "montage", format!("Montage · {}", snapshot.montage.len())).clicked() { snapshot.active_view = "montage".to_owned(); persist = true; }
            egui::ComboBox::from_id_salt("motion-format").selected_text(&snapshot.format).show_ui(ui, |ui| {
                for format in &crate::motion::catalog().formats { if ui.selectable_value(&mut snapshot.format, format.clone(), format).changed() { persist = true; } }
            });
            if ui.button("Importer une configuration").clicked() { do_import = true; }
            if ui.button("Exporter la configuration").clicked() { do_export = true; }
        });
        ui.separator();
        ui.horizontal(|ui| { ui.label("Rechercher une animation"); persist |= ui.text_edit_singleline(&mut workspace.search).changed(); });
        let query = workspace.search.trim().to_lowercase();
        let families: Vec<String> = crate::motion::catalog().sequences.iter().map(|item| item.family.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        egui::ScrollArea::horizontal().max_height(92.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| for family in &families {
                let mut header = false;
                for sequence in crate::motion::catalog().sequences.iter().filter(|item| item.family == *family) {
                    if !query.is_empty() && !format!("{} {} {}", sequence.title, sequence.family, sequence.description).to_lowercase().contains(&query) { continue; }
                    if !header { ui.separator(); ui.strong(family); header = true; }
                    if ui.selectable_label(snapshot.selected_key == sequence.key, &sequence.title).clicked() { let _ = snapshot.select(&sequence.key); persist = true; }
                }
            });
        });

        if snapshot.active_view == "montage" {
            ui.heading("Montage de séquences");
            let montage_items = snapshot.montage.clone();
            ui.horizontal_wrapped(|ui| for (index, key) in montage_items.iter().enumerate() {
                if let Some(sequence) = crate::motion::sequence(key) {
                    let title = sequence.title.clone();
                    let duration = snapshot.drafts.get(key).map(|draft| draft.duration).unwrap_or(sequence.duration);
                    let item_label = format!("{:02} · {} · {:.1} s", index + 1, title, duration);
                    let item_key = key.clone();
                    ui.group(|ui| {
                        if ui.button(item_label).clicked() {
                            let _ = snapshot.select(&item_key); snapshot.active_view = "editor".to_owned(); persist = true;
                        }
                        ui.horizontal(|ui| {
                            if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() { snapshot.montage.swap(index, index - 1); persist = true; }
                            if ui.add_enabled(index + 1 < snapshot.montage.len(), egui::Button::new("↓")).clicked() { snapshot.montage.swap(index, index + 1); persist = true; }
                            if ui.add_enabled(snapshot.montage.len() > 1, egui::Button::new("Retirer")).clicked() { snapshot.montage.remove(index); persist = true; }
                        });
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ajouter la séquence sélectionnée au montage").clicked() && !snapshot.selected_key.is_empty() && snapshot.montage.len() < 100 {
                    snapshot.montage.push(snapshot.selected_key.clone()); persist = true;
                }
                ui.label(format!("Durée totale : {:.1} s", snapshot.montage.iter().map(|key| snapshot.drafts.get(key).map(|draft| draft.duration).or_else(|| crate::motion::sequence(key).map(|item| item.duration)).unwrap_or_default()).sum::<f32>()));
            });
        } else if let Some(sequence) = snapshot.selected_sequence().cloned() {
            let selected_key = snapshot.selected_key.clone();
            let snapshot_format = snapshot.format.clone();
            ui.horizontal_wrapped(|ui| {
                if ui.button("+ Ajouter au montage").clicked() && snapshot.montage.len() < 100 { snapshot.montage.push(selected_key.clone()); persist = true; }
                if ui.button("Lire / rejouer").clicked() { workspace.preview_progress = 0.0; workspace.playing_since = Some(Instant::now()); }
                if workspace.playing_since.is_some() {
                    if ui.button("Pause").clicked() { workspace.playing_since = None; }
                } else if workspace.preview_progress < 1.0 && workspace.preview_progress > 0.0 && ui.button("Reprendre").clicked() {
                    let duration = snapshot.selected_draft().map(|draft| draft.duration as f64).unwrap_or(3.0).max(0.1);
                    workspace.playing_since = Instant::now().checked_sub(Duration::from_secs_f64(duration * workspace.preview_progress as f64));
                }
                ui.label(format!("Scène : {} · {:.1} s", sequence.title, snapshot.selected_draft().map(|draft| draft.duration).unwrap_or(sequence.duration)));
            });
            if let Some(draft) = snapshot.selected_draft_mut() {
                ui.group(|ui| {
                    ui.heading("Aperçu animé natif");
                    paint_motion_preview(ui, &sequence, draft, workspace.preview_progress);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Format {} · style {}/6 · mouvement {} · intensité {}%", snapshot_format, draft.style_variant, draft.animation_mode, draft.intensity));
                        ui.label("Aperçu egui des textes, couleurs, format et timing; la composition spécialisée de chaque WebM reste à porter.");
                    });
                });
                ui.columns(2, |columns| {
                    columns[0].group(|ui| {
                        ui.heading("Contenu et médias");
                        for (key, label, multiline) in crate::motion::sequence_fields(&sequence.key) {
                            let value = draft.values.entry(key.to_owned()).or_default();
                            ui.label(label);
                            if multiline { persist |= ui.add_sized([ui.available_width(), 64.0], egui::TextEdit::multiline(value)).changed(); }
                            else { persist |= ui.text_edit_singleline(value).changed(); }
                        }
                        if sequence.key == "house-5s-pro" && ui.button(format!("{} vidéo réelle (5 s)", draft.video.as_ref().map(|asset| asset.name.as_str()).unwrap_or("Choisir vidéo"))).clicked() { pick_media = Some("video"); }
                        if matches!(sequence.key.as_str(), "house-5s-pro" | "image-markers" | "before-after" | "split-image-text" | "card-neon" | "card-soft") && ui.button(format!("{}", draft.image.as_ref().map(|asset| format!("Image · {}", asset.name)).unwrap_or_else(|| "Ajouter une image".to_owned()))).clicked() { pick_media = Some("image"); }
                        if ui.button(format!("{}", draft.audio.as_ref().map(|asset| format!("Audio · {}", asset.name)).unwrap_or_else(|| "Ajouter une piste audio".to_owned()))).clicked() { pick_media = Some("audio"); }
                    });
                    columns[1].group(|ui| {
                        ui.heading("Style et timing");
                        ui.horizontal_wrapped(|ui| { ui.label("Variante"); for variant in 1..=6 { if ui.selectable_value(&mut draft.style_variant, variant, variant.to_string()).changed() { persist = true; } } });
                        egui::ComboBox::from_id_salt("motion-palette").selected_text(&crate::motion::catalog().palettes[draft.palette_index].name).show_ui(ui, |ui| {
                            for (index, palette) in crate::motion::catalog().palettes.iter().enumerate() {
                                if ui.selectable_value(&mut draft.palette_index, index, &palette.name).changed() {
                                    draft.background_color = palette.background.clone(); draft.accent_color = palette.colors[0].clone(); draft.secondary_color = palette.colors[3].clone(); persist = true;
                                }
                            }
                        });
                        egui::ComboBox::from_id_salt("motion-font").selected_text(&draft.font).show_ui(ui, |ui| for font in &crate::motion::catalog().fonts { if ui.selectable_value(&mut draft.font, font.clone(), font).changed() { persist = true; } });
                        egui::ComboBox::from_id_salt("motion-background-mode").selected_text(&draft.background_mode).show_ui(ui, |ui| for mode in &crate::motion::catalog().background_modes { if ui.selectable_value(&mut draft.background_mode, mode.clone(), mode).changed() { draft.transparent = mode == "transparent"; persist = true; } });
                        egui::ComboBox::from_id_salt("motion-animation-mode").selected_text(&draft.animation_mode).show_ui(ui, |ui| for mode in &crate::motion::catalog().animation_modes { if ui.selectable_value(&mut draft.animation_mode, mode.clone(), mode).changed() { persist = true; } });
                        ui.horizontal(|ui| { ui.label("Fond"); let mut color = parse_hex_color(&draft.background_color).unwrap_or(egui::Color32::BLACK); if ui.color_edit_button_srgba(&mut color).changed() { draft.background_color = format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()); persist = true; } });
                        ui.horizontal(|ui| { ui.label("Accent"); let mut color = parse_hex_color(&draft.accent_color).unwrap_or(egui::Color32::WHITE); if ui.color_edit_button_srgba(&mut color).changed() { draft.accent_color = format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()); persist = true; } });
                        ui.horizontal(|ui| { ui.label("Secondaire"); let mut color = parse_hex_color(&draft.secondary_color).unwrap_or(egui::Color32::WHITE); if ui.color_edit_button_srgba(&mut color).changed() { draft.secondary_color = format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()); persist = true; } });
                        ui.horizontal(|ui| { ui.label("Durée"); persist |= ui.add(egui::Slider::new(&mut draft.duration, 1.0..=8.0).suffix(" s")).changed(); });
                        ui.horizontal(|ui| { ui.label("Intensité"); persist |= ui.add(egui::Slider::new(&mut draft.intensity, 10..=100).suffix("%")).changed(); });
                        persist |= ui.checkbox(&mut draft.transparent, "Exporter avec fond transparent").changed();
                        if draft.transparent { draft.background_mode = "transparent".to_owned(); }
                        if ui.button("Réinitialiser les réglages de cette scène").clicked() { *draft = crate::motion::MotionSceneDraft::for_sequence(&sequence); persist = true; }
                    });
                });
            }
        } else {
            ui.group(|ui| { ui.heading("Aucune séquence active"); ui.label("Recherchez dans la bibliothèque puis choisissez l’une des 53 animations."); });
        }
        let pending_import_preview = workspace.pending_import.clone();
        if let Some(snapshot) = pending_import_preview.as_ref() {
            ui.separator();
            ui.group(|ui| {
                ui.heading("Aperçu de l’import");
                ui.label(format!("Projet {} · séquence {} · format {} · {} entrée(s) de montage", snapshot.project_id, snapshot.selected_sequence().map(|item| item.title.as_str()).unwrap_or("aucune"), snapshot.format, snapshot.montage.len()));
                ui.horizontal(|ui| {
                    if ui.button("Confirmer et remplacer le brouillon courant").clicked() { confirm_import = true; }
                    if ui.button("Annuler").clicked() { cancel_import = true; }
                });
            });
        }
        if cancel_import { workspace.pending_import = None; }
        let imported_snapshot = if confirm_import { workspace.pending_import.take() } else { None };
        let _ = workspace;
        if persist { self.persist_motion_snapshot(); }
        if do_import { self.import_motion_configuration(); }
        if do_export { self.export_motion_configuration(); }
        if let Some(imported) = imported_snapshot {
            self.motion_workspace.snapshot = Some(imported);
            self.persist_motion_snapshot();
            self.motion_workspace.notice = Some("Configuration importée et sauvegardée dans SQLite pour ce projet.".to_owned());
        }
        if let Some(kind) = pick_media { self.import_motion_media(kind); }
        ui.separator();
        ui.label("Le Studio vidéo par templates Remotion et le rendu WebM du Studio général restent à porter. Les commandes d’overlay ci-dessous sont les moteurs natifs déjà raccordés.");
        self.render_module_action_shortcuts(ui, "motion");
    }

    fn capcut_module_screen(&mut self, ui: &mut egui::Ui) {
        self.load_capcut_preview_textures(ui.ctx());
        self.ensure_capcut_workspace_loaded();
        let active = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            !self.project_id.is_empty()
                && !self.draft_id.is_empty()
                && project.draft_id.as_deref() == Some(self.draft_id.as_str())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Transitions CapCut");
        ui.label("Audite les raccords et les transitions du brouillon CapCut lié avant de choisir une action de montage.");
        ui.group(|ui| {
            ui.label(egui::RichText::new("Projet et brouillon liés").strong());
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { self.project_id.as_str() }));
            ui.label(format!("draftId : {}", if self.draft_id.is_empty() { "aucune liaison" } else { self.draft_id.as_str() }));
            if let Some(project) = &active {
                ui.small(format!("Titre Studio : {} · titre CapCut : {}", project.title, project.capcut_title.as_deref().unwrap_or("non lié")));
            }
            if !link_ready {
                ui.colored_label(egui::Color32::YELLOW, "L’audit exige un draftId lié et des titres Studio/CapCut strictement identiques.");
            }
            ui.horizontal(|ui| {
                if ui.button("Changer de projet actif…").clicked() { self.screen = Screen::Projects; }
                if ui.add_enabled(link_ready && !self.capcut_audit_loading, egui::Button::new(if self.capcut_audit_loading { "Audit en cours…" } else { "Auditer le brouillon lié" })).clicked() {
                    self.request_capcut_audit();
                }
            });
        });

        if let Some(error) = &self.capcut_audit_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.capcut_audit_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if self.capcut_audit_loading { ui.spinner(); ui.label("Lecture des miroirs CapCut et calcul de la couverture des raccords…"); }

        let report = self.capcut_audit_report.clone();
        let report_matches_active = report.as_ref().is_some_and(|report| {
            active.as_ref().is_some_and(|project| {
                report.get("projectId").and_then(Value::as_str) == Some(project.project_id.as_str())
                    && report.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
                    && report.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            })
        });
        if report.is_some() && !report_matches_active {
            ui.small("Un audit d’un autre projet reste disponible dans Opérations et résultats.");
        }
        if report_matches_active {
            if let Some(report) = report {
                let audit = report.get("audit").cloned().unwrap_or(Value::Null);
                let summary = report.get("summary").cloned().unwrap_or(Value::Null);
                ui.add_space(8.0);
                ui.heading(format!("{} · audit en lecture seule", summary.get("name").and_then(Value::as_str).unwrap_or("Brouillon CapCut")));
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Durée : {:.2} s", summary.get("duration").and_then(Value::as_f64).unwrap_or(0.0)));
                    ui.label(format!("Cadence : {:.2} i/s", summary.get("fps").and_then(Value::as_f64).unwrap_or(0.0)));
                    ui.label(format!("Pistes vidéo : {}", summary.get("videoTrackCount").and_then(Value::as_u64).unwrap_or(0)));
                    ui.label(format!("Raccords : {}", summary.get("cutCount").and_then(Value::as_u64).unwrap_or(0)));
                    ui.label(format!("Références transition : {}", summary.get("transitionRefCount").and_then(Value::as_u64).unwrap_or(0)));
                    ui.label(format!("Miroirs : {}", if summary.get("mirrorsInSync").and_then(Value::as_bool) == Some(true) { "synchronisés" } else { "à vérifier" }));
                    ui.label(format!("CapCut : {}", if summary.get("capcutOpen").and_then(Value::as_bool) == Some(true) { "ouvert" } else { "fermé ou non détecté" }));
                });

                if let Some(guardrails) = audit.get("guardrails").and_then(Value::as_array) {
                    ui.horizontal_wrapped(|ui| {
                        for item in guardrails {
                            let passed = item.get("passed").and_then(Value::as_bool) == Some(true);
                            ui.colored_label(if passed { egui::Color32::LIGHT_GREEN } else { egui::Color32::YELLOW },
                                format!("{} {}", if passed { "✓" } else { "!" }, item.get("label").and_then(Value::as_str).unwrap_or("Contrôle")));
                        }
                    });
                }

                egui::CollapsingHeader::new("Couverture par piste vidéo").default_open(true).show(ui, |ui| {
                    if let Some(tracks) = audit.get("tracks").and_then(Value::as_array) {
                        egui::Grid::new("native-capcut-audit-tracks").striped(true).show(ui, |ui| {
                            for heading in ["Piste", "Plans", "Raccords", "Transitions", "Couverture"] { ui.strong(heading); }
                            ui.end_row();
                            for track in tracks {
                                ui.label(track.get("name").and_then(Value::as_str).unwrap_or("Piste vidéo"));
                                ui.label(track.get("segmentCount").and_then(Value::as_u64).unwrap_or(0).to_string());
                                ui.label(track.get("cutCount").and_then(Value::as_u64).unwrap_or(0).to_string());
                                ui.label(track.get("transitionCount").and_then(Value::as_u64).unwrap_or(0).to_string());
                                ui.label(format!("{} %", track.get("coveragePercent").and_then(Value::as_u64).unwrap_or(0)));
                                ui.end_row();
                            }
                        });
                    }
                });

                egui::CollapsingHeader::new("Transitions détectées et bibliothèque locale").show(ui, |ui| {
                    if let Some(transitions) = audit.get("transitions").and_then(Value::as_array) {
                        for transition in transitions {
                            ui.label(format!("{} · {} occurrence(s) · {} · {}", transition.get("name").and_then(Value::as_str).unwrap_or("Transition sans nom"),
                                transition.get("occurrences").and_then(Value::as_u64).unwrap_or(0),
                                transition.get("category").and_then(Value::as_str).unwrap_or("Autre"),
                                if transition.get("local").and_then(Value::as_bool) == Some(true) { "fichier local" } else { "ressource distante ou non résolue" }));
                        }
                    }
                    if let Some(categories) = summary.get("categoryCounts").and_then(Value::as_object) {
                        for (category, count) in categories { ui.small(format!("{category} : {}", count.as_u64().unwrap_or(0))); }
                    }
                });

                egui::CollapsingHeader::new("Raccords détectés et suggestions").show(ui, |ui| {
                    if let Some(cuts) = audit.get("cuts").and_then(Value::as_array) {
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for cut in cuts {
                                let number = cut.get("number").and_then(Value::as_u64).unwrap_or(0);
                                let at = cut.get("atSeconds").and_then(Value::as_f64).unwrap_or(0.0);
                                let names = cut.get("transitions").and_then(Value::as_array).into_iter().flatten()
                                    .filter_map(|item| item.get("name").and_then(Value::as_str)).collect::<Vec<_>>();
                                ui.label(format!("Raccord {number} · {at:.3} s · {}", if names.is_empty() { "coupe franche".to_owned() } else { names.join(" · ") }));
                            }
                        });
                    }
                    if let Some(suggestions) = audit.get("suggestions").and_then(Value::as_array) {
                        ui.separator();
                        for suggestion in suggestions {
                            ui.label(format!("{} · adéquation {} % · {} raccord(s)", suggestion.get("name").and_then(Value::as_str).unwrap_or("Suggestion"),
                                suggestion.get("fit").and_then(Value::as_u64).unwrap_or(0), suggestion.get("cutCount").and_then(Value::as_u64).unwrap_or(0)));
                            if let Some(description) = suggestion.get("description").and_then(Value::as_str) { ui.small(description); }
                        }
                    }
                });

                let mut report_text = serde_json::to_string_pretty(&report).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copier le rapport JSON").clicked() { ui.ctx().copy_text(report_text.clone()); }
                    if ui.button("Enregistrer une copie JSON…").clicked() {
                        if let Some(path) = rfd::FileDialog::new().set_title("Enregistrer l’audit CapCut").set_file_name("capcut-control-audit.json").save_file() {
                            match std::fs::write(&path, report_text.as_bytes()) {
                                Ok(()) => self.capcut_audit_notice = Some(format!("Rapport JSON exporté : {}", path.display())),
                                Err(error) => self.capcut_audit_error = Some(format!("Écriture du rapport CapCut impossible : {error}")),
                            }
                        }
                    }
                    if let Some(path) = self.capcut_audit_report_path.clone() {
                        if ui.button("Ouvrir le rapport enregistré").clicked() { self.reveal_desktop_path(&path, true); }
                    }
                });
                egui::CollapsingHeader::new("Rapport complet JSON").show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut report_text).interactive(false).code_editor().desired_width(f32::INFINITY));
                    });
                });
            }
        }

        ui.add_space(10.0);
        if report_matches_active {
            if let Some(audit) = self.capcut_audit_report.as_ref().and_then(|report| report.get("audit")) {
                let cuts = audit.get("cuts").and_then(Value::as_array).cloned().unwrap_or_default();
                let cut_count = cuts.len() as u64;
                if cut_count > 0 {
                    self.capcut_cut_selected = self.capcut_cut_selected.clamp(1, cut_count);
                    egui::CollapsingHeader::new("Inspecteur des raccords et remarques").default_open(true).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Raccord sélectionné");
                            if ui.add_enabled(self.capcut_cut_selected > 1, egui::Button::new("← Précédent")).clicked() {
                                self.capcut_cut_selected -= 1;
                                self.capcut_cut_note = self.capcut_cut_notes.get(&self.capcut_cut_selected).cloned().unwrap_or_default();
                            }
                            egui::ComboBox::from_id_salt("native-capcut-selected-cut")
                                .selected_text(format!("Raccord {} / {}", self.capcut_cut_selected, cut_count))
                                .show_ui(ui, |ui| {
                                    for number in 1..=cut_count {
                                        if ui.selectable_value(&mut self.capcut_cut_selected, number, format!("Raccord {number:02}")).changed() {
                                            self.capcut_cut_note = self.capcut_cut_notes.get(&number).cloned().unwrap_or_default();
                                        }
                                    }
                                });
                            if ui.add_enabled(self.capcut_cut_selected < cut_count, egui::Button::new("Suivant →")).clicked() {
                                self.capcut_cut_selected += 1;
                                self.capcut_cut_note = self.capcut_cut_notes.get(&self.capcut_cut_selected).cloned().unwrap_or_default();
                            }
                        });
                        if let Some(cut) = cuts.iter().find(|cut| cut.get("number").and_then(Value::as_u64) == Some(self.capcut_cut_selected)) {
                            ui.label(format!("Position : {:.3} s", cut.get("atSeconds").and_then(Value::as_f64).unwrap_or(0.0)));
                            let transition_names = cut.get("transitions").and_then(Value::as_array).into_iter().flatten()
                                .filter_map(|transition| transition.get("name").and_then(Value::as_str)).collect::<Vec<_>>();
                            ui.label(format!("Transitions : {}", if transition_names.is_empty() { "Coupe franche".to_owned() } else { transition_names.join(" · ") }));
                            if let Some(tracks) = cut.get("tracks").and_then(Value::as_array) {
                                egui::Grid::new(("native-capcut-cut-tracks", self.capcut_cut_selected)).striped(true).show(ui, |ui| {
                                    for track in tracks {
                                        ui.label(format!("Piste {}", track.get("trackIndex").and_then(Value::as_u64).unwrap_or(0) + 1));
                                        ui.label(format!("Avant {:.3} s · après {:.3} s", track.get("leftDuration").and_then(Value::as_f64).unwrap_or(0.0), track.get("rightDuration").and_then(Value::as_f64).unwrap_or(0.0)));
                                        ui.end_row();
                                    }
                                });
                            }
                            if ui.add_enabled(!self.capcut_preview_loading, egui::Button::new(if self.capcut_preview_loading { "Création des aperçus…" } else { "Créer les aperçus avant / après" })).clicked() {
                                self.request_capcut_cut_previews(self.capcut_cut_selected);
                            }
                            if self.capcut_preview_loading { ui.spinner(); }
                            if let Some((preview_cut, before, after)) = &self.capcut_preview_textures {
                                if *preview_cut == self.capcut_cut_selected {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| { ui.label("Avant"); ui.image((before.id(), egui::vec2(180.0, 110.0))); });
                                        ui.vertical(|ui| { ui.label("Après"); ui.image((after.id(), egui::vec2(180.0, 110.0))); });
                                    });
                                }
                            }
                            if let Some(error) = &self.capcut_preview_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                        }
                        ui.label("Remarque locale liée à projectId et draftId");
                        ui.add(egui::TextEdit::multiline(&mut self.capcut_cut_note).desired_rows(3).desired_width(f32::INFINITY)
                            .hint_text("Ajouter une remarque sur ce raccord…"));
                        ui.horizontal(|ui| {
                            if ui.button("Enregistrer la remarque").clicked() { self.save_capcut_cut_note(); }
                            if ui.button("Copier la remarque").clicked() { ui.ctx().copy_text(self.capcut_cut_note.clone()); }
                        });
                    });
                }
            }
        }

        self.capcut_templates_workspace(ui);

        ui.separator();
        ui.heading("Historique CapCut du projet");
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(egui::TextEdit::singleline(&mut self.capcut_history_search)
                .hint_text("action, identifiant, statut ou erreur…")
                .desired_width(330.0));
            if ui.button("Actualiser").clicked() { self.refresh_operations(); }
            if ui.button("Opérations et résultats →").clicked() {
                self.screen = Screen::History;
                self.operations_search = "capcut".to_owned();
                self.operations_status = "Tous".to_owned();
                self.refresh_operations();
            }
        });
        let history_query = self.capcut_history_search.trim().to_lowercase();
        let capcut_operations: Vec<OperationRecord> = self.operations.iter().filter(|operation| {
            operation.project_id == self.project_id && operation.tool_id == "capcut"
                && (history_query.is_empty()
                    || operation.operation_id.to_lowercase().contains(&history_query)
                    || operation.status.to_lowercase().contains(&history_query)
                    || operation.error.as_deref().unwrap_or("").to_lowercase().contains(&history_query)
                    || serde_json::to_string(&operation.settings).unwrap_or_default().to_lowercase().contains(&history_query)
                    || serde_json::to_string(&operation.inputs).unwrap_or_default().to_lowercase().contains(&history_query)
                    || serde_json::to_string(&operation.outputs).unwrap_or_default().to_lowercase().contains(&history_query))
        }).cloned().collect();
        ui.label(format!("{} opération(s) CapCut pour le projet actif", capcut_operations.len()));
        if capcut_operations.is_empty() {
            ui.small("Aucune opération CapCut ne correspond à ce filtre. Les échecs d’audit restent visibles ici lorsqu’ils sont enregistrés.");
        }
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for operation in &capcut_operations {
                let title = format!("{} · {} · {}", operation.status, operation.operation_id, format_timestamp(operation.created_at_ms));
                egui::CollapsingHeader::new(title).id_salt(("capcut-operation", &operation.operation_id)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("draftId : {}", operation.draft_id.as_deref().unwrap_or("aucun")));
                        if let Some(duration) = operation.duration_ms {
                            ui.label(format!("Durée : {}", format_duration(duration.max(0) as u64)));
                        }
                        if ui.button("Copier l’opération JSON").clicked() {
                            ui.ctx().copy_text(serde_json::to_string_pretty(operation).unwrap_or_default());
                        }
                        if ui.button("Copier les sorties").clicked() {
                            ui.ctx().copy_text(serde_json::to_string_pretty(&operation.outputs).unwrap_or_default());
                        }
                    });
                    if let Some(error) = &operation.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                    ui.label("Réglages et entrées");
                    ui.monospace(format!("{}\n{}", serde_json::to_string_pretty(&operation.settings).unwrap_or_default(), serde_json::to_string_pretty(&operation.inputs).unwrap_or_default()));
                    ui.label("Sorties");
                    ui.monospace(serde_json::to_string_pretty(&operation.outputs).unwrap_or_default());
                });
            }
        });
    }

    fn module_screen(&mut self, ui: &mut egui::Ui) {
        if self.selected_tool_id == "capcut" {
            self.capcut_module_screen(ui);
            self.render_module_action_shortcuts(ui, "capcut");
            return;
        }
        if self.selected_tool_id == "speech" {
            self.speech_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "vectorize" {
            self.vectorize_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "comparison" {
            self.comparison_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "compilation" {
            self.compilation_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "dossiers" {
            self.dossiers_module_screen(ui);
            self.render_module_action_shortcuts(ui, "dossiers");
            return;
        }
        if self.selected_tool_id == "captures" {
            self.captures_module_screen(ui);
            self.render_module_action_shortcuts(ui, "captures");
            return;
        }
        if self.selected_tool_id == "scripts" {
            self.script_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "dynamic-text" {
            self.dynamic_text_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "quiz-video" {
            self.quiz_video_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "visual-variation" {
            self.visual_variation_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "frame-animation" {
            self.frame_animation_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "media" {
            self.media_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "hyperframes" {
            self.hyperframes_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "voice" {
            self.voice_module_screen(ui);
            return;
        }
        if self.selected_tool_id == "motion" {
            self.motion_module_screen(ui);
            return;
        }
        let Some(module) = crate::tool_catalog::find_module(&self.selected_tool_id) else {
            ui.colored_label(egui::Color32::LIGHT_RED, "Ce module n’existe pas dans le catalogue.");
            return;
        };
        if module.id == "reuse" { self.ensure_caption_conversion_result_loaded(); }
        ui.heading(module.title);
        ui.label(format!("{} · {}", module.category, module.id));
        ui.add_space(8.0);
        ui.label(module.summary);
        ui.add_space(12.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contexte d’exécution").strong());
            let active = self.projects.iter().find(|project| project.project_id == self.project_id);
            ui.label(format!("projectId : {}", if self.project_id.is_empty() { "aucun" } else { self.project_id.as_str() }));
            ui.label(format!("draftId : {}", if self.draft_id.is_empty() { "aucune liaison" } else { self.draft_id.as_str() }));
            if let Some(active) = active { ui.small(format!("Projet : {} · révision {} · source {}", active.title, active.current_revision, active.source)); }
            if ui.button("Changer le projet actif…").clicked() { self.screen = Screen::Projects; }
            if module.requires_project && self.project_id.trim().is_empty() {
                ui.colored_label(egui::Color32::YELLOW, "Ce module demande un projectId. Aucun projet n’est encore sélectionné dans le prototype natif.");
            }
            if matches!(module.id, "capcut" | "reuse" | "frame-animation") && self.draft_id.trim().is_empty() {
                ui.colored_label(egui::Color32::YELLOW, "Ce parcours demande aussi un draftId CapCut explicite.");
            }
        });
        ui.add_space(12.0);
        for (heading, entries) in [
            ("Réglages et entrées", module.settings),
            ("Précontrôles", module.preflight),
            ("Actions actives dans la version web", module.actions),
            ("Résultats et fichiers", module.outputs),
            ("Historique et erreurs", module.history_and_errors),
        ] {
            ui.add_space(8.0);
            ui.heading(heading);
            for entry in entries {
                ui.horizontal(|ui| {
                    ui.label("•");
                    ui.label(*entry);
                });
            }
        }
        ui.add_space(10.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Moteur existant").strong());
            ui.label(module.engine);
            ui.small(format!("Page de provenance dans l’ancien produit : {}", module.source_route));
        });
        ui.add_space(10.0);
        ui.colored_label(egui::Color32::YELLOW, module.native_status);
        if crate::tool_catalog::available_script_ids(module.id).is_empty() && !matches!(module.id, "scripts" | "reuse") {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Actions disponibles").strong());
                ui.colored_label(egui::Color32::YELLOW, "Aucune commande native n’est encore raccordée à ce module. Les réglages et sorties listés ci-dessus restent un inventaire de parité, pas un formulaire exécutable.");
            });
        }
        self.render_module_action_shortcuts(ui, module.id);
        if module.id == "reuse" {
            let result = self.caption_conversion_result.clone();
            let report_path = self.caption_conversion_report_path.clone();
            let backup_path = self.caption_conversion_backup_path.clone();
            let result_error = self.caption_conversion_result_error.clone();
            let mut result_text = result.as_ref().map(|value| serde_json::to_string_pretty(value).unwrap_or_default()).unwrap_or_default();
            let mut copied = false;
            let mut open_report = false;
            let mut open_backup = false;
            let mut retry_registration = false;
            ui.group(|ui| {
                ui.label(egui::RichText::new("Résultat natif · précontrôle et conversion").strong());
                if let Some(result) = &result {
                    ui.label(format!("{} · draftId {}", result.get("status").and_then(Value::as_str).unwrap_or("résultat"),
                        result.pointer("/target/draftId").and_then(Value::as_str).or_else(|| result.pointer("/result/draftId").and_then(Value::as_str)).unwrap_or("—")));
                    egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                        ui.add(egui::TextEdit::multiline(&mut result_text).interactive(false).code_editor().desired_width(f32::INFINITY));
                    });
                    ui.horizontal_wrapped(|ui| {
                        copied = ui.button("Copier le rapport affiché").clicked();
                        if report_path.is_some() { open_report = ui.button("Ouvrir le rapport JSON").clicked(); }
                        if backup_path.is_some() { open_backup = ui.button("Ouvrir la sauvegarde CapCut").clicked(); }
                    });
                    if self.caption_conversion_result_error.is_some() {
                        retry_registration = ui.button("Réessayer l’enregistrement du résultat").clicked();
                    }
                } else {
                    ui.label("Lance d’abord le précontrôle ou la conversion depuis les commandes ci-dessus. Le run sélectionné restera consultable ici après son retour.");
                }
                if let Some(error) = result_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
            });
            if copied { ui.ctx().copy_text(result_text.clone()); }
            if open_report { if let Some(path) = report_path { self.reveal_desktop_path(&path, true); } }
            if open_backup { if let Some(path) = backup_path { self.reveal_desktop_path(&path, false); } }
            if retry_registration {
                self.caption_conversion_loaded_run_id.clear();
                self.ensure_caption_conversion_result_loaded();
            }
        }
        if ui.button("Copier l’identifiant du module").clicked() {
            ui.ctx().copy_text(module.id.to_owned());
        }
    }

    fn ensure_capture_report_loaded(&mut self) {
        let Some(run) = self.script_run.clone() else { return };
        if run.get("scriptId").and_then(Value::as_str) != Some("video.contact-sheets") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default().to_owned();
        if run_id.is_empty() || run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
            || self.capture_loaded_run_id == run_id { return; }
        self.capture_loaded_run_id = run_id;
        self.capture_report = None;
        self.capture_report_path = None;
        self.capture_preview = None;
        self.capture_selected_sheet = 0;
        self.capture_result_error = None;
        self.capture_result_notice = None;
        if run.get("status").and_then(Value::as_str) != Some("completed") { return; }

        let output = run.get("logs").and_then(Value::as_array).into_iter().flatten().find_map(|entry| {
            if entry.get("stream").and_then(Value::as_str) != Some("stdout") { return None; }
            let parsed: Value = serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
            (parsed.get("format").and_then(Value::as_str) == Some("track-content-contact-sheets-output")).then_some(parsed)
        });
        let Some(output) = output else {
            self.capture_result_error = Some("L’exécution est terminée, mais elle n’a pas enregistré de reçu de planches consultable.".to_owned());
            return;
        };
        let Some(path_text) = output.get("reportPath").and_then(Value::as_str) else {
            self.capture_result_error = Some("Le reçu de sortie ne contient pas le chemin du rapport.".to_owned());
            return;
        };
        let report_path = PathBuf::from(path_text);
        if !report_path.is_absolute() {
            self.capture_result_error = Some("Le rapport annoncé n’est pas un chemin absolu.".to_owned());
            return;
        }
        let data_root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .map(|root| root.join("TrackContent").join("Desktop").join("artifacts").join("captures"));
        let Some(data_root) = data_root else {
            self.capture_result_error = Some("LOCALAPPDATA est absent; le rapport Desktop ne peut pas être ouvert.".to_owned());
            return;
        };
        let root = match std::fs::canonicalize(&data_root) {
            Ok(root) => root,
            Err(error) => { self.capture_result_error = Some(format!("Dossier des captures inaccessible : {error}")); return; }
        };
        let canonical_report = match std::fs::canonicalize(&report_path) {
            Ok(path) if path.starts_with(&root) => path,
            Ok(_) => { self.capture_result_error = Some("Le rapport se trouve hors de la bibliothèque de captures Desktop.".to_owned()); return; }
            Err(error) => { self.capture_result_error = Some(format!("Rapport de captures introuvable : {error}")); return; }
        };
        let report_info = match std::fs::symlink_metadata(&canonical_report) {
            Ok(info) if info.is_file() && !info.file_type().is_symlink() && info.len() <= 8 * 1024 * 1024 => info,
            Ok(_) => { self.capture_result_error = Some("Le rapport n’est pas un fichier JSON ordinaire de moins de 8 Mio.".to_owned()); return; }
            Err(error) => { self.capture_result_error = Some(format!("Métadonnées du rapport indisponibles : {error}")); return; }
        };
        let _ = report_info;
        let report_bytes = match std::fs::read(&canonical_report) {
            Ok(bytes) => bytes,
            Err(error) => { self.capture_result_error = Some(format!("Lecture du rapport impossible : {error}")); return; }
        };
        let report: Value = match serde_json::from_slice::<Value>(&report_bytes) {
            Ok(report) if report.get("format").and_then(Value::as_str) == Some("track-content-contact-sheets") => report,
            _ => { self.capture_result_error = Some("Le rapport de captures n’est pas valide.".to_owned()); return; }
        };
        if report.get("sourceFingerprint") != output.get("sourceFingerprint") {
            self.capture_result_error = Some("L’empreinte du rapport ne correspond pas au reçu de sortie.".to_owned());
            return;
        }
        let report_directory = canonical_report.parent().unwrap_or(&root);
        let sheets = report.get("sheets").and_then(Value::as_array);
        let Some(sheets) = sheets else {
            self.capture_result_error = Some("Le rapport ne contient aucune liste de planches.".to_owned());
            return;
        };
        for sheet in sheets {
            let Some(sheet_text) = sheet.get("path").and_then(Value::as_str) else {
                self.capture_result_error = Some("Une planche n’a pas de chemin de fichier.".to_owned());
                return;
            };
            let sheet_path = PathBuf::from(sheet_text);
            let canonical_sheet = match std::fs::canonicalize(&sheet_path) {
                Ok(path) if path.starts_with(&root) && path.parent() == Some(report_directory) && path.extension().is_some_and(|extension| extension == "jpg") => path,
                Ok(_) => { self.capture_result_error = Some("Une image annoncée sort du dossier du rapport.".to_owned()); return; }
                Err(error) => { self.capture_result_error = Some(format!("Image de capture introuvable : {error}")); return; }
            };
            if let Ok(info) = std::fs::symlink_metadata(canonical_sheet) {
                if !info.is_file() || info.file_type().is_symlink() {
                    self.capture_result_error = Some("Une image de capture n’est pas un fichier local ordinaire.".to_owned());
                    return;
                }
            }
        }
        self.register_capture_result(&report, &canonical_report, &report_bytes, &run);
        self.capture_report_path = Some(canonical_report);
        self.capture_report = Some(report);
    }

    fn register_capture_result(&mut self, report: &Value, report_path: &std::path::Path, report_bytes: &[u8], run: &Value) {
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            self.capture_result_notice = Some("Les fichiers sont enregistrés dans la bibliothèque locale; aucun projectId natif actif ne permet de lier le rapport au projet.".to_owned());
            return;
        }
        let Some(cache_key) = report_path.parent().and_then(std::path::Path::file_name).and_then(|name| name.to_str())
            .filter(|name| name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_hexdigit())) else {
            self.capture_result_error = Some("Le dossier du rapport ne porte pas une empreinte valide; l’artefact projet n’a pas été enregistré.".to_owned());
            return;
        };
        let Some(created_at_ms) = run.get("createdAt").and_then(parse_run_timestamp_ms) else {
            self.capture_result_error = Some("L’horodatage de création du run est illisible; opération et artefact non enregistrés.".to_owned());
            return;
        };
        let Some(completed_at_ms) = run.get("completedAt").and_then(parse_run_timestamp_ms) else {
            self.capture_result_error = Some("L’horodatage de fin du run est illisible; opération et artefact non enregistrés.".to_owned());
            return;
        };
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let duration_ms = started_at_ms.and_then(|started| completed_at_ms.checked_sub(started)).filter(|duration| *duration >= 0);
        let sha256 = format!("{:x}", sha2::Sha256::digest(report_bytes));
        let scoped_artifact_key = format!("{:x}", sha2::Sha256::digest(format!("{project_id}:{cache_key}").as_bytes()));
        let settings = report.get("settings").cloned().unwrap_or_else(|| json!({}));
        let sheets = report.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
        let artifact_id = format!("captures-{scoped_artifact_key}");
        let source_name = report.get("source").and_then(|source| source.get("name")).cloned().unwrap_or(Value::Null);
        let operation_id = format!("captures-{}", run.get("runId").and_then(Value::as_str).unwrap_or(&cache_key[..16]));
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.to_owned(),
            draft_id: self.projects.iter().find(|project| project.project_id == project_id).and_then(|project| project.draft_id.clone()),
            tool_id: "captures".to_owned(),
            status: "completed".to_owned(),
            settings: settings.clone(),
            inputs: json!({
                "sourceFingerprint": report.get("sourceFingerprint"),
                "sourceName": source_name,
            }),
            outputs: json!({
                "artifactId": artifact_id,
                "reportPath": report_path.display().to_string(),
                "sheetPaths": sheets.iter().filter_map(|sheet| sheet.get("path").and_then(Value::as_str)).collect::<Vec<_>>(),
                "captureCount": report.get("captureCount"),
                "sheetCount": report.get("sheetCount"),
                "cacheHit": report.get("cacheHit"),
            }),
            error: None,
            created_at_ms,
            started_at_ms,
            completed_at_ms: Some(completed_at_ms),
            duration_ms,
        };
        let metadata = json!({
            "sourceFingerprint": report.get("sourceFingerprint"),
            "source": report.get("source"),
            "settings": settings,
            "captureCount": report.get("captureCount"),
            "sheetCount": report.get("sheetCount"),
            "cacheKey": cache_key,
            "sheetPaths": sheets.iter().filter_map(|sheet| sheet.get("path").and_then(Value::as_str)).collect::<Vec<_>>(),
        });
        let artifact = ArtifactRecord {
            artifact_id,
            project_id: project_id.to_owned(),
            tool_id: "captures".to_owned(),
            kind: "report".to_owned(),
            name: format!("captures-{}.json", &cache_key[..12]),
            mime_type: "application/json".to_owned(),
            storage_ref: report_path.display().to_string(),
            sha256,
            prompt: report.get("aiPrompt").and_then(Value::as_str).map(str::to_owned),
            metadata,
            created_at_ms,
            updated_at_ms: completed_at_ms,
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_and_artifact(&operation, &artifact)?;
            let operations = database.list_operations(project_id)?;
            let artifacts = database.list_artifacts(project_id)?;
            Ok((operations, artifacts))
        }) {
            Ok((operations, artifacts)) => {
                self.operations = operations;
                self.artifacts = artifacts;
                self.capture_result_notice = Some(format!("Opération {} et rapport enregistrés dans SQLite pour le projectId actif.", operation.operation_id));
            }
            Err(error) => {
                self.capture_result_error = Some(format!("Fichiers conservés sur disque, mais l’enregistrement atomique de l’opération et du rapport dans SQLite a échoué : {error}"));
            }
        }
    }

    fn ensure_caption_conversion_result_loaded(&mut self) {
        let Some(run) = self.script_run.clone() else { return };
        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or_default();
        if !matches!(script_id, "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply") { return; }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default().to_owned();
        if run_id.is_empty() || run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
            || self.caption_conversion_loaded_run_id == run_id { return; }
        self.caption_conversion_loaded_run_id = run_id;
        self.caption_conversion_result = None;
        self.caption_conversion_report_path = None;
        self.caption_conversion_backup_path = None;
        self.caption_conversion_result_error = None;
        if run.get("status").and_then(Value::as_str) != Some("completed") { return; }
        let parsed = run.get("logs").and_then(Value::as_array).into_iter().flatten().find_map(|entry| {
            if entry.get("stream").and_then(Value::as_str) != Some("stdout") { return None; }
            let value: Value = serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
            let expected = if script_id == "capcut.caption-conversion-preflight" {
                "track-content-desktop-capcut-caption-preflight"
            } else {
                "track-content-desktop-capcut-caption-conversion"
            };
            (value.get("format").and_then(Value::as_str) == Some(expected)).then_some(value)
        });
        let Some(result) = parsed else {
            self.caption_conversion_result_error = Some("Le run est terminé, mais son résultat CapCut ne contient pas le reçu natif attendu.".to_owned());
            return;
        };
        if script_id == "capcut.caption-conversion-preflight" {
            self.caption_conversion_result = Some(result);
            return;
        }
        if result.get("status").and_then(Value::as_str) == Some("already_applied") {
            self.caption_conversion_result = Some(result);
            self.notice = Some("La piste de textes standards existe déjà et son audit confirme l’état idempotent; aucune écriture n’a été relancée.".to_owned());
            return;
        }
        let Some(report_text) = result.get("reportPath").and_then(Value::as_str) else {
            self.caption_conversion_result_error = Some("Le reçu de conversion n’annonce aucun rapport local consultable.".to_owned());
            return;
        };
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            self.caption_conversion_result_error = Some("LOCALAPPDATA est absent; le rapport Desktop ne peut pas être consulté.".to_owned());
            return;
        };
        let backup_root = local_app_data.join("TrackContent").join("Desktop").join("backups").join("capcut");
        let root = match std::fs::canonicalize(&backup_root) {
            Ok(path) => path,
            Err(error) => { self.caption_conversion_result_error = Some(format!("Dossier des sauvegardes Desktop inaccessible : {error}")); return; }
        };
        let report_path = match std::fs::canonicalize(report_text) {
            Ok(path) if path.starts_with(&root) && path.file_name().is_some_and(|name| name == "conversion-result.json") => path,
            Ok(_) => { self.caption_conversion_result_error = Some("Le rapport de conversion se trouve hors des sauvegardes CapCut Desktop.".to_owned()); return; }
            Err(error) => { self.caption_conversion_result_error = Some(format!("Rapport CapCut introuvable : {error}")); return; }
        };
        self.caption_conversion_report_path = Some(report_path.clone());
        match std::fs::symlink_metadata(&report_path) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() && metadata.len() <= 4 * 1024 * 1024 => {}
            Ok(_) => { self.caption_conversion_result_error = Some("Le rapport de conversion n’est pas un fichier JSON ordinaire de moins de 4 Mio.".to_owned()); return; }
            Err(error) => { self.caption_conversion_result_error = Some(format!("Métadonnées du rapport indisponibles : {error}")); return; }
        }
        let report_bytes = match std::fs::read(&report_path) {
            Ok(bytes) => bytes,
            Err(error) => { self.caption_conversion_result_error = Some(format!("Lecture du rapport de conversion impossible : {error}")); return; }
        };
        let persisted: Value = match serde_json::from_slice::<Value>(&report_bytes) {
            Ok(value) if value.get("format").and_then(Value::as_str) == Some("track-content-desktop-capcut-caption-conversion") => value,
            _ => { self.caption_conversion_result_error = Some("Le fichier de rapport de conversion n’est pas valide.".to_owned()); return; }
        };
        if persisted.get("operationId") != result.get("operationId") || persisted.pointer("/target/draftId") != result.pointer("/target/draftId") {
            self.caption_conversion_result_error = Some("Le rapport disque ne correspond pas au reçu du run.".to_owned());
            return;
        }
        self.caption_conversion_backup_path = report_path.parent().map(PathBuf::from);
        self.caption_conversion_result = Some(result.clone());
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        let linked_project = self.projects.iter().find(|project| project.project_id == project_id);
        let draft_id = persisted.get("target").and_then(|target| target.get("draftId")).and_then(Value::as_str).unwrap_or_default();
        let Some(project) = linked_project.filter(|project| {
            project.draft_id.as_deref() == Some(draft_id) && project.capcut_title.as_deref() == Some(project.title.as_str())
        }) else {
            self.caption_conversion_result_error = Some("Le rapport est conservé, mais le projet natif n’a plus la liaison CapCut exacte requise pour l’enregistrer.".to_owned());
            self.caption_conversion_result = Some(result);
            return;
        };
        let Some(created_at_ms) = run.get("createdAt").and_then(parse_run_timestamp_ms) else {
            self.caption_conversion_result_error = Some("L’horodatage du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned());
            return;
        };
        let Some(completed_at_ms) = run.get("completedAt").and_then(parse_run_timestamp_ms) else {
            self.caption_conversion_result_error = Some("L’horodatage de fin du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned());
            return;
        };
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let duration_ms = started_at_ms.and_then(|started| completed_at_ms.checked_sub(started)).filter(|duration| *duration >= 0);
        let operation_id = persisted.get("operationId").and_then(Value::as_str).unwrap_or_default();
        let Some(operation_suffix) = operation_id.strip_prefix("caption-conversion-") else {
            self.caption_conversion_result_error = Some("Le rapport n’a pas d’identifiant d’opération.".to_owned());
            return;
        };
        if operation_suffix.len() != 36 || !operation_suffix.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-') {
            self.caption_conversion_result_error = Some("L’identifiant d’opération du rapport est invalide.".to_owned());
            return;
        }
        let scoped_id = format!("{:x}", sha2::Sha256::digest(format!("{project_id}:{operation_id}").as_bytes()));
        let artifact_id = format!("reuse-{scoped_id}");
        let sha256 = format!("{:x}", sha2::Sha256::digest(&report_bytes));
        let backup = persisted.get("backup").cloned().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id: operation_id.to_owned(), project_id: project_id.to_owned(), draft_id: Some(draft_id.to_owned()),
            tool_id: "reuse".to_owned(), status: "completed".to_owned(),
            settings: json!({"action": "caption-conversion", "alreadyApplied": false}),
            inputs: json!({"draftId": draft_id, "operationId": operation_id}),
            outputs: json!({"artifactId": artifact_id, "reportPath": report_path.display().to_string(), "backup": backup, "track": persisted.get("track"), "audit": persisted.pointer("/conversion/audit")}),
            error: None, created_at_ms, started_at_ms, completed_at_ms: Some(completed_at_ms), duration_ms,
        };
        let artifact = ArtifactRecord {
            artifact_id, project_id: project_id.to_owned(), tool_id: "reuse".to_owned(), kind: "report".to_owned(),
            name: format!("caption-conversion-{operation_suffix}.json"),
            mime_type: "application/json".to_owned(), storage_ref: report_path.display().to_string(), sha256,
            prompt: None, metadata: json!({"draftId": draft_id, "operationId": operation_id, "backup": backup}),
            created_at_ms, updated_at_ms: completed_at_ms,
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_and_artifact(&operation, &artifact)?;
            Ok((database.list_operations(project_id)?, database.list_artifacts(project_id)?))
        }) {
            Ok((operations, artifacts)) => {
                self.operations = operations;
                self.artifacts = artifacts;
                self.caption_conversion_report_path = Some(report_path);
                self.caption_conversion_result = Some(result);
                self.notice = Some(format!("Opération {operation_id} et rapport enregistrés dans SQLite pour {}.", project.title));
            }
            Err(error) => {
                self.caption_conversion_result_error = Some(format!("La conversion a réussi et le rapport est conservé, mais son enregistrement dans SQLite a échoué : {error}"));
                self.caption_conversion_result = Some(result);
            }
        }
    }

    fn request_capture_sources(&mut self) {
        let Some(project) = self.projects.iter().find(|project| project.project_id == self.project_id).cloned() else {
            self.capture_result_error = Some("Choisis un projet Desktop avant d’inspecter ses vidéos CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project.draft_id.as_deref().filter(|value| !value.trim().is_empty()) else {
            self.capture_result_error = Some("Ce projet n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str()) || self.draft_id != draft_id {
            self.capture_result_error = Some("Inspection bloquée : le titre Studio et CapCut doit être identique et le draftId doit venir de la liaison persistante.".to_owned());
            return;
        }
        let Some(bridge) = &self.script_bridge else {
            self.capture_result_error = Some("Le moteur local du registre et des adaptateurs n’est pas disponible.".to_owned());
            return;
        };
        self.capture_sources_report = None;
        self.capture_sources_selected_media_id.clear();
        self.capture_sources_loading = true;
        self.capture_result_error = None;
        self.capture_result_notice = None;
        self.capture_sources_loaded_project_id = format!("{}\u{1f}{}\u{1f}{}", project.project_id, draft_id, project.title);
        if let Err(error) = bridge.send(json!({
            "id": "captures.sources",
            "command": "captures.sources",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            self.capture_sources_loading = false;
            self.capture_result_error = Some(error);
        }
    }

    fn load_capture_preview(&mut self, ctx: &egui::Context, sheet_index: usize) {
        if self.capture_preview.as_ref().is_some_and(|(loaded, _)| *loaded == sheet_index) { return; }
        let Some(path) = self.capture_report.as_ref()
            .and_then(|report| report.get("sheets"))
            .and_then(Value::as_array)
            .and_then(|sheets| sheets.get(sheet_index))
            .and_then(|sheet| sheet.get("path"))
            .and_then(Value::as_str)
            .map(PathBuf::from) else { return };
        let decoded = std::fs::read(&path).ok()
            .and_then(|bytes| image::load_from_memory(&bytes).ok())
            .map(|image| image.to_rgba8());
        let Some(rgba) = decoded else {
            self.capture_result_error = Some("La planche JPEG ne peut pas être prévisualisée.".to_owned());
            return;
        };
        let size = [rgba.width() as usize, rgba.height() as usize];
        if size[0] == 0 || size[1] == 0 || size[0].saturating_mul(size[1]) > 24_000_000 {
            self.capture_result_error = Some("La taille de l’image dépasse la limite de prévisualisation.".to_owned());
            return;
        }
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let texture = ctx.load_texture(format!("captures-sheet-{sheet_index}"), color_image, egui::TextureOptions::LINEAR);
        self.capture_preview = Some((sheet_index, texture));
    }

    fn reveal_capture_path(&mut self, path: &std::path::Path) {
        match Command::new("explorer.exe").arg("/select,").arg(path).spawn() {
            Ok(_) => {}
            Err(error) => self.capture_result_error = Some(format!("Impossible d’ouvrir l’Explorateur sur le fichier : {error}")),
        }
    }

    fn reveal_desktop_path(&mut self, path: &std::path::Path, select_file: bool) {
        let mut command = Command::new("explorer.exe");
        if select_file { command.arg("/select,"); }
        match command.arg(path).spawn() {
            Ok(_) => {}
            Err(error) => self.caption_conversion_result_error = Some(format!("Impossible d’ouvrir l’Explorateur sur le résultat Desktop : {error}")),
        }
    }

    fn captures_module_screen(&mut self, ui: &mut egui::Ui) {
        const SCRIPT_ID: &str = "video.contact-sheets";
        let capture_link_key = self.projects.iter().find(|project| project.project_id == self.project_id)
            .map(|project| format!("{}\u{1f}{}\u{1f}{}\u{1f}{}", project.project_id,
                project.draft_id.as_deref().unwrap_or_default(), project.title, project.capcut_title.as_deref().unwrap_or_default()))
            .unwrap_or_default();
        if self.capture_sources_loaded_project_id != capture_link_key {
            self.capture_sources_report = None;
            self.capture_sources_selected_media_id.clear();
            self.capture_sources_loading = false;
            self.capture_sources_loaded_project_id = capture_link_key;
        }
        if self.script_selected_id != SCRIPT_ID {
            self.script_selected_id = SCRIPT_ID.to_owned();
            self.script_inputs.clear();
            self.script_plan = None;
            self.script_write_confirmed = false;
        }
        for (id, value) in [("mode", "interval"), ("intervalSeconds", "2"), ("capturesPerSheet", "6")] {
            self.script_inputs.entry(id.to_owned()).or_insert_with(|| value.to_owned());
        }
        self.script_inputs.remove("sourcePath");
        if !self.script_catalog_requested {
            self.script_catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }}));
        }
        self.ensure_capture_report_loaded();

        ui.heading("Captures vidéo");
        ui.label("Crée des planches JPEG, une timeline et un brief éditorial depuis une vidéo du brouillon CapCut lié.");
        let active_project = self.projects.iter().find(|project| project.project_id == self.project_id).cloned();
        let link_ready = active_project.as_ref().is_some_and(|project| {
            project.draft_id.as_deref().is_some_and(|draft_id| !draft_id.trim().is_empty())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
                && project.draft_id.as_deref() == Some(self.draft_id.as_str())
        });
        ui.small(format!("projectId : {} · draftId CapCut lié : {}", if self.project_id.is_empty() { "aucun projet" } else { self.project_id.as_str() }, if self.draft_id.is_empty() { "aucune liaison" } else { self.draft_id.as_str() }));
        ui.horizontal(|ui| {
            if ui.add_enabled(link_ready && !self.capture_sources_loading, egui::Button::new(if self.capture_sources_loading { "Lecture du brouillon…" } else { "Actualiser les vidéos CapCut" })).clicked() {
                self.request_capture_sources();
            }
            if self.capture_sources_report.is_none() && !self.capture_sources_loading {
                ui.small("La source est toujours résolue depuis le brouillon lié; aucun chemin de fichier n’est accepté.");
            }
        });
        if let Some(report) = self.capture_sources_report.clone() {
            let media = report.get("media").and_then(Value::as_array).cloned().unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucune vidéo n’a été trouvée dans les médias du brouillon CapCut lié.");
            } else {
                ui.label("Vidéos du brouillon CapCut");
                for item in &media {
                    let media_id = item.get("mediaId").and_then(Value::as_str).unwrap_or_default();
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("Vidéo sans nom");
                    let duration = item.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
                    let dimensions = format!("{}×{}", item.get("width").and_then(Value::as_u64).unwrap_or(0), item.get("height").and_then(Value::as_u64).unwrap_or(0));
                    let available = item.get("available").and_then(Value::as_bool) == Some(true);
                    let selected = self.capture_sources_selected_media_id == media_id;
                    ui.horizontal(|ui| {
                        if ui.add_enabled(available, egui::Button::selectable(selected, format!("{name} · {duration:.1} s · {dimensions}"))).clicked() {
                            self.capture_sources_selected_media_id = media_id.to_owned();
                            self.script_inputs.insert("projectId".to_owned(), self.project_id.clone());
                            self.script_inputs.insert("mediaId".to_owned(), media_id.to_owned());
                            self.capture_preview = None;
                            self.script_plan = None;
                            self.script_write_confirmed = false;
                        }
                        if available {
                            ui.small(format!("{} · {} occurrence(s)", item.get("sourceEncoding").and_then(Value::as_str).unwrap_or("plain"), item.get("occurrenceCount").and_then(Value::as_u64).unwrap_or(0)));
                        } else if let Some(blocker) = item.get("blocker").and_then(Value::as_str) {
                            ui.colored_label(egui::Color32::YELLOW, blocker);
                        }
                    });
                }
            }
        }
        self.script_inputs.insert("projectId".to_owned(), if link_ready { self.project_id.clone() } else { String::new() });
        self.script_inputs.insert("mediaId".to_owned(), self.capture_sources_selected_media_id.clone());
        ui.horizontal(|ui| {
            ui.label("Sélection");
            let mut mode = self.script_inputs.get("mode").cloned().unwrap_or_else(|| "interval".to_owned());
            egui::ComboBox::from_id_salt("captures-mode")
                .selected_text(match mode.as_str() { "scene" => "Changements de scène", _ => "Intervalle régulier" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut mode, "interval".to_owned(), "Intervalle régulier");
                    ui.selectable_value(&mut mode, "scene".to_owned(), "Changements de scène");
                });
            self.script_inputs.insert("mode".to_owned(), mode.clone());
            if mode == "interval" {
                ui.label("Secondes entre les captures");
                let mut interval = self.script_inputs.get("intervalSeconds").and_then(|value| value.parse::<f64>().ok()).unwrap_or(2.0);
                if ui.add(egui::DragValue::new(&mut interval).speed(0.5).range(0.1..=300.0).fixed_decimals(1)).changed() {
                    self.script_inputs.insert("intervalSeconds".to_owned(), interval.to_string());
                }
            } else {
                ui.small("L’intervalle reste mémorisé mais ne change pas la détection de scène.");
            }
            ui.label("Captures par planche");
            let density = self.script_inputs.entry("capturesPerSheet".to_owned()).or_insert_with(|| "6".to_owned());
            egui::ComboBox::from_id_salt("captures-density").selected_text(density.as_str()).show_ui(ui, |ui| {
                for choice in ["4", "6", "9"] { ui.selectable_value(density, choice.to_owned(), choice); }
            });
        });
        ui.small("Le précontrôle valide la vidéo CapCut sélectionnée, les paramètres et la commande allowlistée. Le moteur revérifie le fichier, le décodage et FFmpeg avant l’extraction; un bail de rendu partagé est réservé pour toute la tâche.");

        let current_inputs = json!(self.script_inputs);
        let plan_matches_inputs = self.script_plan.as_ref().is_some_and(|plan| plan.get("resolved_inputs") == Some(&current_inputs));
        let active = self.script_run.as_ref().is_some_and(|run| run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID)
            && run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running")));
        let selected_source_ready = self.capture_sources_report.as_ref().is_some_and(|report| {
            report.get("projectId").and_then(Value::as_str) == Some(self.project_id.as_str())
                && report.get("draftId").and_then(Value::as_str) == Some(self.draft_id.as_str())
                && active_project.as_ref().is_some_and(|project| report.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str()))
        }) && self.capture_sources_report.as_ref().and_then(|report| report.get("media"))
            .and_then(Value::as_array).into_iter().flatten()
            .any(|item| item.get("mediaId").and_then(Value::as_str) == Some(self.capture_sources_selected_media_id.as_str())
                && item.get("available").and_then(Value::as_bool) == Some(true));
        let mut request_plan = false;
        let mut request_start = false;
        let mut request_cancel = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(link_ready && selected_source_ready, egui::Button::new("Valider les paramètres")).clicked() { request_plan = true; }
            ui.checkbox(&mut self.script_write_confirmed, "Confirmer le rendu local");
            if ui.add_enabled(plan_matches_inputs && link_ready && selected_source_ready && self.script_write_confirmed && !active, egui::Button::new("Démarrer les captures")).clicked() { request_start = true; }
            if active && ui.button("Annuler").clicked() { request_cancel = true; }
        });
        if !plan_matches_inputs && self.script_plan.is_some() {
            ui.colored_label(egui::Color32::YELLOW, "Les paramètres ont changé. Valide-les à nouveau avant le rendu.");
        }
        if request_plan {
            let inputs = self.script_inputs.iter().map(|(key, value)| (key.clone(), json!(value))).collect::<serde_json::Map<_, _>>();
            self.send_script_request("scripts.plan", "plan", json!({"script_id": SCRIPT_ID, "inputs": inputs}));
        }
        if request_start {
            let inputs = self.script_inputs.iter().map(|(key, value)| (key.clone(), json!(value))).collect::<serde_json::Map<_, _>>();
            let payload = json!({"script_id": SCRIPT_ID, "project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }, "inputs": inputs});
            self.script_pending_approval = Some(payload.clone());
            self.send_script_request("scripts.approve", "approve", payload);
            self.script_write_confirmed = false;
        }
        if request_cancel {
            if let Some(run) = &self.script_run {
                self.send_script_request("scripts.cancel", "cancel", json!({"run_id": run.get("runId"), "project_id": run.get("projectId")}));
            }
        }
        if let Some(plan) = &self.script_plan {
            ui.group(|ui| {
                ui.label(egui::RichText::new("Précontrôle du registre").strong());
                if let Some(commands) = plan.get("resolved_commands") { ui.monospace(serde_json::to_string_pretty(commands).unwrap_or_default()); }
                if let Some(resources) = plan.get("script").and_then(|script| script.get("resources")) { ui.small(format!("Bail estimé : {resources}")); }
            });
        }
        if let Some(run) = &self.script_run {
            if run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID) {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Exécution");
                        ui.label(run.get("status").and_then(Value::as_str).unwrap_or("—"));
                        if active { ui.spinner(); }
                    });
                    if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                    ui.small(format!("{} · {}", run.get("runId").and_then(Value::as_str).unwrap_or("—"), run.get("createdAt").and_then(Value::as_str).unwrap_or("date inconnue")));
                });
            }
        }
        if let Some(error) = &self.capture_result_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.capture_result_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        if let (Some(report), Some(report_path)) = (self.capture_report.clone(), self.capture_report_path.clone()) {
            ui.add_space(10.0);
            ui.heading("Résultat consultable");
            ui.label(format!("{} capture(s) · {} planche(s) · {} s · cache : {}", report.get("captureCount").and_then(Value::as_u64).unwrap_or(0), report.get("sheetCount").and_then(Value::as_u64).unwrap_or(0), report.get("durationSeconds").and_then(Value::as_f64).unwrap_or(0.0), if report.get("cacheHit").and_then(Value::as_bool).unwrap_or(false) { "oui" } else { "non" }));
            ui.horizontal_wrapped(|ui| {
                ui.label("Rapport");
                ui.monospace(report_path.display().to_string());
                if ui.button("Copier le chemin").clicked() { ui.ctx().copy_text(report_path.display().to_string()); }
                if ui.button("Afficher le rapport").clicked() { self.reveal_capture_path(&report_path); }
            });
            let sheets = report.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default();
            if !sheets.is_empty() {
                self.capture_selected_sheet = self.capture_selected_sheet.min(sheets.len() - 1);
                ui.horizontal(|ui| {
                    ui.label("Planche");
                    egui::ComboBox::from_id_salt("capture-sheet-select")
                        .selected_text(format!("{} / {}", self.capture_selected_sheet + 1, sheets.len()))
                        .show_ui(ui, |ui| {
                            for index in 0..sheets.len() {
                                ui.selectable_value(&mut self.capture_selected_sheet, index, format!("{} / {}", index + 1, sheets.len()));
                            }
                        });
                    if let Some(sheet_path) = sheets.get(self.capture_selected_sheet).and_then(|sheet| sheet.get("path")).and_then(Value::as_str) {
                        if ui.button("Copier le chemin de l’image").clicked() { ui.ctx().copy_text(sheet_path.to_owned()); }
                        if ui.button("Afficher l’image").clicked() { self.reveal_capture_path(&PathBuf::from(sheet_path)); }
                    }
                });
                self.load_capture_preview(ui.ctx(), self.capture_selected_sheet);
                if let Some((index, texture)) = &self.capture_preview {
                    if *index == self.capture_selected_sheet {
                        ui.add(egui::Image::new((texture.id(), texture.size_vec2())).max_width(880.0).max_height(560.0));
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copier la timeline").clicked() {
                    if let Some(text) = report.get("timelineText").and_then(Value::as_str) { ui.ctx().copy_text(text.to_owned()); }
                }
                if ui.button("Copier le brief éditorial").clicked() {
                    if let Some(text) = report.get("aiPrompt").and_then(Value::as_str) { ui.ctx().copy_text(text.to_owned()); }
                }
            });
        }
        let recent_runs: Vec<Value> = self.script_history.iter().filter(|run| run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID)).cloned().collect();
        if !recent_runs.is_empty() {
            ui.add_space(10.0);
            ui.heading(format!("Historique des captures · {} exécution(s)", recent_runs.len()));
            let mut selected_run = None;
            egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                for run in &recent_runs {
                    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
                    let label = format!("{} · {} · {}", run.get("status").and_then(Value::as_str).unwrap_or("—"), run.get("createdAt").and_then(Value::as_str).unwrap_or("date inconnue"), run_id);
                    if ui.selectable_label(self.script_run.as_ref().and_then(|current| current.get("runId")).and_then(Value::as_str) == Some(run_id), label).clicked() {
                        selected_run = Some(run.clone());
                    }
                }
            });
            if let Some(run) = selected_run { self.script_run = Some(run); self.ensure_capture_report_loaded(); }
        }
        if ui.button("Actualiser l’historique").clicked() {
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }}));
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("Contrôles vidéo disponibles").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Vérifier les outils vidéo").clicked() {
                    self.script_selected_id = "video.tools-check".to_owned();
                    self.script_search.clear();
                    self.screen = Screen::Module;
                    self.selected_tool_id = "scripts".to_owned();
                }
                if ui.button("Ouvrir le préflight vidéo").clicked() {
                    self.script_selected_id = "video.preflight".to_owned();
                    self.script_search.clear();
                    self.screen = Screen::Module;
                    self.selected_tool_id = "scripts".to_owned();
                }
            });
        });
    }

    fn projects_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Projets et contexte actif");
        ui.label("Les projets Studio et leurs liaisons CapCut sont importés depuis l’ancien registre. Les identifiants saisis ne remplacent jamais une liaison vérifiée.");
        ui.add_space(8.0);
        if ui.button("Ouvrir l’aperçu d’import D1…").clicked() { self.screen = Screen::Import; }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.heading("Bibliothèque locale");
            if ui.button("Actualiser").clicked() { self.refresh_projects(); }
        });
        if self.projects.is_empty() {
            ui.label("Aucun projet importé. La création d’un nouveau dossier doit continuer à passer par project-dossier-manager.");
        }
        let project_rows = self.projects.clone();
        egui::ScrollArea::vertical().max_height(310.0).show(ui, |ui| {
            for project in &project_rows {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&project.title);
                        if project.project_id == self.project_id { ui.colored_label(egui::Color32::LIGHT_GREEN, "ACTIF"); }
                        if ui.button("Activer").clicked() { self.activate_project(project); }
                    });
                    ui.small(format!("projectId {} · révision {} · source {}", project.project_id, project.current_revision, project.source));
                    ui.small(format!("draftId CapCut : {} · titre {}", project.draft_id.as_deref().unwrap_or("non lié"), project.capcut_title.as_deref().unwrap_or("—")));
                });
            }
        });
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
    }

    fn import_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Prévisualiser l’import de la base D1");
        ui.label("La source est ouverte en lecture seule. Rien n’est copié dans Desktop avant ta confirmation dans cette fenêtre.");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Fichier SQLite");
            let response = ui.add(egui::TextEdit::singleline(&mut self.d1_source_path)
                .desired_width(ui.available_width() - 155.0)
                .hint_text("Chemin vers la base locale Wrangler · *.sqlite"));
            if response.changed() {
                self.d1_preview = None;
                self.d1_report = None;
            }
            if ui.button("Prévisualiser").clicked() { self.preview_d1_import(); }
        });
        ui.small("La confirmation relit l’empreinte affichée et s’arrête si la source a changé depuis cet aperçu.");
        if let Some(preview) = self.d1_preview.clone() {
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} projets", preview.project_count));
                ui.label(format!("{} nouveaux", preview.new_projects));
                ui.label(format!("{} identiques", preview.unchanged_projects));
                ui.label(format!("{} nouvelles révisions D1", preview.new_d1_revisions));
                ui.label(format!("{} conflits locaux conservés", preview.local_conflicts));
                ui.label(format!("{} liaisons sûres", preview.safe_links));
                ui.label(format!("{} liaisons bloquées", preview.blocked_links));
            });
            ui.small(format!("Source : {}", preview.source));
            ui.monospace(format!("Empreinte : {}", preview.source_fingerprint));
            egui::Grid::new("native-d1-import-preview").striped(true).num_columns(5).show(ui, |ui| {
                ui.strong("projectId"); ui.strong("Titre"); ui.strong("Import"); ui.strong("Liaison CapCut"); ui.strong("Détail"); ui.end_row();
                for project in &preview.projects {
                    ui.label(&project.project_id);
                    ui.label(&project.title);
                    ui.label(&project.import_action);
                    ui.label(&project.link_status);
                    ui.label(project.issue.as_deref().unwrap_or("—"));
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            let label = if preview.local_conflicts > 0 || preview.blocked_links > 0 {
                "Importer en gardant visibles les conflits et liaisons bloquées"
            } else {
                "Confirmer l’import dans Desktop"
            };
            if ui.button(label).clicked() { self.apply_d1_import(); }
            if ui.button("Effacer l’aperçu").clicked() { self.d1_preview = None; }
        }
        if let Some(report) = &self.d1_report {
            ui.add_space(10.0);
            ui.group(|ui| {
                ui.heading("Reçu d’import");
                ui.label(format!("{} projets · {} révisions · {} liaisons · {} conflits conservés · {} liaisons bloquées", report.projects_imported, report.revisions_added, report.links_added, report.conflicts_preserved, report.blocked_links));
                if report.idempotent_replay { ui.label("Cette source avait déjà été importée; aucune donnée n’a été réécrite."); }
                if ui.button("Copier le reçu JSON").clicked() {
                    if let Ok(json) = serde_json::to_string_pretty(report) { ui.ctx().copy_text(json); }
                }
            });
        }
        ui.add_space(18.0);
        ui.separator();
        ui.heading("Importer l’export localStorage / IndexedDB");
        ui.label("Dans l’ancien /tools, utilise « Exporter les données locales pour Desktop », puis sélectionne le JSON téléchargé. Les clés et enregistrements sont conservés dans SQLite; les blobs sont écrits sur disque avec leur empreinte.");
        ui.horizontal(|ui| {
            ui.label("Export JSON");
            let response = ui.add(egui::TextEdit::singleline(&mut self.browser_export_path)
                .desired_width(ui.available_width() - 150.0)
                .hint_text("track-content-browser-export-….json"));
            if response.changed() { self.browser_preview = None; self.browser_report = None; }
            if ui.button("Prévisualiser").clicked() { self.preview_browser_import(); }
        });
        ui.small("Limite actuelle de l’archive importable : 512 Mio. La copie navigateur source n’est jamais supprimée; l’empreinte doit être identique au moment de la confirmation.");
        if let Some(preview) = self.browser_preview.clone() {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.heading("Aperçu de l’archive navigateur");
                ui.label(format!("{} clés localStorage · {} bases IndexedDB · {} enregistrements · {} exécutions historiques · {} versions de projet · {:.1} Mio de données binaires · {} conflits locaux · {} liaisons bloquées",
                    preview.local_storage_key_count, preview.indexed_database_count, preview.indexed_record_count, preview.tool_runs_found, preview.project_versions_found,
                    preview.embedded_binary_bytes as f64 / 1_048_576.0, preview.local_conflicts, preview.blocked_links));
                ui.small(format!("Empreinte : {}", preview.source_fingerprint));
                if ui.button("Confirmer l’import navigateur").clicked() { self.apply_browser_import(); }
                if ui.button("Effacer cet aperçu").clicked() { self.browser_preview = None; }
            });
        }
        if let Some(report) = &self.browser_report {
            ui.add_space(8.0);
            ui.group(|ui| {
                ui.heading("Reçu d’import navigateur");
                ui.label(format!("{} entrées · {} exécutions intégrées · {} exécutions à vérifier · {} projets · {} révisions · {} conflits conservés · {} liaisons · {} fichiers · {} octets{}",
                    report.storage_entries_imported, report.tool_runs_imported, report.blocked_tool_runs, report.projects_imported, report.project_revisions_added, report.conflicts_preserved,
                    report.links_added, report.binary_files_imported, report.binary_bytes_imported,
                    if report.idempotent_replay { " · déjà importé" } else { "" }));
                if ui.button("Copier le reçu navigateur JSON").clicked() {
                    if let Ok(json) = serde_json::to_string_pretty(report) { ui.ctx().copy_text(json); }
                }
            });
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
    }

    fn reference_screen(&mut self, ui: &mut egui::Ui) {
        let Some(page) = crate::tool_catalog::REFERENCE_PAGES.iter().find(|page| page.id == self.selected_reference_id) else {
            ui.colored_label(egui::Color32::LIGHT_RED, "Ressource absente du catalogue.");
            return;
        };
        ui.heading(page.title);
        ui.label(page.summary);
        ui.colored_label(egui::Color32::YELLOW, page.native_status);
        ui.add_space(10.0);
        if page.id == "stickman-mocap" {
            self.stickman_mocap_page(ui);
        } else {
            self.stickman_template_page(ui);
        }
    }

    fn stickman_mocap_page(&mut self, ui: &mut egui::Ui) {
        self.stickman_video_player(ui);
        ui.horizontal_wrapped(|ui| {
            ui.label("5,00 s"); ui.label("150 images rendues"); ui.label("120 i/s source mocap"); ui.label("1080 × 1920");
        });
        ui.add_space(10.0);
        ui.heading("Prompt complet de continuité");
        ui.label(egui::RichText::new(crate::stickman::MASTER_PROMPT).monospace());
        ui.horizontal(|ui| {
            if ui.button("Copier le prompt maître").clicked() {
                ui.ctx().copy_text(crate::stickman::MASTER_PROMPT.to_owned());
                self.notice = Some("Prompt maître copié.".to_owned());
            }
            if ui.button("Exporter le MP4").clicked() { self.export_stickman_video(); }
            if ui.button("Exporter le manifeste JSON").clicked() { self.export_stickman_manifest(); }
            if ui.button("Créer une scène avec ce personnage →").clicked() {
                self.selected_reference_id = "stickman-template".to_owned();
                self.screen = Screen::Reference;
            }
        });
        ui.separator();
        ui.heading("Neuf positions de contrôle");
        ui.horizontal_wrapped(|ui| {
            for pose in crate::stickman::POSES {
                if ui.selectable_label(self.selected_pose_index == pose.index, format!("{} · {}", pose.index, pose.time)).clicked() {
                    self.selected_pose_index = pose.index;
                    self.pose_texture = None;
                }
            }
        });
        let pose = &crate::stickman::POSES[usize::from(self.selected_pose_index.saturating_sub(1)).min(crate::stickman::POSES.len() - 1)];
        let texture = self.load_pose_texture(ui.ctx(), pose.index);
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            if let Some(texture) = texture {
                ui.add(egui::Image::new((texture.id(), texture.size_vec2())).fit_to_exact_size(egui::vec2(270.0, 480.0)));
            }
            ui.vertical(|ui| {
                ui.heading(format!("Pose {:02} · {}", pose.index, pose.time));
                ui.label(egui::RichText::new(pose.name).strong());
                ui.add_space(6.0);
                ui.label(pose.prompt);
                ui.horizontal(|ui| {
                    if ui.button("Copier la consigne").clicked() {
                        ui.ctx().copy_text(pose.prompt.to_owned());
                        self.notice = Some(format!("Consigne de la pose {:02} copiée.", pose.index));
                    }
                    if ui.button("Exporter cette image").clicked() { self.export_stickman_pose(pose.index); }
                });
                ui.add_space(8.0);
                ui.label("Toutes les autres positions et consignes restent consultables ici :");
                for other in crate::stickman::POSES {
                    egui::CollapsingHeader::new(format!("Pose {:02} · {} · {}", other.index, other.time, other.name))
                        .id_salt(("mocap-pose", other.index))
                        .show(ui, |ui| {
                            ui.label(other.prompt);
                            ui.horizontal(|ui| {
                                if ui.button("Copier cette consigne").clicked() {
                                    ui.ctx().copy_text(other.prompt.to_owned());
                                    self.notice = Some(format!("Consigne de la pose {:02} copiée.", other.index));
                                }
                                if ui.button("Exporter cette pose").clicked() { self.export_stickman_pose(other.index); }
                            });
                        });
                }
            });
        });
        self.show_stickman_export_location(ui);
    }

    fn stickman_template_page(&mut self, ui: &mut egui::Ui) {
        self.stickman_video_player(ui);
        ui.heading("Choisir l’identité visuelle");
        for (index, preset) in crate::stickman::PRESETS.iter().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    let color = egui::Color32::from_rgb(preset.accent[0], preset.accent[1], preset.accent[2]);
                    ui.colored_label(color, "●");
                    if ui.selectable_label(self.selected_stickman_preset == index, preset.label).clicked() {
                        self.selected_stickman_preset = index;
                    }
                    ui.label(format!("Accent : {}", preset.accessory));
                });
                ui.label(preset.description);
            });
        }
        let preset = &crate::stickman::PRESETS[self.selected_stickman_preset.min(crate::stickman::PRESETS.len() - 1)];
        ui.label(format!("Preset sélectionné : {} · {}", preset.label, preset.id));
        ui.small("Le preset ajuste le prompt de cohérence. Le MP4 affiché et exporté reste le clip source commun aux trois variantes.");
        let prompt = crate::stickman::reuse_prompt(self.selected_stickman_preset);
        ui.heading("Prompt de cohérence pour ce preset");
        ui.label(egui::RichText::new(&prompt).monospace());
        ui.horizontal(|ui| {
            if ui.button("Copier le prompt de cohérence").clicked() {
                ui.ctx().copy_text(prompt.clone());
                self.notice = Some(format!("Prompt du preset « {} » copié.", preset.label));
            }
            if ui.button("Exporter le test MP4").clicked() { self.export_stickman_video(); }
            if ui.button("Exporter le manifeste JSON").clicked() { self.export_stickman_manifest(); }
            if ui.button("Exporter tous les fichiers du test").clicked() { self.export_stickman_bundle(); }
        });
        let preview_pose = &crate::stickman::POSES[4];
        let texture = self.load_pose_texture(ui.ctx(), preview_pose.index);
        if let Some(texture) = texture {
            ui.add(egui::Image::new((texture.id(), texture.size_vec2())).fit_to_exact_size(egui::vec2(270.0, 480.0)));
            ui.label(format!("Image de référence : {} · {}", preview_pose.name, preset.label));
        }
        self.show_stickman_export_location(ui);
    }

    fn stickman_video_player(&mut self, ui: &mut egui::Ui) {
        if self.stickman_player.external_video_path.take().is_some() {
            self.stop_stickman_player();
            self.stickman_player.playhead_ms = 0;
            self.stickman_player.texture = None;
        }
        self.stickman_player.external_duration_ms = None;
        self.video_preview_controls(ui, "Aperçu vidéo intégré", STICKMAN_PREVIEW_DURATION_MS);
    }

    fn artifact_video_preview_screen(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.artifact_video_preview_name.clone() else { return };
        let Some(path) = self.stickman_player.external_video_path.as_ref() else { return };
        if !path.is_file() {
            ui.colored_label(egui::Color32::LIGHT_RED, "Le fichier vidéo sélectionné n’existe plus dans le stockage Desktop.");
            return;
        }
        let duration_ms = self.stickman_player.active_duration_ms();
        ui.add_space(12.0);
        self.video_preview_controls(ui, &format!("Aperçu intégré · {name}"), duration_ms);
    }

    fn start_artifact_audio_preview(&mut self, name: String, storage_ref: String, expected_sha256: String) {
        self.close_artifact_audio_preview();
        self.artifact_audio_preview_name = Some(name);
        self.artifact_audio_preview_error = None;
        self.artifact_audio_preview_notice = None;
        self.artifact_audio_preview_loading = false;
        let source = match local_desktop_artifact_path(&storage_ref) {
            Ok(path) => path,
            Err(error) => { self.artifact_audio_preview_error = Some(error); return; }
        };
        let ffmpeg = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => { self.artifact_audio_preview_error = Some(error); return; }
        };
        let (sender, receiver) = mpsc::channel();
        self.artifact_audio_preview_receiver = Some(receiver);
        self.artifact_audio_preview_loading = true;
        std::thread::spawn(move || {
            let result = crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg);
            if let Err(std::sync::mpsc::SendError(Ok(path))) = sender.send(result) { let _ = std::fs::remove_file(path); }
        });
    }

    fn close_artifact_audio_preview(&mut self) {
        self.artifact_audio_player.close();
        if let Some(path) = self.artifact_audio_preview_wav_path.take() { let _ = std::fs::remove_file(path); }
        self.artifact_audio_preview_receiver = None;
        self.artifact_audio_preview_loading = false;
        self.artifact_audio_preview_name = None;
        self.artifact_audio_preview_error = None;
        self.artifact_audio_preview_notice = None;
    }

    fn poll_artifact_audio_preview(&mut self, ctx: &egui::Context) {
        if self.artifact_audio_preview_loading {
            let received = self.artifact_audio_preview_receiver.as_ref().map(|receiver| receiver.try_recv());
            match received {
                Some(Ok(Ok(path))) => {
                    self.artifact_audio_preview_receiver = None;
                    self.artifact_audio_preview_loading = false;
                    match self.artifact_audio_player.open(&path) {
                        Ok(duration_ms) => {
                            self.artifact_audio_preview_wav_path = Some(path);
                            self.artifact_audio_preview_error = None;
                            self.artifact_audio_preview_notice = Some(format!("Aperçu audio prêt · durée maximale {} s.", duration_ms / 1000));
                        }
                        Err(error) => {
                            let _ = std::fs::remove_file(path);
                            self.artifact_audio_preview_error = Some(error);
                        }
                    }
                }
                Some(Ok(Err(error))) => {
                    self.artifact_audio_preview_receiver = None;
                    self.artifact_audio_preview_loading = false;
                    self.artifact_audio_preview_error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.artifact_audio_preview_receiver = None;
                    self.artifact_audio_preview_loading = false;
                    self.artifact_audio_preview_error = Some("La préparation de l’aperçu audio s’est arrêtée sans résultat.".to_owned());
                }
                Some(Err(TryRecvError::Empty)) => ctx.request_repaint_after(Duration::from_millis(80)),
                None => {
                    self.artifact_audio_preview_loading = false;
                    self.artifact_audio_preview_error = Some("Le canal de préparation audio est indisponible.".to_owned());
                }
            }
        }
        if self.artifact_audio_player.is_open() {
            if let Err(error) = self.artifact_audio_player.refresh() {
                self.artifact_audio_player.close();
                self.artifact_audio_preview_error = Some(error);
            }
            if self.artifact_audio_player.is_playing() { ctx.request_repaint_after(Duration::from_millis(100)); }
        }
    }

    fn artifact_audio_preview_screen(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.artifact_audio_preview_name.clone() else { return };
        self.poll_artifact_audio_preview(ui.ctx());
        ui.add_space(12.0);
        ui.group(|ui| {
            ui.heading(format!("Écoute intégrée · {name}"));
            if self.artifact_audio_preview_loading {
                ui.horizontal(|ui| { ui.spinner(); ui.label("Vérification de l’empreinte et préparation de l’audio par FFmpeg…"); });
            }
            if self.artifact_audio_player.is_open() {
                ui.horizontal(|ui| {
                    let play_label = if self.artifact_audio_player.is_paused() { "Reprendre" } else { "Lire" };
                    if !self.artifact_audio_player.is_playing() && ui.button(play_label).clicked() {
                        if let Err(error) = self.artifact_audio_player.play() { self.artifact_audio_preview_error = Some(error); }
                    }
                    if self.artifact_audio_player.is_playing() && ui.button("Pause").clicked() {
                        if let Err(error) = self.artifact_audio_player.pause() { self.artifact_audio_preview_error = Some(error); }
                    }
                    if ui.button("Arrêter").clicked() {
                        if let Err(error) = self.artifact_audio_player.stop() { self.artifact_audio_preview_error = Some(error); }
                    }
                    if ui.button("Fermer l’écoute").clicked() {
                        self.close_artifact_audio_preview();
                    }
                });
                if self.artifact_audio_player.is_open() {
                    let duration_ms = self.artifact_audio_player.duration_ms();
                    let mut position_ms = self.artifact_audio_player.position_ms();
                    let response = ui.add_enabled(!self.artifact_audio_player.is_playing(),
                        egui::Slider::new(&mut position_ms, 0..=duration_ms).text("Position")
                            .custom_formatter(|value, _| format!("{:.2} s", value / 1000.0)));
                    if response.changed() {
                        if let Err(error) = self.artifact_audio_player.seek(position_ms) { self.artifact_audio_preview_error = Some(error); }
                    }
                    ui.small(format!("{:.2} s / {:.2} s · lecture native Windows · aperçu limité à 5 minutes",
                        self.artifact_audio_player.position_ms() as f64 / 1000.0, duration_ms as f64 / 1000.0));
                }
            }
            if let Some(notice) = &self.artifact_audio_preview_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
            if let Some(error) = &self.artifact_audio_preview_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        });
    }

    fn video_preview_controls(&mut self, ui: &mut egui::Ui, title: &str, duration_ms: u64) {
        self.poll_stickman_player(ui.ctx());
        let last_seek_ms = self.stickman_player.last_seek_ms();
        ui.group(|ui| {
            ui.heading(title);
            ui.horizontal(|ui| {
                if self.stickman_player.playing {
                    if ui.button("Pause").clicked() { self.stop_stickman_player(); }
                } else if ui.button("Lire").clicked() {
                    if self.stickman_player.playhead_ms >= duration_ms {
                        self.stickman_player.playhead_ms = 0;
                    }
                    self.start_stickman_player(true);
                }
                if ui.button("Recommencer").clicked() {
                    self.stop_stickman_player();
                    self.stickman_player.playhead_ms = 0;
                    self.start_stickman_player(true);
                }
                if ui.button("Afficher la position").clicked() && !self.stickman_player.playing {
                    self.start_stickman_player(false);
                }
            });
            ui.add_enabled_ui(!self.stickman_player.playing, |ui| {
                ui.add(egui::Slider::new(&mut self.stickman_player.playhead_ms, 0..=last_seek_ms)
                    .text("Position")
                    .custom_formatter(|value, _| format!("{:.2} s", value / 1000.0)));
            });
            ui.horizontal(|ui| {
                if let Some((_, texture)) = &self.stickman_player.texture {
                    ui.add(egui::Image::new((texture.id(), texture.size_vec2())).fit_to_exact_size(egui::vec2(270.0, 480.0)));
                } else {
                    ui.allocate_ui(egui::vec2(270.0, 480.0), |ui| {
                        ui.centered_and_justified(|ui| { ui.label("Lance l’aperçu pour lire la scène."); });
                    });
                }
                ui.vertical(|ui| {
                    let seconds = self.stickman_player.playhead_ms as f64 / 1000.0;
                    ui.label(format!("{seconds:.2} s / {:.2} s", duration_ms as f64 / 1000.0));
                    ui.label(format!("Aperçu à {} i/s", STICKMAN_PREVIEW_FPS));
                    ui.label("Décodage local dans la fenêtre Desktop.");
                    if let Some(error) = &self.stickman_player.error {
                        ui.colored_label(egui::Color32::LIGHT_RED, error);
                    }
                });
            });
        });
        if self.stickman_player.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(25));
        }
    }

    fn start_stickman_player(&mut self, realtime: bool) {
        self.stop_stickman_player();
        self.stickman_player.error = None;
        let source = if let Some(path) = self.stickman_player.external_video_path.as_ref() {
            path.clone()
        } else {
            match self.stickman_preview_file() {
                Ok(path) => path,
                Err(error) => { self.stickman_player.error = Some(error); return; }
            }
        };
        let executable = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => { self.stickman_player.error = Some(error); return; }
        };
        let duration_ms = self.stickman_player.active_duration_ms();
        let last_seek_ms = self.stickman_player.last_seek_ms();
        let start_ms = self.stickman_player.playhead_ms.min(last_seek_ms);
        let base_frame = ((start_ms * STICKMAN_PREVIEW_FPS + 500) / 1000) as usize;
        let start_seconds = start_ms as f64 / 1000.0;
        let remaining_seconds = duration_ms.saturating_sub(start_ms) as f64 / 1000.0;
        let source_text = source.to_string_lossy().into_owned();
        let seek_text = format!("{start_seconds:.3}");
        let remaining_text = format!("{remaining_seconds:.3}");
        let video_filter = format!(
            "fps={STICKMAN_PREVIEW_FPS},scale={STICKMAN_PREVIEW_WIDTH}:{STICKMAN_PREVIEW_HEIGHT}:force_original_aspect_ratio=decrease:flags=bicubic,pad={STICKMAN_PREVIEW_WIDTH}:{STICKMAN_PREVIEW_HEIGHT}:(ow-iw)/2:(oh-ih)/2,format=rgba"
        );
        let mut command = Command::new(executable);
        command.args([
            "-hide_banner", "-loglevel", "error", "-nostdin",
            "-ss", &seek_text,
        ]);
        if realtime { command.arg("-re"); }
        command.args([
            "-i", &source_text,
            "-vf", &video_filter,
            "-an", "-sn", "-dn", "-threads", "1",
        ]);
        if !realtime { command.args(["-frames:v", "1"]); }
        command.args(["-t", &remaining_text, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => { self.stickman_player.error = Some(format!("Le décodeur FFmpeg n’a pas démarré : {error}")); return; }
        };
        let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            self.stickman_player.error = Some("Les sorties du décodeur FFmpeg sont indisponibles.".to_owned());
            return;
        };
        let (frame_tx, frame_rx) = mpsc::sync_channel(2);
        let reader_thread = std::thread::Builder::new().name("desktop-video-frame-reader".to_owned()).spawn(move || {
            let mut output = stdout;
            let frame_bytes = (STICKMAN_PREVIEW_WIDTH * STICKMAN_PREVIEW_HEIGHT * 4) as usize;
            let mut frame_index = 0usize;
            let decode_result = loop {
                let mut rgba = vec![0u8; frame_bytes];
                match read_stickman_rgba_frame(&mut output, &mut rgba) {
                    Ok(true) => {
                        if frame_tx.send(StickmanFrameMessage::Frame { index: base_frame + frame_index, rgba }).is_err() { return; }
                        frame_index += 1;
                    }
                    Ok(false) => break Ok(()),
                    Err(error) => break Err(format!("Lecture de l’image décodée impossible : {error}")),
                }
            };
            let mut stderr_text = String::new();
            let _ = stderr.read_to_string(&mut stderr_text);
            let result = decode_result.map_err(|error| error.to_owned());
            let result = if result.is_ok() && !stderr_text.trim().is_empty() { Err(stderr_text.trim().to_owned()) } else { result };
            let _ = frame_tx.send(StickmanFrameMessage::Finished(result));
        });
        if let Err(error) = reader_thread {
            let _ = child.kill();
            let _ = child.wait();
            self.stickman_player.error = Some(format!("Le lecteur vidéo ne démarre pas : {error}"));
            return;
        }
        self.stickman_player.frame_rx = Some(frame_rx);
        self.stickman_player.child = Some(child);
        self.stickman_player.playing = true;
    }

    fn poll_stickman_player(&mut self, ctx: &egui::Context) {
        let duration_ms = self.stickman_player.active_duration_ms();
        let mut messages = Vec::new();
        if let Some(receiver) = &self.stickman_player.frame_rx {
            loop {
                match receiver.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
        }
        for message in messages {
            match message {
                StickmanFrameMessage::Frame { index, rgba } => {
                    let size = [STICKMAN_PREVIEW_WIDTH as usize, STICKMAN_PREVIEW_HEIGHT as usize];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                    let texture = ctx.load_texture(format!("stickman-video-frame-{index}"), image, egui::TextureOptions::LINEAR);
                    self.stickman_player.texture = Some((index, texture));
                    self.stickman_player.frame_index = index;
                    self.stickman_player.playhead_ms = ((((index + 1) * 1000) / STICKMAN_PREVIEW_FPS as usize) as u64)
                        .min(duration_ms);
                }
                StickmanFrameMessage::Finished(result) => {
                    if let Some(mut child) = self.stickman_player.child.take() {
                        match child.wait() {
                            Ok(status) if !status.success() && result.is_ok() => {
                                self.stickman_player.error = Some(format!("FFmpeg a terminé avec le code {status}."));
                            }
                            Err(error) => self.stickman_player.error = Some(format!("La lecture vidéo s’est arrêtée avec une erreur : {error}")),
                            _ => {}
                        }
                    }
                    if let Err(error) = result { self.stickman_player.error = Some(error); }
                    self.stickman_player.playing = false;
                    self.stickman_player.frame_rx = None;
                    let final_frame = (duration_ms * STICKMAN_PREVIEW_FPS / 1000).saturating_sub(1) as usize;
                    if self.stickman_player.error.is_none() && self.stickman_player.frame_index >= final_frame {
                        self.stickman_player.playhead_ms = duration_ms;
                    }
                }
            }
        }
    }

    fn stop_stickman_player(&mut self) {
        if let Some(mut child) = self.stickman_player.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.stickman_player.frame_rx = None;
        self.stickman_player.playing = false;
    }

    fn stickman_preview_file(&mut self) -> Result<PathBuf, String> {
        if let Some(path) = self.stickman_player.source_path.as_ref() {
            if path.is_file() { return Ok(path.clone()); }
        }
        let path = std::env::temp_dir().join(format!("track-content-stickman-preview-{}.mp4", uuid::Uuid::new_v4()));
        let mut file = OpenOptions::new().write(true).create_new(true).open(&path)
            .map_err(|error| format!("Impossible de créer le cache vidéo temporaire : {error}"))?;
        if let Err(error) = file.write_all(crate::stickman::DEMO_MP4) {
            let _ = std::fs::remove_file(&path);
            return Err(format!("Impossible de préparer l’aperçu vidéo : {error}"));
        }
        self.stickman_player.source_path = Some(path.clone());
        Ok(path)
    }

    fn ffmpeg_executable() -> Result<PathBuf, String> {
        let executable = std::env::current_exe().map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
        for directory in executable.ancestors() {
            let bundled = directory.join("runtime").join("ffmpeg.exe");
            if bundled.is_file() { return Ok(bundled); }
        }
        if cfg!(debug_assertions) { return Ok(PathBuf::from("ffmpeg")); }
        Err("FFmpeg embarqué absent de runtime/ffmpeg.exe; le lecteur vidéo de l’installation est incomplet.".to_owned())
    }

    fn load_pose_texture(&mut self, ctx: &egui::Context, pose_index: u8) -> Option<egui::TextureHandle> {
        if let Some((loaded_index, texture)) = &self.pose_texture {
            if *loaded_index == pose_index { return Some(texture.clone()); }
        }
        let pose = crate::stickman::POSES.iter().find(|pose| pose.index == pose_index)?;
        let decoded = match image::load_from_memory(pose.png) {
            Ok(image) => image.to_rgba8(),
            Err(error) => {
                self.error = Some(format!("Impossible de lire l’image de la pose {pose_index} : {error}"));
                return None;
            }
        };
        let size = [decoded.width() as usize, decoded.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(format!("stickman-pose-{pose_index}"), color_image, egui::TextureOptions::LINEAR);
        self.pose_texture = Some((pose_index, texture.clone()));
        Some(texture)
    }

    fn stickman_resource_dir() -> Result<PathBuf, String> {
        let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA est absent; impossible de déterminer le dossier d’export Desktop.".to_owned())?;
        Ok(local_app_data.join("TrackContent").join("Desktop").join("resources"))
    }

    fn export_stickman_video(&mut self) {
        self.exported_resource_path = None;
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_video(&root)) {
            Ok(path) => { self.exported_resource_path = Some(path.clone()); self.notice = Some(format!("MP4 exporté : {path}")); self.error = None; }
            Err(error) => self.error = Some(error),
        }
    }

    fn export_stickman_manifest(&mut self) {
        self.exported_resource_path = None;
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_manifest(&root)) {
            Ok(path) => { self.exported_resource_path = Some(path.clone()); self.notice = Some(format!("Manifeste exporté : {path}")); self.error = None; }
            Err(error) => self.error = Some(error),
        }
    }

    fn export_stickman_pose(&mut self, pose_index: u8) {
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_pose(&root, pose_index)) {
            Ok(path) => { self.exported_resource_path = Some(path.clone()); self.notice = Some(format!("Image exportée : {path}")); self.error = None; }
            Err(error) => self.error = Some(error),
        }
    }

    fn export_stickman_bundle(&mut self) {
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_bundle(&root)) {
            Ok(paths) => {
                self.exported_resource_path = paths.first().cloned();
                self.notice = Some(format!("{} fichiers stickman exportés dans {}", paths.len(), Self::stickman_resource_dir().map(|path| path.display().to_string()).unwrap_or_default()));
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn show_stickman_export_location(&self, ui: &mut egui::Ui) {
        if let Some(path) = &self.exported_resource_path {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Fichier accessible : {path}"));
                if ui.small_button("Copier le chemin").clicked() { ui.ctx().copy_text(path.clone()); }
                if path.to_lowercase().ends_with(".mp4") && ui.small_button("Lire le MP4").clicked() {
                    if let Err(error) = Command::new("explorer.exe").arg(path).spawn() {
                        ui.colored_label(egui::Color32::LIGHT_RED, format!("Impossible d’ouvrir le lecteur vidéo : {error}"));
                    }
                }
                if ui.small_button("Afficher les ressources").clicked() {
                    if let Ok(root) = Self::stickman_resource_dir() {
                        if let Err(error) = Command::new("explorer.exe").arg(root).spawn() {
                            ui.colored_label(egui::Color32::LIGHT_RED, format!("Impossible d’ouvrir le dossier des ressources : {error}"));
                        }
                    }
                }
            });
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
    }

    fn production_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Préparer une production");
        ui.label("Choisis un profil éditorial et ses règles de ressources avant de construire le plan.");
        ui.add_space(16.0);
        let choices: Vec<(usize, String)> = self.recipes.iter().enumerate().map(|(index, recipe)| (index, recipe.title.clone())).collect();
        let selected_label = choices.iter().find(|(index, _)| *index == self.selected_recipe).map(|(_, title)| title.as_str()).unwrap_or("Aucune recette");
        egui::ComboBox::from_label("Profil de production").selected_text(selected_label).show_ui(ui, |ui| {
            for (index, title) in choices {
                if ui.selectable_value(&mut self.selected_recipe, index, title).changed() {
                    self.current_plan = None;
                    self.error = None;
                }
            }
        });
        let Some(recipe) = self.selected_recipe() else {
            ui.colored_label(egui::Color32::LIGHT_RED, "Le catalogue de recettes est indisponible.");
            return;
        };
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new(&recipe.content_family).strong());
            ui.label(format!("Approche : {}", recipe.production_approach));
            ui.label(format!("Règle des ressources : {}", recipe.media_mode));
            ui.label(&recipe.summary);
        });
        ui.add_space(16.0);
        ui.label(egui::RichText::new("Projet").strong());
        ui.add(egui::TextEdit::singleline(&mut self.project_title).hint_text("Titre du projet"));
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Résultat attendu").strong());
        ui.add(egui::TextEdit::multiline(&mut self.brief).desired_rows(4).hint_text("Décris ce que le public doit apprendre, comprendre ou voir."));

        if !recipe.inputs.is_empty() {
            ui.add_space(16.0);
            ui.label(egui::RichText::new("Sources nécessaires").strong());
            for input in &recipe.inputs {
                ui.add_space(5.0);
                let value = self.input_values.entry(input.id.clone()).or_default();
                ui.horizontal(|ui| {
                    let requirement = if input.required { "À fournir" } else if input.agent_can_create { "Facultative · l’agent peut la créer" } else { "Facultative" };
                    ui.label(requirement);
                    ui.vertical(|ui| {
                        ui.label(&input.label);
                        match input.kind {
                            crate::domain::InputKind::Text => {
                                ui.add(egui::TextEdit::multiline(value).desired_rows(3).desired_width(ui.available_width()).hint_text("Notes complémentaires"));
                            }
                            _ => {
                                ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()).hint_text("Chemin complet du fichier ou du dossier"));
                            }
                        }
                        ui.small(&input.description);
                    });
                });
            }
        } else {
            ui.add_space(16.0);
            ui.label("Aucun média source n’est requis pour préparer cette recette.");
        }
        ui.add_space(14.0);
        if ui.button("Construire et enregistrer le plan").clicked() { self.create_plan(); }
        if let Some(error) = &self.error {
            ui.add_space(8.0);
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if let Some(notice) = &self.notice {
            ui.add_space(8.0);
            ui.colored_label(egui::Color32::LIGHT_GREEN, notice);
        }
        if let Some(plan) = self.current_plan.clone() {
            ui.add_space(20.0);
            self.show_plan(ui, &plan);
        }
    }

    fn show_plan(&mut self, ui: &mut egui::Ui, plan: &RunPlan) {
        ui.separator();
        ui.heading("Plan de production");
        ui.horizontal(|ui| {
            ui.label(format!("{} · recette v{}", plan.recipe_id, plan.recipe_version));
            ui.label("·");
            ui.label(&plan.production_approach);
            ui.label("·");
            ui.label(plan.media_mode.to_string());
            ui.label("·");
            ui.label(format!("{} tâches", plan.tasks.len()));
        });
        ui.horizontal(|ui| {
            ui.label(format!("État : {}", plan.status));
            if ui.button("Recharger le plan").clicked() { self.reload_current_run(&plan.run_id); }
            let has_local = plan.tasks.iter().any(|task| task.local_operation.is_some());
            if ui.add_enabled(has_local && !self.worker_active, egui::Button::new(if self.worker_active { "Contrôles en cours…" } else { "Exécuter / reprendre les contrôles locaux" })).clicked() {
                self.start_checks();
            }
            if ui.button("Copier le plan JSON").clicked() {
                match serde_json::to_string_pretty(plan) {
                    Ok(json) => ui.ctx().copy_text(json),
                    Err(error) => self.error = Some(format!("Impossible de sérialiser le plan : {error}")),
                }
            }
        });
        egui::Grid::new("planned-tasks").striped(true).num_columns(7).show(ui, |ui| {
            ui.strong("Ordre"); ui.strong("Étape"); ui.strong("Traitement"); ui.strong("État"); ui.strong("Verrous"); ui.strong("Budget déclaré"); ui.strong("Durée"); ui.end_row();
            for task in &plan.tasks {
                ui.label(task.sequence.to_string());
                ui.vertical(|ui| {
                    ui.label(&task.title);
                    ui.small(&task.id);
                    if let Some(operation) = task.local_operation { ui.small(operation.to_string()); }
                    if task.result.is_some() { ui.small("Résultat enregistré — détails disponibles ci-dessous"); }
                    if let Some(error) = &task.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                });
                ui.label(task.executor.to_string());
                ui.label(&task.status);
                ui.label(if task.resource_locks.is_empty() { "—".to_owned() } else { task.resource_locks.join(", ") });
                ui.label(task.resource_estimate.as_ref()
                    .map(|estimate| format!("{} Mio · {} thread(s)", estimate.memory_mib, estimate.cpu_threads))
                    .unwrap_or_else(|| "—".to_owned()));
                ui.label(task.duration_ms.map(format_duration).unwrap_or_else(|| "—".to_owned()));
                ui.end_row();
            }
        });
        let measured_operations: Vec<u64> = plan.tasks.iter()
            .filter(|task| task.local_operation.is_some())
            .filter_map(|task| task.duration_ms)
            .collect();
        if !measured_operations.is_empty() {
            let total_ms = measured_operations.iter().copied().sum::<u64>();
            ui.small(format!(
                "Durée cumulée des opérations locales mesurées : {} sur {} étape(s).",
                format_duration(total_ms), measured_operations.len()
            ));
        }
        if plan.tasks.iter().any(|task| task.resource_estimate.is_some()) {
            ui.small("Les budgets RAM/CPU sont des estimations d’admission provisoires, pas des pics mesurés.");
        }
        for task in plan.tasks.iter().filter(|task| task.result.is_some()) {
            if let Some(result) = &task.result {
                egui::CollapsingHeader::new(format!("Résultat enregistré — {}", task.title))
                    .id_salt(("agent-result", &plan.run_id, &task.id))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("Copier le résultat").clicked() { ui.ctx().copy_text(result.clone()); }
                        });
                        ui.add(egui::TextEdit::multiline(&mut result.as_str())
                            .desired_rows(8)
                            .desired_width(ui.available_width())
                            .interactive(false));
                        if let Ok(result_value) = serde_json::from_str::<Value>(result) {
                            self.show_sound_effect_cues(ui, &result_value);
                        }
                    });
            }
        }
        for task in plan.tasks.iter().filter(|task| task.executor == crate::domain::ExecutorKind::HumanReview && task.status == "awaiting_review") {
            let dependencies_ready = task.depends_on.iter().all(|dependency| {
                plan.tasks.iter().any(|candidate| candidate.id == *dependency && candidate.status == "completed")
            });
            if !dependencies_ready { continue; }
            ui.add_space(10.0);
            ui.group(|ui| {
                ui.heading("Revue humaine requise");
                ui.label("Lis les résultats agent ci-dessus, puis décide si ce plan peut être conservé pour la suite.");
                let note = self.review_notes.entry(task.id.clone()).or_default();
                ui.add(egui::TextEdit::multiline(note)
                    .desired_rows(3)
                    .desired_width(ui.available_width())
                    .hint_text("Note facultative si tu approuves; obligatoire si tu refuses."));
                ui.horizontal(|ui| {
                    if ui.button("Approuver le plan").clicked() { self.decide_review(&task.id, true); }
                    if ui.button("Refuser cette version").clicked() { self.decide_review(&task.id, false); }
                });
            });
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        ui.small(format!("Identifiant : {}", plan.run_id));
    }

    fn show_sound_effect_cues(&self, ui: &mut egui::Ui, result: &Value) {
        let Some(segments) = result.get("segments").and_then(Value::as_array) else { return; };
        let cue_count = segments.iter()
            .filter_map(|segment| segment.get("sound_effects").and_then(Value::as_array))
            .map(Vec::len)
            .sum::<usize>();
        let has_sound_design = segments.iter().any(|segment| segment.get("sound_effects").is_some());
        if !has_sound_design { return; }

        ui.add_space(8.0);
        ui.collapsing(format!("Repères d’effets sonores · {cue_count}"), |ui| {
            ui.small("Ces repères préparent la recherche et le placement dans CapCut. Ils ne modifient pas la timeline.");
            if cue_count == 0 {
                ui.label("Aucun effet sonore n’est recommandé pour ces scènes.");
            }
            for segment in segments {
                let cues = segment.get("sound_effects").and_then(Value::as_array).cloned().unwrap_or_default();
                if cues.is_empty() { continue; }
                let segment_id = segment.get("id").and_then(Value::as_str).unwrap_or("Scène");
                ui.add_space(6.0);
                ui.group(|ui| {
                    ui.strong(format!("Scène {segment_id}"));
                    for cue in &cues {
                        let cue_id = cue.get("id").and_then(Value::as_str).unwrap_or("cue");
                        let category = cue.get("category").and_then(Value::as_str).unwrap_or("effet");
                        let offset_ms = cue.get("offset_ms").and_then(Value::as_u64).unwrap_or(0);
                        let position = format!("{:02}:{:02}.{:03}", offset_ms / 60_000, (offset_ms / 1000) % 60, offset_ms % 1000);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(format!("{position} · {category}")).strong());
                            ui.label(format!("({cue_id})"));
                        });
                        if let Some(description) = cue.get("description").and_then(Value::as_str) {
                            ui.label(description);
                        }
                        if let Some(purpose) = cue.get("purpose").and_then(Value::as_str) {
                            ui.small(format!("Intention : {purpose}"));
                        }
                        let source = match cue.get("source").and_then(Value::as_str) {
                            Some("capcut_library") => "Bibliothèque d’effets sonores CapCut".to_owned(),
                            Some("project_asset") => format!("Audio fourni · {} · entrée {}", cue.get("source_asset").and_then(Value::as_str).unwrap_or("fichier inconnu"), cue.get("source_input_id").and_then(Value::as_str).unwrap_or("inconnue")),
                            _ => "Source à préciser".to_owned(),
                        };
                        let level = cue.get("mix_level").and_then(Value::as_str).unwrap_or("balanced");
                        let duration_ms = cue.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);
                        let fade_in_ms = cue.get("fade_in_ms").and_then(Value::as_u64).unwrap_or(0);
                        let fade_out_ms = cue.get("fade_out_ms").and_then(Value::as_u64).unwrap_or(0);
                        ui.small(format!("Source : {source} · niveau : {level} · durée indicative : {duration_ms} ms · fondus entrée/sortie : {fade_in_ms}/{fade_out_ms} ms"));
                        let terms = cue.get("search_terms").and_then(Value::as_array).into_iter().flatten()
                            .filter_map(Value::as_str).collect::<Vec<_>>();
                        if !terms.is_empty() {
                            let search = terms.join(" ");
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("À rechercher : {search}"));
                                if ui.small_button("Copier les mots-clés").clicked() { ui.ctx().copy_text(search); }
                            });
                        }
                        ui.separator();
                    }
                });
            }
        });
    }

    fn history_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Opérations et résultats");
        ui.label(format!("Plans natifs sur cet ordinateur et exécutions de scripts du projet actif ({})", if self.project_id.is_empty() { "desktop-global" } else { self.project_id.as_str() }));
        ui.label("Les plans et les scripts sont conservés par leurs stockages existants. Les sorties média restent sur disque; seuls les chemins déclarés par un moteur peuvent être consultés ici.");
        ui.add_space(8.0);
        let mut available_statuses = vec!["Tous".to_owned()];
        available_statuses.extend(self.history.iter().map(|run| run.status.clone()));
        available_statuses.extend(self.script_history.iter().filter_map(|run| run.get("status").and_then(Value::as_str).map(str::to_owned)));
        available_statuses.extend(self.operations.iter().map(|operation| operation.status.clone()));
        available_statuses.sort();
        available_statuses.dedup();
        if !available_statuses.iter().any(|status| status == &self.operations_status) {
            self.operations_status = "Tous".to_owned();
        }
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(egui::TextEdit::singleline(&mut self.operations_search).hint_text("projet, recette, script ou identifiant…").desired_width(360.0));
            ui.label("Statut");
            egui::ComboBox::from_id_salt("operations-status-filter")
                .selected_text(&self.operations_status)
                .show_ui(ui, |ui| {
                    for status in &available_statuses {
                        ui.selectable_value(&mut self.operations_status, status.clone(), status);
                    }
                });
            if ui.button("Actualiser").clicked() { self.refresh_operations(); }
        });
        ui.small(format!("{} plan(s) natif(s) chargés · {} exécution(s) de script dans le périmètre actif", self.history.len(), self.script_history.len()));
        ui.add_space(10.0);

        let query = self.operations_search.trim().to_lowercase();
        let status_filter = self.operations_status.clone();
        let mut artifact_action_error = None;
        let mut artifact_action_notice = None;
        let mut requested_video_preview: Option<(String, PathBuf, u64)> = None;
        let mut requested_image_preview: Option<(String, String, String)> = None;
        let mut requested_audio_preview: Option<(String, String, String)> = None;
        let native_runs: Vec<RunSummary> = self.history.iter().filter(|run| {
            (status_filter == "Tous" || run.status == status_filter)
                && (query.is_empty() || run.project_title.to_lowercase().contains(&query)
                    || run.recipe_id.to_lowercase().contains(&query) || run.run_id.to_lowercase().contains(&query)
                    || run.status.to_lowercase().contains(&query))
        }).cloned().collect();
        let script_runs: Vec<(usize, String, String)> = self.script_history.iter().enumerate().filter_map(|(index, run)| {
            let run_status = run.get("status").and_then(Value::as_str).unwrap_or("unknown");
            let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
            let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or("script inconnu");
            let error = run.get("error").and_then(Value::as_str).unwrap_or("");
            let matches_status = status_filter == "Tous" || run_status == status_filter;
            let matches_query = query.is_empty() || script_id.to_lowercase().contains(&query)
                || run_id.to_lowercase().contains(&query) || run_status.to_lowercase().contains(&query)
                || error.to_lowercase().contains(&query);
            (matches_status && matches_query).then(|| (index, run_id.to_owned(), script_id.to_owned()))
        }).collect();

        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new(format!("Plans natifs · {}", native_runs.len())).strong());
                if native_runs.is_empty() { ui.small("Aucun plan ne correspond aux filtres."); }
                egui::ScrollArea::vertical().max_height(370.0).show(ui, |ui| {
                    for run in &native_runs {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&run.project_title);
                                ui.label(format!("{} · v{}", run.recipe_id, run.recipe_version));
                                ui.label(&run.status);
                                if ui.button("Ouvrir le plan").clicked() { self.open_run(&run.run_id); }
                            });
                            ui.small(format!("{} · {}", run.run_id, format_timestamp(run.created_at_ms)));
                        });
                        ui.add_space(5.0);
                    }
                });
            });
            columns[1].group(|ui| {
                ui.label(egui::RichText::new(format!("Scripts agents · {}", script_runs.len())).strong());
                if self.script_bridge.is_none() {
                    ui.colored_label(egui::Color32::YELLOW, "Le registre Node n’est pas disponible dans cette installation.");
                } else if self.script_history.is_empty() {
                    ui.small("Aucune exécution de script dans le périmètre actif, ou l’historique est encore en chargement.");
                }
                let mut selected_script_id = None;
                egui::ScrollArea::vertical().max_height(370.0).show(ui, |ui| {
                    for (index, run_id, script_id) in &script_runs {
                        let run = &self.script_history[*index];
                        let status = run.get("status").and_then(Value::as_str).unwrap_or("unknown");
                        let created = run.get("createdAt").and_then(Value::as_str).unwrap_or("date inconnue");
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.strong(script_id);
                                ui.label(status);
                                if ui.selectable_label(self.script_run.as_ref().and_then(|item| item.get("runId")).and_then(Value::as_str) == Some(run_id.as_str()), "Détails").clicked() {
                                    selected_script_id = Some(run_id.clone());
                                }
                            });
                            ui.small(format!("{created} · {run_id}"));
                            if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                        });
                        ui.add_space(5.0);
                    }
                });
                if let Some(run_id) = selected_script_id {
                    if let Some(run) = self.script_history.iter().find(|item| item.get("runId").and_then(Value::as_str) == Some(run_id.as_str())) {
                        self.script_run = Some(run.clone());
                    }
                }
            });
        });

        if !self.project_id.trim().is_empty() {
            ui.add_space(10.0);
            ui.columns(2, |columns| {
                columns[0].group(|ui| {
                    ui.label(egui::RichText::new(format!("Opérations persistées · {}", self.operations.iter().filter(|operation| {
                        (status_filter == "Tous" || operation.status == status_filter)
                            && (query.is_empty() || operation.tool_id.to_lowercase().contains(&query)
                                || operation.operation_id.to_lowercase().contains(&query)
                                || operation.status.to_lowercase().contains(&query)
                                || operation.error.as_deref().unwrap_or("").to_lowercase().contains(&query))
                    }).count())).strong());
                    if self.operations.is_empty() { ui.small("Aucune opération n’est enregistrée pour ce projet."); }
                    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                        for operation in self.operations.iter().filter(|operation| {
                            (status_filter == "Tous" || operation.status == status_filter)
                                && (query.is_empty() || operation.tool_id.to_lowercase().contains(&query)
                                    || operation.operation_id.to_lowercase().contains(&query)
                                    || operation.status.to_lowercase().contains(&query)
                                    || operation.error.as_deref().unwrap_or("").to_lowercase().contains(&query))
                        }) {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(&operation.tool_id);
                                    ui.label(&operation.status);
                                    if ui.small_button("Copier les sorties JSON").clicked() {
                                        ui.ctx().copy_text(serde_json::to_string_pretty(&operation.outputs).unwrap_or_default());
                                    }
                                });
                                ui.small(format!("{} · {}", operation.operation_id, format_timestamp(operation.created_at_ms)));
                                if let Some(error) = &operation.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                                ui.monospace(serde_json::to_string_pretty(&operation.outputs).unwrap_or_default());
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
                columns[1].group(|ui| {
                    ui.label(egui::RichText::new(format!("Artefacts persistés · {}", self.artifacts.iter().filter(|artifact| {
                        query.is_empty() || artifact.name.to_lowercase().contains(&query)
                            || artifact.tool_id.to_lowercase().contains(&query)
                            || artifact.artifact_id.to_lowercase().contains(&query)
                            || artifact.kind.to_lowercase().contains(&query)
                            || artifact.storage_ref.to_lowercase().contains(&query)
                            || artifact.sha256.to_lowercase().contains(&query)
                    }).count())).strong());
                    if self.artifacts.is_empty() { ui.small("Aucun artefact n’est enregistré pour ce projet."); }
                    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                        for artifact in self.artifacts.iter().filter(|artifact| {
                            query.is_empty() || artifact.name.to_lowercase().contains(&query)
                                || artifact.tool_id.to_lowercase().contains(&query)
                                || artifact.artifact_id.to_lowercase().contains(&query)
                                || artifact.kind.to_lowercase().contains(&query)
                                || artifact.storage_ref.to_lowercase().contains(&query)
                                || artifact.sha256.to_lowercase().contains(&query)
                        }) {
                            ui.group(|ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(&artifact.name);
                                    ui.label(format!("{} · {}", artifact.kind, artifact.mime_type));
                                    if ui.small_button("Copier la référence").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                                    if ui.small_button("Ouvrir").clicked() {
                                        match local_desktop_artifact_path(&artifact.storage_ref) {
                                            Ok(path) => match Command::new("explorer.exe").arg(path).spawn() {
                                                Ok(_) => artifact_action_notice = Some(format!("Ouverture demandée : {}", artifact.name)),
                                                Err(error) => artifact_action_error = Some(format!("Impossible d’ouvrir l’artefact : {error}")),
                                            },
                                            Err(error) => artifact_action_error = Some(error),
                                        }
                                    }
                                    if ui.small_button("Afficher le dossier").clicked() {
                                        match local_desktop_artifact_path(&artifact.storage_ref) {
                                            Ok(path) => match Command::new("explorer.exe").arg("/select,").arg(path).spawn() {
                                                Ok(_) => artifact_action_notice = Some(format!("Dossier de « {} » affiché.", artifact.name)),
                                                Err(error) => artifact_action_error = Some(format!("Impossible d’afficher le dossier de l’artefact : {error}")),
                                            },
                                            Err(error) => artifact_action_error = Some(error),
                                        }
                                    }
                                    let is_video = artifact.kind.eq_ignore_ascii_case("video")
                                        || artifact.mime_type.to_ascii_lowercase().starts_with("video/")
                                        || std::path::Path::new(&artifact.storage_ref).extension().and_then(|extension| extension.to_str())
                                            .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "mp4" | "webm" | "mov" | "mkv" | "avi"));
                                    if is_video && ui.small_button("Aperçu intégré").clicked() {
                                        match local_desktop_artifact_path(&artifact.storage_ref) {
                                            Ok(path) => {
                                                let seconds = artifact.metadata.get("durationSeconds").or_else(|| artifact.metadata.get("duration"))
                                                    .and_then(Value::as_f64).filter(|seconds| seconds.is_finite() && *seconds > 0.0)
                                                    .unwrap_or(10.0).clamp(1.0, 300.0);
                                                requested_video_preview = Some((artifact.name.clone(), path, (seconds * 1000.0).round() as u64));
                                            }
                                            Err(error) => artifact_action_error = Some(error),
                                        }
                                    }
                                    let is_image = artifact.kind.eq_ignore_ascii_case("image")
                                        || artifact.mime_type.to_ascii_lowercase().starts_with("image/");
                                    if is_image && ui.small_button("Aperçu image").clicked() {
                                        requested_image_preview = Some((artifact.name.clone(), artifact.storage_ref.clone(), artifact.sha256.clone()));
                                    }
                                    let is_audio = artifact.kind.eq_ignore_ascii_case("audio")
                                        || artifact.mime_type.to_ascii_lowercase().starts_with("audio/")
                                        || std::path::Path::new(&artifact.storage_ref).extension().and_then(|extension| extension.to_str())
                                            .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma"));
                                    if is_audio && ui.small_button("Écouter dans Desktop").clicked() {
                                        requested_audio_preview = Some((artifact.name.clone(), artifact.storage_ref.clone(), artifact.sha256.clone()));
                                    }
                                    let text_extension = std::path::Path::new(&artifact.storage_ref)
                                        .extension().and_then(|extension| extension.to_str())
                                        .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "json" | "txt" | "md" | "srt" | "vtt" | "csv"));
                                    if text_extension && ui.small_button("Copier le contenu").clicked() {
                                        match local_desktop_artifact_path(&artifact.storage_ref).and_then(|path| {
                                            let metadata = std::fs::metadata(&path).map_err(|error| format!("Impossible de lire la taille de l’artefact : {error}"))?;
                                            if metadata.len() > 4 * 1024 * 1024 {
                                                return Err("Le contenu dépasse 4 Mio; ouvre le fichier depuis le dossier Desktop.".to_owned());
                                            }
                                            std::fs::read_to_string(path).map_err(|error| format!("Impossible de lire le contenu texte de l’artefact : {error}"))
                                        }) {
                                            Ok(content) => {
                                                ui.ctx().copy_text(content);
                                                artifact_action_notice = Some(format!("Contenu de « {} » copié.", artifact.name));
                                            }
                                            Err(error) => artifact_action_error = Some(error),
                                        }
                                    }
                                });
                                ui.small(format!("{} · {} · SHA-256 {}", artifact.tool_id, artifact.artifact_id, artifact.sha256));
                                ui.monospace(&artifact.storage_ref);
                                if let Some(prompt) = &artifact.prompt {
                                    ui.horizontal(|ui| {
                                        ui.label("Prompt enregistré");
                                        if ui.small_button("Copier le prompt").clicked() { ui.ctx().copy_text(prompt.clone()); }
                                    });
                                    ui.monospace(prompt);
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
        }
        if let Some((name, path, duration_ms)) = requested_video_preview {
            self.stop_stickman_player();
            self.stickman_player.external_video_path = Some(path);
            self.stickman_player.external_duration_ms = Some(duration_ms);
            self.stickman_player.playhead_ms = 0;
            self.stickman_player.texture = None;
            self.stickman_player.error = None;
            self.artifact_video_preview_name = Some(name.clone());
            artifact_action_notice = Some(format!("Aperçu Desktop prêt : {name}"));
        }
        if let Some((name, storage_ref, expected_sha256)) = requested_image_preview {
            match decode_desktop_artifact_image(&storage_ref, &expected_sha256) {
                Ok((_path, image)) => {
                    let texture = ui.ctx().load_texture(format!("artifact-image-{name}"), image, egui::TextureOptions::LINEAR);
                    self.artifact_image_preview = Some((name.clone(), texture));
                    artifact_action_notice = Some(format!("Aperçu image prêt : {name}"));
                }
                Err(error) => artifact_action_error = Some(error),
            }
        }
        self.artifact_video_preview_screen(ui);
        if let Some((name, storage_ref, expected_sha256)) = requested_audio_preview {
            self.start_artifact_audio_preview(name, storage_ref, expected_sha256);
        }
        self.artifact_audio_preview_screen(ui);
        if let Some((name, texture)) = &self.artifact_image_preview {
            ui.add_space(12.0);
            ui.group(|ui| {
                ui.heading(format!("Aperçu intégré · {name}"));
                ui.add(egui::Image::new((texture.id(), texture.size_vec2())).max_width(900.0).max_height(620.0));
                ui.small("Image décodée dans Desktop · limite 20 Mio et 24 mégapixels.");
            });
        }
        if let Some(error) = artifact_action_error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = artifact_action_notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }

        if let Some(run) = &self.script_run {
            ui.add_space(10.0);
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Détail du script sélectionné").strong());
                    ui.label(format!("{} · {} · {}", run.get("scriptId").and_then(Value::as_str).unwrap_or("—"), run.get("status").and_then(Value::as_str).unwrap_or("—"), run.get("runId").and_then(Value::as_str).unwrap_or("—")));
                });
                if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                if let Some(steps) = run.get("steps").and_then(Value::as_array) {
                    ui.label("Étapes");
                    for step in steps {
                        ui.small(format!("{} · {}", step.get("label").and_then(Value::as_str).or_else(|| step.get("stepId").and_then(Value::as_str)).unwrap_or("étape"), step.get("status").and_then(Value::as_str).unwrap_or("—")));
                    }
                }
                if let Some(outputs) = run.get("outputs") {
                    ui.label("Sorties déclarées par le moteur");
                    ui.monospace(serde_json::to_string_pretty(outputs).unwrap_or_default());
                } else {
                    ui.small("Ce moteur n’a pas enregistré de références d’artefacts pour cette exécution.");
                }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    ui.horizontal(|ui| {
                        ui.label(format!("Journaux · {} ligne(s)", logs.len()));
                        if ui.button("Copier les journaux").clicked() {
                            let text = logs.iter().map(|entry| format!("{} [{}] {}", entry.get("timestamp").and_then(Value::as_str).unwrap_or(""), entry.get("stream").and_then(Value::as_str).unwrap_or(""), entry.get("message").and_then(Value::as_str).unwrap_or(""))).collect::<Vec<_>>().join("\n");
                            ui.ctx().copy_text(text);
                        }
                    });
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for entry in logs.iter().rev().take(100).rev() {
                            let message = entry.get("message").and_then(Value::as_str).unwrap_or("");
                            ui.horizontal(|ui| {
                                ui.monospace(message);
                                if !message.is_empty() && ui.small_button("Copier").clicked() { ui.ctx().copy_text(message.to_owned()); }
                            });
                        }
                    });
                }
            });
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
    }
}

fn format_timestamp(timestamp_ms: i64) -> String {
    if timestamp_ms <= 0 { return "date inconnue".to_owned(); }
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
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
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
        assert_eq!(parse_run_timestamp_ms(&json!("1970-01-01T00:00:00.000Z")), Some(0));
        assert_eq!(parse_run_timestamp_ms(&json!("1970-01-01T00:00:01.005Z")), Some(1_005));
        assert_eq!(parse_run_timestamp_ms(&json!("2024-02-29T12:34:56.789Z")), Some(1_709_210_096_789));
        assert_eq!(parse_run_timestamp_ms(&json!("invalid")), None);
    }
}

fn copy_motion_asset(source: &std::path::Path, project_id: &str, kind: &str) -> Result<crate::motion::MotionAssetRef, String> {
    let allowed = match kind {
        "image" => ["png", "jpg", "jpeg", "webp"].as_slice(),
        "video" => ["mp4", "mov", "webm"].as_slice(),
        _ => ["mp3", "wav", "m4a", "flac"].as_slice(),
    };
    let extension = source.extension().and_then(|value| value.to_str()).unwrap_or_default().to_lowercase();
    if !allowed.contains(&extension.as_str()) { return Err(format!("Extension .{extension} non prise en charge comme média Motion {kind}.")); }
    let source = source.canonicalize().map_err(|error| format!("Impossible de résoudre le média Motion source : {error}"))?;
    let metadata = std::fs::metadata(&source).map_err(|error| format!("Impossible de lire les métadonnées du média : {error}"))?;
    if !metadata.is_file() { return Err("Le média Motion sélectionné n’est pas un fichier.".to_owned()); }
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or_else(|| "LOCALAPPDATA est absent.".to_owned())?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
    let target_dir = desktop_root.join("motion-media").join(&project_hash[..16]);
    std::fs::create_dir_all(&target_dir).map_err(|error| format!("Impossible de préparer les médias Motion Desktop : {error}"))?;
    let original_name = source.file_name().and_then(|value| value.to_str()).unwrap_or("media");
    let safe_name: String = original_name.chars().map(|character| if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') { character } else { '_' }).collect();
    let temporary = target_dir.join(format!(".import-{}.part", uuid::Uuid::new_v4().simple()));
    let copy_result = (|| -> Result<String, String> {
        let mut input = std::fs::File::open(&source).map_err(|error| format!("Impossible d’ouvrir le média : {error}"))?;
        let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary)
            .map_err(|error| format!("Impossible de créer la copie Desktop : {error}"))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            let read = input.read(&mut buffer).map_err(|error| format!("Erreur de lecture du média source : {error}"))?;
            if read == 0 { break; }
            output.write_all(&buffer[..read]).map_err(|error| format!("Erreur d’écriture du média Desktop : {error}"))?;
            hasher.update(&buffer[..read]);
        }
        output.sync_all().map_err(|error| format!("Impossible de finaliser la copie du média : {error}"))?;
        Ok(format!("{:x}", hasher.finalize()))
    })();
    let digest = match copy_result {
        Ok(digest) => digest,
        Err(error) => { let _ = std::fs::remove_file(&temporary); return Err(error); }
    };
    let file_name = format!("{}-{}", &digest[..16], safe_name);
    let target = target_dir.join(&file_name);
    if target.exists() {
        let current = std::fs::read(&target).map_err(|error| format!("Impossible de vérifier la copie existante : {error}"))?;
        if format!("{:x}", Sha256::digest(&current)) != digest { let _ = std::fs::remove_file(&temporary); return Err("Collision d’empreinte dans les médias Motion Desktop; la copie existante a été conservée.".to_owned()); }
        std::fs::remove_file(&temporary).map_err(|error| format!("Impossible de nettoyer la copie temporaire identique : {error}"))?;
    } else {
        std::fs::rename(&temporary, &target).map_err(|error| { let _ = std::fs::remove_file(&temporary); format!("Impossible de finaliser la copie du média Motion : {error}") })?;
    }
    let relative = target.strip_prefix(&desktop_root).map_err(|_| "La copie Motion sort du dossier de données Desktop.".to_owned())?;
    Ok(crate::motion::MotionAssetRef {
        storage_ref: relative.to_string_lossy().replace('\\', "/"), name: original_name.to_owned(), sha256: digest, size_bytes: metadata.len(),
    })
}

fn paint_motion_preview(ui: &mut egui::Ui, sequence: &crate::motion::MotionSequence, draft: &crate::motion::MotionSceneDraft, progress: f32) {
    let width = ui.available_width().min(650.0).max(300.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, width * 0.56), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let background = parse_hex_color(&draft.background_color).unwrap_or(egui::Color32::from_rgb(8, 10, 18));
    if draft.background_mode == "transparent" || draft.transparent {
        let tile = 16.0;
        for row in 0..((rect.height() / tile).ceil() as usize) {
            for column in 0..((rect.width() / tile).ceil() as usize) {
                let color = if (row + column) % 2 == 0 { egui::Color32::from_gray(54) } else { egui::Color32::from_gray(34) };
                painter.rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(column as f32 * tile, row as f32 * tile), egui::vec2(tile, tile)), 0.0, color);
            }
        }
    } else {
        painter.rect_filled(rect, 8.0, background);
        let glow_a = parse_hex_color(&draft.accent_color).unwrap_or(egui::Color32::LIGHT_BLUE).gamma_multiply(0.16);
        let glow_b = parse_hex_color(&draft.secondary_color).unwrap_or(egui::Color32::LIGHT_GREEN).gamma_multiply(0.12);
        painter.circle_filled(rect.min + egui::vec2(rect.width() * 0.25, rect.height() * 0.72), rect.width() * 0.22, glow_a);
        painter.circle_filled(rect.min + egui::vec2(rect.width() * 0.78, rect.height() * 0.28), rect.width() * 0.26, glow_b);
    }
    let accent = parse_hex_color(&draft.accent_color).unwrap_or(egui::Color32::from_rgb(255, 56, 92));
    let secondary = parse_hex_color(&draft.secondary_color).unwrap_or(egui::Color32::LIGHT_BLUE);
    let eased = match draft.animation_mode.as_str() { "snappy" => (progress * 1.7).min(1.0), "spring" => (progress * 1.2).min(1.0), _ => progress };
    let alpha = (0.35 + progress * 1.2).min(1.0);
    let headline = draft.values.get("headline").map(String::as_str).filter(|value| !value.is_empty()).unwrap_or(&sequence.title);
    let default_eyebrow = sequence.family.to_uppercase();
    let eyebrow = draft.values.get("eyebrow").map(String::as_str).filter(|value| !value.is_empty()).unwrap_or(&default_eyebrow);
    let support = draft.values.get("support").map(String::as_str).filter(|value| !value.is_empty()).unwrap_or(&sequence.description);
    let center = rect.center() + egui::vec2(0.0, (1.0 - eased) * 10.0);
    painter.text(center - egui::vec2(0.0, rect.height() * 0.18), egui::Align2::CENTER_CENTER, eyebrow, egui::FontId::proportional(rect.height() * 0.055), accent.gamma_multiply(alpha));
    painter.text(center, egui::Align2::CENTER_CENTER, headline.chars().take(36).collect::<String>(), egui::FontId::new(rect.height() * (0.145 + (draft.style_variant as f32 - 1.0) * 0.005), egui::FontFamily::Proportional), egui::Color32::WHITE.gamma_multiply(alpha));
    painter.text(center + egui::vec2(0.0, rect.height() * 0.15), egui::Align2::CENTER_CENTER, support.chars().take(68).collect::<String>(), egui::FontId::proportional(rect.height() * 0.05), egui::Color32::from_rgb(182, 187, 201).gamma_multiply(alpha));
    let radius = rect.height() * 0.28;
    let steps = 48;
    let points = (0..=(steps as f32 * progress.clamp(0.0, 1.0)) as usize).map(|index| {
        let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * index as f32 / steps as f32;
        rect.center() + egui::vec2(angle.cos() * radius, angle.sin() * radius)
    }).collect::<Vec<_>>();
    if points.len() > 1 { painter.add(egui::epaint::PathShape::line(points, egui::Stroke::new(2.5, secondary))); }
    painter.text(rect.right_bottom() - egui::vec2(10.0, 8.0), egui::Align2::RIGHT_BOTTOM, format!("{} · style {}/6", sequence.key, draft.style_variant), egui::FontId::proportional(11.0), egui::Color32::GRAY);
}

impl Drop for TrackContentApp {
    fn drop(&mut self) {
        self.artifact_audio_player.close();
        if let Some(path) = self.artifact_audio_preview_wav_path.take() { let _ = std::fs::remove_file(path); }
    }
}

impl eframe::App for TrackContentApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        self.poll_script_bridge();
        self.poll_comparison_probe();
        self.tick_motion_preview(ctx);
        if self.stickman_player.external_video_path.is_some() && self.stickman_player.playing {
            self.poll_stickman_player(ctx);
            ctx.request_repaint_after(Duration::from_millis(25));
        }
        if self.selected_tool_id == "compilation" { self.poll_compilation_job(); }
        let script_active = self.script_run.as_ref().and_then(|run| run.get("status")).and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"));
        if self.worker_active || script_active || self.comparison_probe_running.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(200)); }
        self.sidebar(ctx);
        egui::CentralPanel::default().show(ctx, |ui| match self.screen {
            Screen::Home => { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.home_screen(ui)); }
            Screen::Projects => { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.projects_screen(ui)); }
            Screen::Production => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.production_screen(ui));
            }
            Screen::History => self.history_screen(ui),
            Screen::Module => { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.module_screen(ui)); }
            Screen::Reference => { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.reference_screen(ui)); }
            Screen::Import => { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.import_screen(ui)); }
        });
        let audio_workspace_open = self.screen == Screen::Module
            && self.selected_tool_id == "audio"
            && self.module_action_id == "audacity.run-files"
            && self.script_run.as_ref().is_some_and(|run| {
                run.get("scriptId").and_then(Value::as_str) == Some("audacity.run-files")
            });
        if self.screen != Screen::History && !audio_workspace_open && self.artifact_audio_preview_name.is_some() {
            self.close_artifact_audio_preview();
        }
    }
}
