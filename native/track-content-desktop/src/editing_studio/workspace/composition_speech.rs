//! Local speech analysis state for a selected composition video occurrence.
//!
//! The worker is bound to the source asset hash and the selected clip's
//! timeline/source bounds. Results are only applicable while that binding is
//! still current in the native composition.

use std::{
    collections::VecDeque,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::editing_studio::{
    CompositionAssetKind, CompositionEditorState, ReviewedSpeechInterval, SpeechTrackCategory,
    speech_classification_track_ids,
};

const MAX_RECEIPT_BYTES: usize = 1024 * 1024;
const MAX_ANALYSIS_REPORT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ANALYSIS_SEGMENTS: usize = 100_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompositionSpeechJobState {
    #[default]
    Idle,
    Running,
    VerifyingSource,
    Ready,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ClipBinding {
    start_us: i64,
    source_in_us: i64,
    duration_us: i64,
    asset_duration_us: i64,
    playback_rate: f64,
    fps_num: u32,
    fps_den: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct AnalysisBinding {
    operation_id: String,
    operation_directory: PathBuf,
    project_id: String,
    composition_id: String,
    clip_id: String,
    asset_id: String,
    source_path: String,
    source_sha256: String,
    sensitivity: String,
    keep_ambiguous: bool,
    merge_short_gaps: bool,
    clip: ClipBinding,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeechReviewSegment {
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
    pub reason: String,
    pub confidence: Option<f64>,
    pub category: Option<SpeechTrackCategory>,
}

#[derive(Clone, Debug)]
pub struct SpeechAnalysisReview {
    pub segments: Vec<SpeechReviewSegment>,
    pub warnings: Vec<String>,
    pub visual_status: String,
    pub engine: String,
    pub duration_seconds: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunnerReceipt {
    format: String,
    schema_version: u32,
    operation_id: String,
    report_path: PathBuf,
    report_sha256: String,
    source_sha256: String,
    duration_seconds: f64,
    segment_count: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisReport {
    format: String,
    schema_version: u32,
    operation_id: String,
    request: ReportRequest,
    analysis: ReportAnalysis,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportRequest {
    project_id: String,
    composition_id: String,
    clip_id: String,
    asset_id: String,
    source_sha256: String,
    clip: ClipBinding,
    source_range: ReportSourceRange,
    sensitivity: String,
    keep_ambiguous: bool,
    merge_short_gaps: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportSourceRange {
    start_us: i64,
    duration_us: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportAnalysis {
    source_hash: String,
    duration: f64,
    #[serde(default)]
    segments: Vec<ReportSegment>,
    #[serde(default)]
    warnings: Vec<String>,
    #[serde(default)]
    visual_human: VisualHumanReport,
    #[serde(default)]
    engine: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportSegment {
    start: f64,
    end: f64,
    #[serde(default)]
    text: String,
    #[serde(default)]
    reason: String,
    confidence: Option<f64>,
    #[serde(default)]
    visual_context: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VisualHumanReport {
    #[serde(default)]
    status: String,
}

enum WorkerMessage {
    Progress(String),
    Finished(Result<SpeechAnalysisReview, String>),
}

struct ReaderCompletion(Arc<AtomicBool>);

impl Drop for ReaderCompletion {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

pub struct CompositionSpeechState {
    pub sensitivity: String,
    pub keep_ambiguous: bool,
    pub merge_short_gaps: bool,
    state: CompositionSpeechJobState,
    binding: Option<AnalysisBinding>,
    child: Option<Child>,
    receiver: Option<Receiver<WorkerMessage>>,
    report_reader_done: Option<Arc<AtomicBool>>,
    verification_receiver: Option<Receiver<Result<(), String>>>,
    verification_cancel: Option<Arc<AtomicBool>>,
    pending_apply: Option<Vec<ReviewedSpeechInterval>>,
    apply_verified: bool,
    exit_success: Option<bool>,
    worker_disconnected: bool,
    pending_result: Option<Result<SpeechAnalysisReview, String>>,
    review: Option<SpeechAnalysisReview>,
    pub progress: String,
    pub error: Option<String>,
    pub recent_messages: VecDeque<String>,
}

impl Default for CompositionSpeechState {
    fn default() -> Self {
        Self {
            sensitivity: "normal".into(),
            keep_ambiguous: false,
            merge_short_gaps: true,
            state: CompositionSpeechJobState::Idle,
            binding: None,
            child: None,
            receiver: None,
            report_reader_done: None,
            verification_receiver: None,
            verification_cancel: None,
            pending_apply: None,
            apply_verified: false,
            exit_success: None,
            worker_disconnected: false,
            pending_result: None,
            review: None,
            progress: String::new(),
            error: None,
            recent_messages: VecDeque::new(),
        }
    }
}

impl CompositionSpeechState {
    pub fn state(&self) -> CompositionSpeechJobState {
        self.state
    }

    pub fn is_running(&self) -> bool {
        matches!(
            self.state,
            CompositionSpeechJobState::Running | CompositionSpeechJobState::VerifyingSource
        )
    }

    pub fn review(&self) -> Option<&SpeechAnalysisReview> {
        self.review.as_ref()
    }

    pub fn binding_clip_id(&self) -> Option<&str> {
        self.binding
            .as_ref()
            .map(|binding| binding.clip_id.as_str())
    }

    pub fn result_is_current(&self, editor: &CompositionEditorState, project_id: &str) -> bool {
        let Some(binding) = self.binding.as_ref() else {
            return false;
        };
        if editor.selected_clip_id.as_deref() != Some(binding.clip_id.as_str())
            || self.sensitivity != binding.sensitivity
            || self.keep_ambiguous != binding.keep_ambiguous
            || self.merge_short_gaps != binding.merge_short_gaps
        {
            return false;
        }
        self.source_is_current(editor, project_id)
    }

    /// The result can still be navigated when selection or sensitivity changes,
    /// but never when its source occurrence has moved, changed, or disappeared.
    pub fn source_is_current(&self, editor: &CompositionEditorState, project_id: &str) -> bool {
        let Some(binding) = self.binding.as_ref() else {
            return false;
        };
        let Some(composition) = editor.active.as_ref() else {
            return false;
        };
        if project_id != binding.project_id
            || composition.project_id != binding.project_id
            || composition.composition_id != binding.composition_id
        {
            return false;
        }
        let Some(clip) = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == binding.clip_id)
        else {
            return false;
        };
        let Some(asset) = composition.asset(&binding.asset_id) else {
            return false;
        };
        clip.asset_id == binding.asset_id
            && asset.kind == CompositionAssetKind::Video
            && asset.path == binding.source_path
            && asset.sha256.eq_ignore_ascii_case(&binding.source_sha256)
            && clip.start_us == binding.clip.start_us
            && clip.source_in_us == binding.clip.source_in_us
            && clip.duration_us == binding.clip.duration_us
            && asset.duration_us == binding.clip.asset_duration_us
            && composition.fps_num == binding.clip.fps_num
            && composition.fps_den == binding.clip.fps_den
            && composition.video_playback_rate(&binding.clip_id).to_bits()
                == binding.clip.playback_rate.to_bits()
    }

    pub fn start_analysis(
        &mut self,
        editor: &CompositionEditorState,
        project_id: &str,
        sensitivity: &str,
        keep_ambiguous: bool,
        merge_short_gaps: bool,
    ) -> Result<(), String> {
        if editor.read_only() {
            return Err("Le montage est en lecture seule pendant cette opération.".into());
        }
        if editor.media_import_pending() {
            return Err("Attends la fin de l’import ou de l’enregistrement en cours.".into());
        }
        if editor.loading || editor.saving || !editor.loaded_for(project_id) {
            return Err(
                "Le montage doit être chargé et disponible avant de lancer l’analyse.".into(),
            );
        }
        if !matches!(sensitivity, "prudent" | "normal" | "agressif") {
            return Err("Le niveau de détection choisi est invalide.".into());
        }
        let composition = editor
            .active
            .as_ref()
            .ok_or("Aucun montage actif ne peut être analysé.")?;
        if composition.project_id != project_id {
            return Err("Le montage actif appartient à un autre projet.".into());
        }
        let clip_id = editor
            .selected_clip_id
            .as_deref()
            .ok_or("Sélectionne d’abord une vidéo dans la timeline.")?;
        let clip = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .ok_or("L’élément sélectionné n’est pas une vidéo de la timeline.")?;
        let asset = composition
            .asset(&clip.asset_id)
            .ok_or("Le fichier source du clip sélectionné est introuvable dans le montage.")?;
        if asset.kind != CompositionAssetKind::Video {
            return Err("Seuls les clips vidéo peuvent être analysés.".into());
        }
        if clip.duration_us <= 0 || asset.duration_us <= 0 {
            return Err("La vidéo sélectionnée n’a pas de durée exploitable.".into());
        }
        if !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) || asset.sha256.len() != 64 {
            return Err("L’empreinte du média sélectionné est invalide.".into());
        }
        let clip_binding = ClipBinding {
            start_us: clip.start_us,
            source_in_us: clip.source_in_us,
            duration_us: clip.duration_us,
            asset_duration_us: asset.duration_us,
            playback_rate: composition.video_playback_rate(clip_id),
            fps_num: composition.fps_num,
            fps_den: composition.fps_den,
        };
        if !clip_binding.playback_rate.is_finite()
            || !(0.25..=4.0).contains(&clip_binding.playback_rate)
            || clip_binding.fps_num == 0
            || clip_binding.fps_den == 0
        {
            return Err("La cadence ou la vitesse du clip sélectionné est invalide.".into());
        }
        let desktop_data_dir = crate::desktop_data::root()?;
        fs::create_dir_all(&desktop_data_dir).map_err(|error| {
            format!("Impossible de préparer le dossier de données Desktop : {error}")
        })?;
        let desktop_data_dir = desktop_data_dir.canonicalize().map_err(|error| {
            format!("Impossible de résoudre le dossier de données Desktop : {error}")
        })?;
        let operation_id = format!("composition-speech-{}", uuid::Uuid::new_v4());
        let binding = AnalysisBinding {
            operation_id: operation_id.clone(),
            operation_directory: operation_directory(&desktop_data_dir, project_id, &operation_id),
            project_id: project_id.to_owned(),
            composition_id: composition.composition_id.clone(),
            clip_id: clip_id.to_owned(),
            asset_id: asset.asset_id.clone(),
            source_path: asset.path.clone(),
            source_sha256: asset.sha256.to_ascii_lowercase(),
            sensitivity: sensitivity.to_owned(),
            keep_ambiguous,
            merge_short_gaps,
            clip: clip_binding,
        };
        let operation_directory = binding.operation_directory.clone();
        let runner_source_path =
            crate::script_bridge::external_process_path(Path::new(&binding.source_path))
                .to_string_lossy()
                .into_owned();
        let request = serde_json::json!({
            "operationId": binding.operation_id,
            "projectId": binding.project_id,
            "compositionId": binding.composition_id,
            "clipId": binding.clip_id,
            "assetId": binding.asset_id,
            "sourcePath": runner_source_path,
            "sourceSha256": binding.source_sha256,
            "clip": binding.clip,
            "sensitivity": sensitivity,
            "keepAmbiguous": keep_ambiguous,
            "mergeShortGaps": merge_short_gaps,
        });
        let request_json = serde_json::to_string(&request)
            .map_err(|error| format!("Impossible de préparer la demande d’analyse : {error}"))?;
        if request_json.len() > 128 * 1024 {
            return Err(
                "Le chemin ou les identifiants du clip sélectionné sont trop longs.".into(),
            );
        }

        self.cancel_worker(false);
        self.state = CompositionSpeechJobState::Idle;
        self.binding = Some(binding);
        self.review = None;
        self.error = None;
        self.recent_messages.clear();
        self.progress = "Préparation du moteur local…".into();
        self.sensitivity = sensitivity.to_owned();
        self.keep_ambiguous = keep_ambiguous;
        self.merge_short_gaps = merge_short_gaps;

        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser le runtime Desktop : {error}"))?;
        let install_root = crate::script_bridge::distribution_root(&executable)?;
        let runner = install_root.join("tools/speech-composition-runner.mjs");
        if !runner.is_file() {
            return Err(format!(
                "Le moteur local de classement est absent : {}.",
                runner.display()
            ));
        }
        let node = crate::script_bridge::node_executable(&install_root, cfg!(debug_assertions))?;
        let mut command = Command::new(&node);
        crate::worker::hide_background_console(&mut command);
        command
            .current_dir(&install_root)
            .env("TRACK_CONTENT_DESKTOP_DATA_DIR", &desktop_data_dir)
            .arg(&runner)
            .arg("--request-json")
            .arg(request_json)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let path =
            crate::script_bridge::runtime_search_path(&install_root, std::env::var_os("PATH"))?;
        command.env("PATH", path);
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .spawn()
            .map_err(|error| format!("Impossible de démarrer l’analyse locale : {error}"))?;
        let Some(stdout) = child.stdout.take() else {
            terminate_process_tree(&mut child);
            schedule_operation_cleanup(operation_directory.clone(), None);
            return Err("La sortie de l’analyse locale n’a pas pu être capturée.".into());
        };
        let Some(stderr) = child.stderr.take() else {
            terminate_process_tree(&mut child);
            schedule_operation_cleanup(operation_directory.clone(), None);
            return Err("Le suivi de l’analyse locale n’a pas pu être activé.".into());
        };
        let (sender, receiver) = mpsc::channel();
        let Some(report_binding) = self.binding.clone() else {
            terminate_process_tree(&mut child);
            schedule_operation_cleanup(operation_directory.clone(), None);
            return Err("La cible de l’analyse locale n’a pas été mémorisée.".into());
        };
        let report_reader_done = Arc::new(AtomicBool::new(false));
        let report_reader_done_worker = Arc::clone(&report_reader_done);
        let report_desktop_dir = desktop_data_dir.clone();
        let report_sender = sender.clone();
        if let Err(error) = thread::Builder::new()
            .name("composition-speech-report".into())
            .spawn(move || {
                let _completion = ReaderCompletion(report_reader_done_worker);
                let result = read_and_validate_report(stdout, &report_desktop_dir, &report_binding);
                let _ = report_sender.send(WorkerMessage::Finished(result));
            })
        {
            terminate_process_tree(&mut child);
            schedule_operation_cleanup(operation_directory.clone(), None);
            return Err(format!("Impossible de lire le rapport d’analyse : {error}"));
        }
        let progress_sender = sender.clone();
        if let Err(error) = thread::Builder::new()
            .name("composition-speech-progress".into())
            .spawn(move || read_progress(stderr, progress_sender))
        {
            terminate_process_tree(&mut child);
            schedule_operation_cleanup(
                operation_directory.clone(),
                Some(Arc::clone(&report_reader_done)),
            );
            return Err(format!("Impossible de suivre l’analyse locale : {error}"));
        }

        self.child = Some(child);
        self.receiver = Some(receiver);
        self.report_reader_done = Some(report_reader_done);
        self.exit_success = None;
        self.worker_disconnected = false;
        self.pending_result = None;
        self.state = CompositionSpeechJobState::Running;
        Ok(())
    }

    pub fn set_category(&mut self, segment_index: usize, category: SpeechTrackCategory) {
        let Some(segment) = self
            .review
            .as_mut()
            .and_then(|review| review.segments.get_mut(segment_index))
        else {
            return;
        };
        segment.category = Some(category);
        // Applying waits for a source hash check. Keep the pending snapshot in
        // step with the visible review if the user changes a category while
        // that background verification is still running.
        if let Some(interval) = self
            .pending_apply
            .as_mut()
            .and_then(|intervals| intervals.get_mut(segment_index))
        {
            interval.category = Some(category);
        }
    }

    pub fn reviewed_intervals(&self) -> Option<Vec<ReviewedSpeechInterval>> {
        let review = self.review.as_ref()?;
        if review
            .segments
            .iter()
            .any(|segment| segment.category.is_none())
        {
            return None;
        }
        Some(
            review
                .segments
                .iter()
                .map(|segment| ReviewedSpeechInterval {
                    start_us: segment.start_us,
                    end_us: segment.end_us,
                    category: segment.category,
                })
                .collect(),
        )
    }

    pub fn request_apply(
        &mut self,
        editor: &CompositionEditorState,
        project_id: &str,
    ) -> Result<(), String> {
        if self.state != CompositionSpeechJobState::Ready {
            return Err("Termine d’abord l’analyse du clip sélectionné.".into());
        }
        if editor.read_only() || editor.media_import_pending() {
            return Err("Le montage n’est pas disponible pour appliquer le classement.".into());
        }
        if !self.result_is_current(editor, project_id) {
            return Err("La vidéo sélectionnée ou ses bornes ont changé. Relance l’analyse avant de créer les pistes.".into());
        }
        let existing_tracks = self.existing_classification_track_count(editor);
        if existing_tracks > 0 {
            return Err(if existing_tracks == 3 {
                "Les trois pistes de ce classement existent déjà.".into()
            } else {
                "Une partie des pistes existe déjà. Supprime les pistes restantes ou annule cette modification avant de recommencer.".into()
            });
        }
        let intervals = self
            .reviewed_intervals()
            .ok_or("Choisis une catégorie pour chaque passage avant de créer les pistes.")?;
        let binding = self
            .binding
            .as_ref()
            .ok_or("La cible de l’analyse n’est plus disponible.")?;
        let source_path = PathBuf::from(&binding.source_path);
        let source_sha256 = binding.source_sha256.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("composition-speech-source-check".into())
            .spawn(move || {
                let result = verify_source_hash(&source_path, &source_sha256, &worker_cancelled);
                let _ = sender.send(result);
            })
            .map_err(|error| {
                format!("Impossible de vérifier le fichier source avant l’application : {error}")
            })?;
        self.verification_receiver = Some(receiver);
        self.verification_cancel = Some(cancelled);
        self.pending_apply = Some(intervals);
        self.apply_verified = false;
        self.error = None;
        self.state = CompositionSpeechJobState::VerifyingSource;
        self.progress = "Vérification de l’empreinte du fichier source avant l’application…".into();
        Ok(())
    }

    fn take_verified_apply(
        &mut self,
        editor: &CompositionEditorState,
        project_id: &str,
    ) -> Option<(String, Vec<ReviewedSpeechInterval>)> {
        if !self.apply_verified {
            return None;
        }
        self.apply_verified = false;
        let binding = self.binding.as_ref()?;
        if editor.read_only()
            || editor.media_import_pending()
            || !self.result_is_current(editor, project_id)
        {
            self.pending_apply = None;
            self.error = Some(
                "Le montage ou le clip a changé pendant la vérification du fichier. Relance l’analyse avant de réessayer.".into(),
            );
            self.state = CompositionSpeechJobState::Ready;
            return None;
        }
        let clip_id = binding.clip_id.clone();
        let intervals = self.pending_apply.take()?;
        Some((clip_id, intervals))
    }

    fn finish_apply(&mut self, result: Result<(), String>) {
        match result {
            Ok(_) => {
                self.error = None;
                self.progress = "Les pistes ont été créées dans le montage natif.".into();
            }
            Err(error) => self.error = Some(error),
        }
        self.state = CompositionSpeechJobState::Ready;
    }

    pub fn timeline_position_for(
        &self,
        editor: &CompositionEditorState,
        project_id: &str,
        segment: &SpeechReviewSegment,
    ) -> Option<i64> {
        if !self.source_is_current(editor, project_id) {
            return None;
        }
        let binding = self.binding.as_ref()?;
        let source_offset_us = segment
            .start_us
            .saturating_add(segment.end_us.saturating_sub(segment.start_us) / 2)
            .saturating_sub(binding.clip.source_in_us)
            .max(0);
        let local_offset = (source_offset_us as f64 / binding.clip.playback_rate).round();
        if !local_offset.is_finite() || local_offset > i64::MAX as f64 {
            return None;
        }
        Some(
            binding
                .clip
                .start_us
                .saturating_add(local_offset as i64)
                .clamp(
                    binding.clip.start_us,
                    binding
                        .clip
                        .start_us
                        .saturating_add(binding.clip.duration_us),
                ),
        )
    }

    pub fn existing_classification_track_count(&self, editor: &CompositionEditorState) -> usize {
        let Some(binding) = self.binding.as_ref() else {
            return 0;
        };
        let Some(composition) = editor.active.as_ref() else {
            return 0;
        };
        let expected = speech_classification_track_ids(&binding.clip_id);
        composition
            .tracks
            .iter()
            .filter(|track| expected.iter().any(|id| id == &track.track_id))
            .count()
    }

    pub fn already_applied(&self, editor: &CompositionEditorState) -> bool {
        self.existing_classification_track_count(editor) == 3
    }

    pub fn poll_workers(&mut self, ctx: &egui::Context) {
        if self.state == CompositionSpeechJobState::VerifyingSource {
            let received = self.verification_receiver.as_ref().map(Receiver::try_recv);
            match received {
                Some(Ok(Ok(()))) => {
                    self.verification_receiver = None;
                    self.verification_cancel = None;
                    self.apply_verified = true;
                    self.progress = "Source vérifiée · création des pistes…".into();
                    ctx.request_repaint();
                }
                Some(Ok(Err(error))) => {
                    self.verification_receiver = None;
                    self.verification_cancel = None;
                    self.pending_apply = None;
                    self.state = CompositionSpeechJobState::Ready;
                    self.error = Some(error);
                    self.progress =
                        "Le fichier source a changé; aucune piste n’a été créée.".into();
                    ctx.request_repaint();
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.verification_receiver = None;
                    self.verification_cancel = None;
                    self.pending_apply = None;
                    self.state = CompositionSpeechJobState::Ready;
                    self.error =
                        Some("La vérification du fichier source s’est interrompue.".into());
                    ctx.request_repaint();
                }
                Some(Err(TryRecvError::Empty)) | None => {
                    ctx.request_repaint_after(Duration::from_millis(180));
                }
            }
            return;
        }
        if self.state != CompositionSpeechJobState::Running {
            return;
        }
        if let Some(receiver) = &self.receiver {
            loop {
                match receiver.try_recv() {
                    Ok(WorkerMessage::Progress(line)) => {
                        self.progress = line.clone();
                        if self.recent_messages.len() >= 8 {
                            self.recent_messages.pop_front();
                        }
                        self.recent_messages.push_back(line);
                    }
                    Ok(WorkerMessage::Finished(result)) => self.pending_result = Some(result),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.worker_disconnected = true;
                        break;
                    }
                }
            }
        }
        if self.exit_success.is_none() {
            let wait_result = self.child.as_mut().map(Child::try_wait);
            if let Some(wait_result) = wait_result {
                match wait_result {
                    Ok(Some(status)) => self.exit_success = Some(status.success()),
                    Ok(None) => {}
                    Err(error) => {
                        if let Some(child) = self.child.as_mut() {
                            terminate_process_tree(child);
                        }
                        self.finish_error(format!(
                            "Le processus d’analyse n’a pas pu être suivi : {error}"
                        ));
                        ctx.request_repaint();
                        return;
                    }
                }
            }
        }

        if let Some(exit_success) = self.exit_success {
            if !exit_success {
                let detail = self
                    .recent_messages
                    .iter()
                    .rev()
                    .find(|line| !line.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| "Le moteur local s’est arrêté sans rapport valide.".into());
                self.finish_error(detail);
                ctx.request_repaint();
                return;
            }
            if let Some(result) = self.pending_result.take() {
                match result {
                    Ok(review) => {
                        self.review = Some(review);
                        self.state = CompositionSpeechJobState::Ready;
                        self.progress =
                            "Analyse terminée · vérifie les catégories avant de créer les pistes."
                                .into();
                        self.child = None;
                        self.receiver = None;
                        self.report_reader_done = None;
                    }
                    Err(error) => self.finish_error(error),
                }
                ctx.request_repaint();
                return;
            }
            if self.worker_disconnected {
                self.finish_error(
                    "Le moteur local s’est terminé sans fournir de rapport d’analyse.".into(),
                );
                ctx.request_repaint();
                return;
            }
        }
        ctx.request_repaint_after(Duration::from_millis(180));
    }

    pub fn cancel(&mut self) {
        if self.state == CompositionSpeechJobState::VerifyingSource {
            self.cancel_verification();
            self.state = CompositionSpeechJobState::Ready;
            self.progress = "Vérification annulée; le résultat reste disponible.".into();
            return;
        }
        self.cancel_worker(true);
        self.progress = "Analyse annulée.".into();
    }

    pub fn reset(&mut self) {
        self.cancel_worker(false);
        self.state = CompositionSpeechJobState::Idle;
        self.binding = None;
        self.review = None;
        self.error = None;
        self.progress.clear();
        self.recent_messages.clear();
    }

    fn finish_error(&mut self, message: String) {
        if let Some(child) = self.child.as_mut() {
            terminate_process_tree(child);
        }
        self.child = None;
        self.schedule_current_operation_cleanup();
        self.receiver = None;
        self.pending_result = None;
        self.state = CompositionSpeechJobState::Idle;
        self.review = None;
        self.error = Some(message.clone());
        self.progress = "L’analyse n’a pas abouti.".into();
        if self.recent_messages.len() >= 8 {
            self.recent_messages.pop_front();
        }
        self.recent_messages.push_back(message);
    }

    fn cancel_worker(&mut self, record_cancelled: bool) {
        self.cancel_verification();
        if let Some(child) = self.child.as_mut() {
            terminate_process_tree(child);
        }
        self.child = None;
        self.schedule_current_operation_cleanup();
        self.receiver = None;
        self.exit_success = None;
        self.worker_disconnected = false;
        self.pending_result = None;
        self.apply_verified = false;
        if record_cancelled {
            self.state = CompositionSpeechJobState::Cancelled;
            self.review = None;
            self.binding = None;
            self.error = None;
        }
    }

    fn schedule_current_operation_cleanup(&mut self) {
        let operation_directory = self
            .binding
            .as_ref()
            .map(|binding| binding.operation_directory.clone());
        let reader_done = self.report_reader_done.take();
        if let Some(operation_directory) = operation_directory {
            schedule_operation_cleanup(operation_directory, reader_done);
        }
    }

    fn cancel_verification(&mut self) {
        if let Some(cancelled) = self.verification_cancel.take() {
            cancelled.store(true, Ordering::Release);
        }
        self.verification_receiver = None;
        self.pending_apply = None;
        self.apply_verified = false;
    }
}

impl Drop for CompositionSpeechState {
    fn drop(&mut self) {
        self.cancel_worker(false);
    }
}

impl super::Workspace {
    pub fn poll_composition_speech(&mut self, ctx: &egui::Context) {
        self.composition_speech.poll_workers(ctx);
        let Some((clip_id, intervals)) = self
            .composition_speech
            .take_verified_apply(&self.composition, &self.project_id)
        else {
            return;
        };
        let result = self
            .composition
            .apply_speech_classification(&clip_id, &intervals)
            .map(|_| ());
        self.composition_speech.finish_apply(result);
    }
}

fn verify_source_hash(
    path: &Path,
    expected_sha256: &str,
    cancelled: &AtomicBool,
) -> Result<(), String> {
    const MAX_SOURCE_BYTES: u64 = 20 * 1024 * 1024 * 1024;
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Le fichier source n’est plus accessible : {error}"))?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err("Le fichier source n’est plus un fichier local ordinaire.".into());
    }
    if metadata.len() == 0 || metadata.len() > MAX_SOURCE_BYTES {
        return Err("La taille du fichier source n’est plus dans la limite autorisée.".into());
    }
    let mut file = fs::File::open(path)
        .map_err(|error| format!("Impossible de rouvrir le fichier source : {error}"))?;
    let mut digest = Sha256::new();
    let mut buffer = [0_u8; 1024 * 1024];
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("Vérification annulée.".into());
        }
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de vérifier le fichier source : {error}"))?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    let metadata_after = fs::symlink_metadata(path).map_err(|error| {
        format!("Le fichier source a disparu pendant la vérification : {error}")
    })?;
    if !metadata_after.file_type().is_file()
        || metadata_after.file_type().is_symlink()
        || metadata_after.len() != metadata.len()
        || metadata_after.modified().ok() != metadata.modified().ok()
    {
        return Err(
            "Le fichier source a changé pendant la vérification; aucune piste n’a été créée."
                .into(),
        );
    }
    let actual = format!("{:x}", digest.finalize());
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err("Le fichier source a changé depuis son analyse; actualise le média et relance l’opération.".into());
    }
    Ok(())
}

fn read_and_validate_report(
    stdout: impl Read,
    desktop_data_dir: &Path,
    binding: &AnalysisBinding,
) -> Result<SpeechAnalysisReview, String> {
    let mut stdout_bytes = Vec::new();
    stdout
        .take((MAX_RECEIPT_BYTES + 1) as u64)
        .read_to_end(&mut stdout_bytes)
        .map_err(|error| format!("La réponse du moteur local est illisible : {error}"))?;
    if stdout_bytes.is_empty() || stdout_bytes.len() > MAX_RECEIPT_BYTES {
        return Err("Le moteur local n’a pas fourni de reçu d’analyse valide.".into());
    }
    let receipt: RunnerReceipt = serde_json::from_slice(&stdout_bytes)
        .map_err(|error| format!("Le reçu du moteur local est invalide : {error}"))?;
    if receipt.format != "track-content-composition-speech-output-v1"
        || receipt.schema_version != 1
        || receipt.operation_id != binding.operation_id
        || !receipt
            .source_sha256
            .eq_ignore_ascii_case(&binding.source_sha256)
        || !receipt.duration_seconds.is_finite()
        || receipt.segment_count > MAX_ANALYSIS_SEGMENTS
        || receipt.report_sha256.len() != 64
        || !receipt
            .report_sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Le reçu ne correspond pas à l’analyse du clip sélectionné.".into());
    }

    let artifact_root = desktop_data_dir
        .join("artifacts")
        .join("composition-speech")
        .canonicalize()
        .map_err(|error| format!("Le dossier du rapport local est introuvable : {error}"))?;
    let expected_operation_directory = binding
        .operation_directory
        .canonicalize()
        .map_err(|error| format!("Le dossier de cette analyse locale est introuvable : {error}"))?;
    let report_path = receipt.report_path;
    let original_metadata = fs::symlink_metadata(&report_path)
        .map_err(|error| format!("Le rapport local n’est plus accessible : {error}"))?;
    if !original_metadata.file_type().is_file()
        || original_metadata.file_type().is_symlink()
        || original_metadata.len() > MAX_ANALYSIS_REPORT_BYTES
    {
        return Err(
            "Le rapport local n’est pas un fichier ordinaire ou dépasse la limite autorisée."
                .into(),
        );
    }
    let canonical_report = report_path
        .canonicalize()
        .map_err(|error| format!("Le chemin du rapport local est invalide : {error}"))?;
    if !expected_operation_directory.starts_with(&artifact_root)
        || canonical_report.parent() != Some(expected_operation_directory.as_path())
        || !canonical_report.starts_with(&artifact_root)
        || canonical_report
            .file_name()
            .is_none_or(|name| name != "analysis.json")
        || canonical_report
            .parent()
            .and_then(Path::file_name)
            .is_none_or(|name| name != receipt.operation_id.as_str())
    {
        return Err("Le rapport renvoyé se trouve hors du dossier temporaire d’analyse.".into());
    }
    let _cleanup = ReportCleanupGuard {
        report: canonical_report.clone(),
        artifact_root: artifact_root.clone(),
        operation_id: receipt.operation_id.clone(),
    };
    let bytes = fs::read(&canonical_report)
        .map_err(|error| format!("Impossible de lire le rapport d’analyse : {error}"))?;
    if bytes.len() as u64 > MAX_ANALYSIS_REPORT_BYTES {
        return Err("Le rapport d’analyse dépasse la taille maximale autorisée.".into());
    }
    let actual_report_hash = format!("{:x}", Sha256::digest(&bytes));
    if !actual_report_hash.eq_ignore_ascii_case(&receipt.report_sha256) {
        return Err("L’empreinte du rapport d’analyse ne correspond pas au reçu.".into());
    }
    let report: AnalysisReport = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Le rapport d’analyse est invalide : {error}"))?;
    let expected_source_duration_us =
        (binding.clip.duration_us as f64 * binding.clip.playback_rate).round() as i64;
    let analyzed_source_duration_us = report.request.source_range.duration_us;
    if report.format != "track-content-composition-speech-analysis-v1"
        || report.schema_version != 1
        || report.operation_id != receipt.operation_id
        || report.request.project_id != binding.project_id
        || report.request.composition_id != binding.composition_id
        || report.request.clip_id != binding.clip_id
        || report.request.asset_id != binding.asset_id
        || !report
            .request
            .source_sha256
            .eq_ignore_ascii_case(&binding.source_sha256)
        || report.request.clip != binding.clip
        || report.request.source_range.start_us != binding.clip.source_in_us
        || analyzed_source_duration_us <= 0
        || analyzed_source_duration_us > expected_source_duration_us
        || expected_source_duration_us.saturating_sub(analyzed_source_duration_us) > 50_000
        || report.request.sensitivity != binding.sensitivity
        || report.request.keep_ambiguous != binding.keep_ambiguous
        || report.request.merge_short_gaps != binding.merge_short_gaps
        || !report
            .analysis
            .source_hash
            .eq_ignore_ascii_case(&binding.source_sha256)
        || !report.analysis.duration.is_finite()
        || report.analysis.duration <= 0.0
        || report.analysis.segments.len() > MAX_ANALYSIS_SEGMENTS
        || report.analysis.segments.len() != receipt.segment_count
        || (report.analysis.duration - receipt.duration_seconds).abs() > 0.001
    {
        return Err(
            "Le rapport d’analyse ne correspond plus au clip, au projet ou au média sélectionné."
                .into(),
        );
    }
    let source_end_us = binding
        .clip
        .source_in_us
        .saturating_add(expected_source_duration_us.max(0));
    let mut segments = Vec::new();
    for segment in report.analysis.segments {
        if !segment.start.is_finite() || !segment.end.is_finite() || segment.end <= segment.start {
            return Err(
                "Le moteur a retourné un segment de parole avec des bornes invalides.".into(),
            );
        }
        let start_us = seconds_to_microseconds(segment.start)?.max(binding.clip.source_in_us);
        let end_us = seconds_to_microseconds(segment.end)?.min(source_end_us);
        if end_us <= start_us {
            continue;
        }
        let category = match segment.visual_context.as_str() {
            "human-visible" => Some(SpeechTrackCategory::SpeechHumanVisible),
            "non-human-visible" => Some(SpeechTrackCategory::SpeechNoHumanDetected),
            _ => None,
        };
        segments.push(SpeechReviewSegment {
            start_us,
            end_us,
            text: segment.text.chars().take(500).collect(),
            reason: segment.reason.chars().take(300).collect(),
            confidence: segment.confidence.filter(|value| value.is_finite()),
            category,
        });
    }
    segments.sort_by_key(|segment| (segment.start_us, segment.end_us));
    let review = SpeechAnalysisReview {
        segments,
        warnings: report
            .analysis
            .warnings
            .into_iter()
            .take(30)
            .map(|warning| warning.chars().take(500).collect())
            .collect(),
        visual_status: report.analysis.visual_human.status,
        engine: report.analysis.engine.chars().take(300).collect(),
        duration_seconds: report.request.source_range.duration_us as f64 / 1_000_000.0,
    };
    Ok(review)
}

fn seconds_to_microseconds(seconds: f64) -> Result<i64, String> {
    let microseconds = seconds * 1_000_000.0;
    if !microseconds.is_finite() || microseconds < 0.0 || microseconds > i64::MAX as f64 {
        return Err("Une borne du rapport dépasse la durée temporelle gérable.".into());
    }
    Ok(microseconds.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::CompositionEditorState;
    use crate::editing_studio::{Composition, CompositionAsset, CompositionAssetKind, VideoClip};

    #[test]
    fn defaults_match_the_former_speech_review_workflow() {
        let state = CompositionSpeechState::default();
        assert_eq!(state.sensitivity, "normal");
        assert!(!state.keep_ambiguous);
        assert!(state.merge_short_gaps);
    }

    #[test]
    fn category_changed_during_source_verification_updates_pending_apply() {
        let mut state = CompositionSpeechState::default();
        state.state = CompositionSpeechJobState::VerifyingSource;
        state.review = Some(SpeechAnalysisReview {
            segments: vec![SpeechReviewSegment {
                start_us: 1_000_000,
                end_us: 2_000_000,
                text: "bonjour".into(),
                reason: "parole confirmée".into(),
                confidence: Some(0.9),
                category: Some(SpeechTrackCategory::SpeechNoHumanDetected),
            }],
            warnings: Vec::new(),
            visual_status: "used".into(),
            engine: "test".into(),
            duration_seconds: 3.0,
        });
        state.pending_apply = Some(vec![ReviewedSpeechInterval {
            start_us: 1_000_000,
            end_us: 2_000_000,
            category: Some(SpeechTrackCategory::SpeechNoHumanDetected),
        }]);

        state.set_category(0, SpeechTrackCategory::SpeechHumanVisible);

        assert_eq!(
            state.reviewed_intervals().unwrap()[0].category,
            Some(SpeechTrackCategory::SpeechHumanVisible)
        );
        assert_eq!(
            state.pending_apply.as_ref().unwrap()[0].category,
            Some(SpeechTrackCategory::SpeechHumanVisible)
        );
    }

    #[test]
    fn navigation_requires_the_bound_source_occurrence_to_remain_current() {
        let mut composition = Composition::blank("project", "speech navigation");
        composition.assets.push(CompositionAsset {
            asset_id: "asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "C:/media/source.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 10_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "source-clip".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            source_in_us: 1_000_000,
            duration_us: 4_000_000,
        });
        composition
            .video_playback_rates
            .insert("source-clip".into(), 1.5);

        let binding = AnalysisBinding {
            operation_id: "operation".into(),
            operation_directory: PathBuf::new(),
            project_id: "project".into(),
            composition_id: composition.composition_id.clone(),
            clip_id: "source-clip".into(),
            asset_id: "asset".into(),
            source_path: "C:/media/source.mp4".into(),
            source_sha256: "a".repeat(64),
            sensitivity: "normal".into(),
            keep_ambiguous: false,
            merge_short_gaps: true,
            clip: ClipBinding {
                start_us: 3_000_000,
                source_in_us: 1_000_000,
                duration_us: 4_000_000,
                asset_duration_us: 10_000_000,
                playback_rate: 1.5,
                fps_num: 30,
                fps_den: 1,
            },
        };
        let mut state = CompositionSpeechState::default();
        state.binding = Some(binding);
        state.sensitivity = "normal".into();
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project".into();
        editor.active = Some(composition);
        editor.selected_clip_id = Some("source-clip".into());

        let segment = SpeechReviewSegment {
            start_us: 1_500_000,
            end_us: 2_000_000,
            text: "bonjour".into(),
            reason: "parole confirmée".into(),
            confidence: Some(0.9),
            category: Some(SpeechTrackCategory::SpeechNoHumanDetected),
        };

        assert!(state.source_is_current(&editor, "project"));
        assert!(state.result_is_current(&editor, "project"));
        state.sensitivity = "agressif".into();
        assert!(!state.result_is_current(&editor, "project"));
        state.sensitivity = "normal".into();
        state.keep_ambiguous = true;
        assert!(!state.result_is_current(&editor, "project"));
        state.keep_ambiguous = false;
        state.merge_short_gaps = false;
        assert!(!state.result_is_current(&editor, "project"));
        assert_eq!(
            state.timeline_position_for(&editor, "project", &segment),
            Some(3_500_000)
        );

        editor.active.as_mut().unwrap().video_clips[0].start_us += 1;
        assert!(!state.source_is_current(&editor, "project"));
        assert_eq!(
            state.timeline_position_for(&editor, "project", &segment),
            None
        );
    }
}

struct ReportCleanupGuard {
    report: PathBuf,
    artifact_root: PathBuf,
    operation_id: String,
}

impl Drop for ReportCleanupGuard {
    fn drop(&mut self) {
        let Some(parent) = self.report.parent() else {
            return;
        };
        if !parent.starts_with(&self.artifact_root)
            || parent
                .file_name()
                .is_none_or(|name| name != self.operation_id.as_str())
        {
            return;
        }
        let _ = fs::remove_file(&self.report);
        let _ = fs::remove_dir(parent);
    }
}

fn read_progress(mut stream: impl Read, sender: mpsc::Sender<WorkerMessage>) {
    let mut chunk = [0_u8; 4096];
    let mut pending = Vec::new();
    let mut tail = VecDeque::new();
    loop {
        let count = match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(count) => count,
        };
        for byte in &chunk[..count] {
            if *byte == b'\n' {
                send_progress_line(&sender, &mut tail, &pending);
                pending.clear();
            } else if pending.len() < 4096 {
                pending.push(*byte);
            }
        }
    }
    if !pending.is_empty() {
        send_progress_line(&sender, &mut tail, &pending);
    }
}

fn send_progress_line(
    sender: &mpsc::Sender<WorkerMessage>,
    tail: &mut VecDeque<String>,
    bytes: &[u8],
) {
    let line = String::from_utf8_lossy(bytes)
        .trim()
        .chars()
        .take(500)
        .collect::<String>();
    if line.is_empty() {
        return;
    }
    if tail.len() >= 16 {
        tail.pop_front();
    }
    tail.push_back(line.clone());
    let _ = sender.send(WorkerMessage::Progress(line));
}

fn operation_directory(data_dir: &Path, project_id: &str, operation_id: &str) -> PathBuf {
    let digest = Sha256::digest(project_id.as_bytes());
    let project_key = digest[..12]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    data_dir
        .join("artifacts")
        .join("composition-speech")
        .join(project_key)
        .join(operation_id)
}

fn schedule_operation_cleanup(directory: PathBuf, reader_done: Option<Arc<AtomicBool>>) {
    let fallback_directory = directory.clone();
    let fallback_reader_done = reader_done.clone();
    if thread::Builder::new()
        .name("composition-speech-cleanup".into())
        .spawn(move || remove_operation_directory_after_reader(directory, reader_done))
        .is_err()
    {
        remove_operation_directory_after_reader(fallback_directory, fallback_reader_done);
    }
}

fn remove_operation_directory_after_reader(
    directory: PathBuf,
    reader_done: Option<Arc<AtomicBool>>,
) {
    while reader_done
        .as_ref()
        .is_some_and(|done| !done.load(Ordering::Acquire))
    {
        thread::sleep(Duration::from_millis(25));
    }

    for attempt in 0..4 {
        match fs::symlink_metadata(&directory) {
            Ok(metadata) if metadata.file_type().is_dir() && !metadata.file_type().is_symlink() => {
                match fs::remove_dir_all(&directory) {
                    Ok(()) => break,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                    Err(_) if attempt < 3 => thread::sleep(Duration::from_millis(100)),
                    Err(_) => return,
                }
            }
            Ok(_) => return,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) if attempt < 3 => thread::sleep(Duration::from_millis(100)),
            Err(_) => return,
        }
    }
    if let Some(project_directory) = directory.parent() {
        let _ = fs::remove_dir(project_directory);
    }
}

fn terminate_process_tree(child: &mut Child) {
    if child.try_wait().ok().flatten().is_some() {
        return;
    }
    #[cfg(windows)]
    {
        let mut command = Command::new("taskkill.exe");
        crate::worker::hide_background_console(&mut command);
        let process_id = child.id().to_string();
        let tree_killed = command
            .args(["/PID"])
            .arg(process_id)
            .args(["/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !tree_killed {
            let _ = child.kill();
        }
    }
    #[cfg(not(windows))]
    {
        #[cfg(unix)]
        {
            let process_group = format!("-{}", child.id());
            let tree_killed = Command::new("kill")
                .args(["-TERM", "--", process_group.as_str()])
                .status()
                .is_ok_and(|status| status.success());
            if !tree_killed {
                let _ = child.kill();
            }
        }
        #[cfg(not(unix))]
        {
            let _ = child.kill();
        }
    }
    let _ = child.wait();
}
