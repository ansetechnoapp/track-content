//! Visual variation request, result, and review UI.

use super::{
    ArtifactRecord, BTreeSet, Command, Database, Digest, OperationRecord, PathBuf, Screen, Sha256,
    TrackContentApp, Value, egui, json, local_desktop_artifact_path, local_voice_request_metadata,
    local_voice_sync_request, parse_run_timestamp_ms, saved_voice_auditions, script_stdout_json,
    visual_watcher_heartbeat_is_stale, visual_watcher_heartbeat_label, visual_watcher_status_label,
    voice_tts_batch_result_artifacts, voice_tts_preflight_matches, voice_tts_preflight_request_id,
    voice_tts_result_artifacts,
};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

const VISUAL_REPORT_MAX_BYTES: u64 = 32 * 1024 * 1024;
const VISUAL_VIDEO_MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const VISUAL_MAX_ARTIFACTS_PER_RUN: usize = 100;
const VOICE_SYNC_REPORT_MAX_BYTES: u64 = 8 * 1024 * 1024;
const VOICE_TTS_AUDIO_MAX_BYTES: u64 = 256 * 1024 * 1024;
const VOICE_TTS_SUBTITLE_MAX_BYTES: u64 = 8 * 1024 * 1024;
const VOICE_TTS_REPORT_MAX_BYTES: u64 = 8 * 1024 * 1024;

fn read_local_file_limited(
    path: &std::path::Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Métadonnées de {label} indisponibles : {error}"))?;
    if metadata.len() > max_bytes {
        return Err(format!("{label} dépasse la limite de {max_bytes} octets."));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Ouverture de {label} impossible : {error}"))?;
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len().min(max_bytes) as usize);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Lecture de {label} impossible : {error}"))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!("{label} dépasse la limite de {max_bytes} octets."));
    }
    Ok(bytes)
}

fn hash_local_file_limited(
    path: &std::path::Path,
    max_bytes: u64,
    label: &str,
) -> Result<(String, u64), String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Métadonnées de {label} indisponibles : {error}"))?;
    if metadata.len() > max_bytes {
        return Err(format!("{label} dépasse la limite de {max_bytes} octets."));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Ouverture de {label} impossible : {error}"))?;
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut total_bytes = 0_u64;
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| format!("Lecture de {label} impossible : {error}"))?;
        if count == 0 {
            break;
        }
        total_bytes += count as u64;
        if total_bytes > max_bytes {
            return Err(format!("{label} dépasse la limite de {max_bytes} octets."));
        }
        hasher.update(&buffer[..count]);
    }
    Ok((format!("{:x}", hasher.finalize()), total_bytes))
}

#[derive(Clone)]
struct VisualVariationIoContext {
    id: u64,
    project_id: String,
    project_generation: u64,
    input_generation: u64,
    input_fingerprint: String,
    run_id: String,
    artifact_id: String,
}

#[derive(Clone)]
struct VisualVariationProjectBinding {
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
}

#[derive(Clone)]
enum VisualVariationIoJob {
    ProcessRun {
        run: Value,
        binding: Option<VisualVariationProjectBinding>,
    },
    OpenArtifact {
        storage_ref: String,
    },
}

enum VisualVariationIoOutput {
    RunStored(OperationRecord),
    ArtifactOpened,
}

struct VisualVariationIoRequest {
    context: VisualVariationIoContext,
    job: VisualVariationIoJob,
}

struct VisualVariationIoReply {
    context: VisualVariationIoContext,
    result: Result<VisualVariationIoOutput, String>,
}

#[derive(Clone)]
struct VisualVariationIoPending {
    context: VisualVariationIoContext,
    job: VisualVariationIoJob,
}

struct VisualVariationIoCompletion {
    context: VisualVariationIoContext,
    job: VisualVariationIoJob,
    result: Result<VisualVariationIoOutput, String>,
}

pub(super) struct VisualVariationIoState {
    worker_tx: Option<Sender<VisualVariationIoRequest>>,
    worker_rx: Option<Receiver<VisualVariationIoReply>>,
    pending: HashMap<u64, VisualVariationIoPending>,
    completed: Vec<VisualVariationIoCompletion>,
    retries: HashMap<String, Vec<VisualVariationIoPending>>,
    failures: HashMap<u64, String>,
    seen_runs: HashSet<(String, String)>,
    active_project_id: String,
    project_generation: u64,
    input_generation: u64,
    input_fingerprint: String,
    next_id: u64,
    status: HashMap<String, String>,
    ui_context: Option<egui::Context>,
}

impl Default for VisualVariationIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            pending: HashMap::new(),
            completed: Vec::new(),
            retries: HashMap::new(),
            failures: HashMap::new(),
            seen_runs: HashSet::new(),
            active_project_id: String::new(),
            project_generation: 0,
            input_generation: 0,
            input_fingerprint: String::new(),
            next_id: 0,
            status: HashMap::new(),
            ui_context: None,
        }
    }
}

#[derive(Clone)]
struct VoiceResultIoContext {
    id: u64,
    project_id: String,
    project_generation: u64,
    run_id: String,
    script_id: String,
    request_path: String,
    request_sha256: String,
}

#[derive(Clone)]
struct VoiceResultIoPending {
    context: VoiceResultIoContext,
    run: Value,
    draft_id: Option<String>,
    project: Option<VoiceResultProjectBinding>,
    kind: VoiceResultIoKind,
}

#[derive(Clone)]
struct VoiceResultProjectBinding {
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
    current_revision: i64,
}

struct VoiceResultIoRequest(VoiceResultIoPending);

#[derive(Clone, Copy)]
enum VoiceResultIoKind {
    Tts,
    Sync,
}

struct VoiceResultIoReply {
    context: VoiceResultIoContext,
    result: Result<VoiceResultIoOutput, String>,
}

struct VoiceResultIoOutput {
    operation: OperationRecord,
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
    effect: VoiceResultUiEffect,
}

enum VoiceResultUiEffect {
    Tts {
        receipt: Option<Value>,
        purpose: String,
        saved_partial_batch: bool,
        request_id: Option<String>,
    },
    Sync {
        receipt: Option<Value>,
        request_path: String,
        request_sha256: String,
        preflight_fingerprint: String,
    },
}

/// Background registration for completed Voice runs. It stays owned by the
/// Voice UI so failed durable writes can be retried from that panel.
pub(super) struct VoiceResultIoState {
    worker_tx: Option<Sender<VoiceResultIoRequest>>,
    worker_rx: Option<Receiver<VoiceResultIoReply>>,
    pending: HashMap<u64, VoiceResultIoPending>,
    retries: HashMap<String, Vec<VoiceResultIoPending>>,
    failures: HashMap<u64, String>,
    seen_runs: HashSet<(String, String)>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    status: HashMap<String, String>,
    ui_context: Option<egui::Context>,
}

impl Default for VoiceResultIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            pending: HashMap::new(),
            retries: HashMap::new(),
            failures: HashMap::new(),
            seen_runs: HashSet::new(),
            active_project_id: String::new(),
            project_generation: 0,
            next_id: 0,
            status: HashMap::new(),
            ui_context: None,
        }
    }
}

impl TrackContentApp {
    fn ensure_visual_variation_worker(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if self.visual_variation.io.worker_tx.is_some()
            && self.visual_variation.io.worker_rx.is_some()
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<VisualVariationIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<VisualVariationIoReply>();
        let worker_ctx = ctx.clone();
        let spawn_result = std::thread::Builder::new()
            .name("visual-variation-ui-io".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let VisualVariationIoRequest { context, job } = request;
                    let result = execute_visual_variation_io_job(job);
                    if reply_tx
                        .send(VisualVariationIoReply { context, result })
                        .is_err()
                    {
                        break;
                    }
                    worker_ctx.request_repaint();
                }
            });
        match spawn_result {
            Ok(_) => {
                self.visual_variation.io.worker_tx = Some(request_tx);
                self.visual_variation.io.worker_rx = Some(reply_rx);
                Ok(())
            }
            Err(error) => Err(format!(
                "Impossible de démarrer le worker Variations visuelles : {error}"
            )),
        }
    }

    fn enqueue_visual_variation_io(
        &mut self,
        ctx: &egui::Context,
        project_id: String,
        run_id: String,
        input_fingerprint: String,
        artifact_id: String,
        job: VisualVariationIoJob,
        status: &str,
    ) {
        let context = {
            let io = &mut self.visual_variation.io;
            io.next_id = io.next_id.wrapping_add(1).max(1);
            VisualVariationIoContext {
                id: io.next_id,
                project_generation: if io.active_project_id == project_id {
                    io.project_generation
                } else {
                    0
                },
                input_generation: if io.active_project_id == project_id {
                    io.input_generation
                } else {
                    0
                },
                project_id: project_id.clone(),
                input_fingerprint,
                run_id,
                artifact_id,
            }
        };
        let pending = VisualVariationIoPending {
            context: context.clone(),
            job: job.clone(),
        };
        if let Err(message) = self.ensure_visual_variation_worker(ctx) {
            self.visual_variation
                .io
                .failures
                .insert(context.id, message.clone());
            self.visual_variation
                .io
                .retries
                .entry(project_id)
                .or_default()
                .push(pending);
            if self.shell.project_id == context.project_id {
                self.visual_variation.error = Some(message);
            }
            return;
        }
        let request = VisualVariationIoRequest { context, job };
        let send_result = self
            .visual_variation
            .io
            .worker_tx
            .as_ref()
            .map(|sender| sender.send(request));
        match send_result {
            Some(Ok(())) => {
                self.visual_variation
                    .io
                    .pending
                    .insert(pending.context.id, pending.clone());
                self.visual_variation
                    .io
                    .status
                    .insert(project_id, status.to_owned());
            }
            Some(Err(error)) => {
                let message = format!(
                    "Worker Variations visuelles indisponible; l’opération reste réessayable : {error}"
                );
                self.visual_variation
                    .io
                    .failures
                    .insert(pending.context.id, message.clone());
                self.visual_variation
                    .io
                    .retries
                    .entry(project_id.clone())
                    .or_default()
                    .push(pending);
                if self.shell.project_id == project_id {
                    self.visual_variation.error = Some(message);
                }
                self.visual_variation.io.worker_tx = None;
                self.visual_variation.io.worker_rx = None;
            }
            None => {
                let message =
                    "Worker Variations visuelles indisponible; l’opération reste réessayable."
                        .to_owned();
                self.visual_variation
                    .io
                    .failures
                    .insert(pending.context.id, message.clone());
                self.visual_variation
                    .io
                    .retries
                    .entry(project_id)
                    .or_default()
                    .push(pending);
                self.visual_variation.error = Some(message);
            }
        }
    }

    fn poll_visual_variation_io(&mut self, ctx: &egui::Context) {
        let mut replies = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self.visual_variation.io.worker_rx.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(reply) => replies.push(reply),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.visual_variation.io.worker_rx = None;
            self.visual_variation.io.worker_tx = None;
            for (_, pending) in std::mem::take(&mut self.visual_variation.io.pending) {
                replies.push(VisualVariationIoReply {
                    context: pending.context,
                    result: Err(
                        "Le worker Variations visuelles s’est arrêté avant de confirmer l’opération."
                            .to_owned(),
                    ),
                });
            }
        }
        for reply in replies {
            let Some(pending) = self.visual_variation.io.pending.remove(&reply.context.id) else {
                continue;
            };
            self.visual_variation
                .io
                .completed
                .push(VisualVariationIoCompletion {
                    context: reply.context,
                    job: pending.job,
                    result: reply.result,
                });
        }
        let completions = std::mem::take(&mut self.visual_variation.io.completed);
        for completion in completions {
            let project_id = completion.context.project_id.clone();
            let project_is_current = self.shell.project_id == project_id
                && self.visual_variation.io.active_project_id == project_id;
            let generation_is_current = project_is_current
                && self.visual_variation.io.project_generation
                    == completion.context.project_generation;
            let input_is_current = completion.context.input_fingerprint.is_empty()
                || (self.visual_variation.io.input_generation
                    == completion.context.input_generation
                    && visual_variation_input_fingerprint(&self.scripts.inputs)
                        == completion.context.input_fingerprint);
            match completion.result {
                Ok(output) => {
                    self.visual_variation
                        .io
                        .failures
                        .remove(&completion.context.id);
                    if let Some(retries) = self.visual_variation.io.retries.get_mut(&project_id) {
                        retries.retain(|pending| pending.context.id != completion.context.id);
                        if retries.is_empty() {
                            self.visual_variation.io.retries.remove(&project_id);
                        }
                    }
                    if !self
                        .visual_variation
                        .io
                        .pending
                        .values()
                        .any(|pending| pending.context.project_id == project_id)
                    {
                        self.visual_variation.io.status.remove(&project_id);
                    }
                    match output {
                        VisualVariationIoOutput::RunStored(operation) => {
                            let run_id = completion.context.run_id.clone();
                            if generation_is_current {
                                self.visual_variation.registered_run_id = run_id;
                            }
                            if generation_is_current && input_is_current {
                                let script_id = operation
                                    .settings
                                    .get("scriptId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default();
                                match script_id {
                                    "capcut.visual-variation-watch-status"
                                    | "capcut.visual-variation-watch-start"
                                    | "capcut.visual-variation-watch-stop" => {
                                        self.visual_variation.watcher_receipt =
                                            Some(operation.outputs.clone());
                                    }
                                    "capcut.visual-variation-inspect" => {
                                        self.visual_variation.report =
                                            operation.outputs.get("report").cloned();
                                        self.visual_variation.preflight = None;
                                        let ids: BTreeSet<String> = self
                                            .visual_variation
                                            .report
                                            .as_ref()
                                            .and_then(|report| report.get("media"))
                                            .and_then(Value::as_array)
                                            .into_iter()
                                            .flatten()
                                            .filter_map(|item| {
                                                item.get("mediaId")
                                                    .and_then(Value::as_str)
                                                    .map(str::to_owned)
                                            })
                                            .collect();
                                        self.visual_variation
                                            .selected_ids
                                            .retain(|id| ids.contains(id));
                                    }
                                    "capcut.visual-variation-preflight" => {
                                        if let Some(report) = operation.outputs.get("report") {
                                            self.visual_variation.report = Some(report.clone());
                                        }
                                        self.visual_variation.preflight =
                                            Some(operation.outputs.clone());
                                    }
                                    _ => {}
                                }
                                self.visual_variation.error = None;
                                self.visual_variation.notice =
                                    Some(visual_variation_success_notice(
                                        script_id,
                                        &operation,
                                        &project_id,
                                    ));
                            } else if project_is_current {
                                self.visual_variation.notice = Some(
                                    "Le résultat a été enregistré pour un état antérieur des entrées; l’affichage courant est conservé."
                                        .to_owned(),
                                );
                            }
                            if project_is_current {
                                self.refresh_operations();
                            }
                        }
                        VisualVariationIoOutput::ArtifactOpened => {
                            if generation_is_current
                                && self.shell.artifacts.iter().any(|artifact| {
                                    artifact.project_id == project_id
                                        && artifact.artifact_id == completion.context.artifact_id
                                })
                            {
                                self.visual_variation.notice =
                                    Some("Dossier de l’artefact ouvert.".to_owned());
                            }
                        }
                    }
                }
                Err(error) => {
                    self.visual_variation
                        .io
                        .failures
                        .insert(completion.context.id, error.clone());
                    self.visual_variation
                        .io
                        .retries
                        .entry(project_id.clone())
                        .or_default()
                        .push(VisualVariationIoPending {
                            context: completion.context.clone(),
                            job: completion.job,
                        });
                    if !self
                        .visual_variation
                        .io
                        .pending
                        .values()
                        .any(|pending| pending.context.project_id == project_id)
                    {
                        self.visual_variation.io.status.remove(&project_id);
                    }
                    if project_is_current {
                        self.visual_variation.error = Some(error);
                    }
                }
            }
        }
        if self
            .visual_variation
            .io
            .pending
            .values()
            .any(|pending| pending.context.project_id == self.shell.project_id)
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn retry_visual_variation_io(&mut self, ctx: &egui::Context, id: u64) {
        let project_id = self.shell.project_id.clone();
        let Some(retries) = self.visual_variation.io.retries.get_mut(&project_id) else {
            return;
        };
        let Some(index) = retries.iter().position(|pending| pending.context.id == id) else {
            return;
        };
        let pending = retries.remove(index);
        if retries.is_empty() {
            self.visual_variation.io.retries.remove(&project_id);
        }
        self.visual_variation.io.failures.remove(&id);
        self.visual_variation.error = None;
        self.enqueue_visual_variation_io(
            ctx,
            project_id,
            pending.context.run_id,
            pending.context.input_fingerprint,
            pending.context.artifact_id,
            pending.job,
            "Nouvelle tentative de l’opération Variations visuelles…",
        );
    }

    fn visual_variation_io_status_ui(&mut self, ui: &mut egui::Ui) {
        let project_id = self.shell.project_id.clone();
        if let Some(status) = self.visual_variation.io.status.get(&project_id) {
            ui.label(status);
        }
        let retries = self
            .visual_variation
            .io
            .retries
            .get(&project_id)
            .cloned()
            .unwrap_or_default();
        for pending in retries {
            if let Some(error) = self.visual_variation.io.failures.get(&pending.context.id) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            let label = if pending.context.run_id.is_empty() {
                "Réessayer l’ouverture de l’artefact".to_owned()
            } else {
                format!(
                    "Réessayer l’enregistrement du run {}",
                    pending.context.run_id
                )
            };
            if ui.button(label).clicked() {
                self.retry_visual_variation_io(ui.ctx(), pending.context.id);
            }
        }
    }

    pub(super) fn sync_visual_variation_inputs(&mut self) {
        if self.visual_variation.loaded_project_id != self.shell.project_id {
            self.visual_variation.loaded_project_id = self.shell.project_id.clone();
            self.visual_variation.report = None;
            self.visual_variation.preflight = None;
            self.visual_variation.selected_ids.clear();
            self.visual_variation.watcher_receipt = None;
            self.visual_variation.error = None;
            self.visual_variation.notice = None;
            self.visual_variation.registered_run_id.clear();
            self.scripts.plan = None;
            self.scripts.inputs.clear();
        }
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        self.scripts
            .inputs
            .insert("projectId".to_owned(), self.shell.project_id.clone());
        self.scripts.inputs.insert(
            "draftId".to_owned(),
            project
                .and_then(|item| item.draft_id.clone())
                .unwrap_or_default(),
        );
        self.scripts.inputs.insert(
            "projectTitle".to_owned(),
            project.map(|item| item.title.clone()).unwrap_or_default(),
        );
        let media_ids: Vec<&str> = self
            .visual_variation
            .selected_ids
            .iter()
            .map(String::as_str)
            .collect();
        self.scripts.inputs.insert(
            "mediaIds".to_owned(),
            serde_json::to_string(&media_ids).unwrap_or_else(|_| "[]".to_owned()),
        );
        let input_fingerprint = serde_json::to_string(&self.scripts.inputs).unwrap_or_default();
        let io = &mut self.visual_variation.io;
        if io.active_project_id != self.shell.project_id {
            io.active_project_id = self.shell.project_id.clone();
            io.project_generation = io.project_generation.wrapping_add(1).max(1);
            io.input_generation = 0;
            io.input_fingerprint.clear();
        }
        if io.input_fingerprint != input_fingerprint {
            io.input_fingerprint = input_fingerprint;
            io.input_generation = io.input_generation.wrapping_add(1).max(1);
        }
    }

    pub(super) fn sync_vectorize_script_inputs(&mut self) {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let title = project
            .map(|project| project.title.clone())
            .unwrap_or_default();
        let draft_id = project
            .and_then(|project| project.draft_id.clone())
            .unwrap_or_default();
        let revision = project
            .map(|project| project.current_revision.max(0).to_string())
            .unwrap_or_default();
        let mut values = vec![
            ("projectId", self.shell.project_id.clone()),
            ("draftId", draft_id),
            ("projectTitle", title),
            ("expectedRevision", revision),
        ];
        if matches!(
            self.shell.module_action_id.as_str(),
            "vectorize.preflight" | "vectorize.run"
        ) {
            values.extend([
                ("sourceMediaId", self.vectorize.selected_media_id.clone()),
                ("profile", self.vectorize.profile.clone()),
                ("prompt", self.vectorize.prompt.trim().to_owned()),
            ]);
        }
        if self.shell.module_action_id == "vectorize.export" {
            values.push(("jobId", self.vectorize.job_id.clone()));
        }
        let relevant_ids: BTreeSet<&str> = values.iter().map(|(id, _)| *id).collect();
        let changed = self.scripts.inputs.iter().any(|(id, old)| {
            !relevant_ids.contains(id.as_str())
                || values
                    .iter()
                    .find(|(value_id, _)| *value_id == id)
                    .is_some_and(|(_, value)| value != old)
        }) || values
            .iter()
            .any(|(id, _)| !self.scripts.inputs.contains_key(*id));
        self.scripts
            .inputs
            .retain(|id, _| relevant_ids.contains(id.as_str()));
        for (id, value) in values {
            self.scripts.inputs.insert(id.to_owned(), value);
        }
        if changed {
            self.scripts.plan = None;
        }
    }

    pub(super) fn invalidate_vectorize_preflight(&mut self) {
        self.vectorize.preflight = None;
        self.scripts.plan = None;
    }

    pub(super) fn vectorize_link_ready(&self) -> bool {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .is_some_and(|project| {
                !self.shell.project_id.is_empty()
                    && !self.shell.draft_id.is_empty()
                    && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            })
    }

    pub(super) fn vectorize_selected_photo_available(&self) -> bool {
        let Some(report) = self.vectorize.sources_report.as_ref() else {
            return false;
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            return false;
        };
        if report.get("projectId").and_then(Value::as_str) != Some(self.shell.project_id.as_str())
            || report.get("draftId").and_then(Value::as_str) != Some(self.shell.draft_id.as_str())
            || report.get("name").and_then(Value::as_str) != Some(project.title.as_str())
        {
            return false;
        }
        report
            .get("images")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|image| {
                image.get("mediaId").and_then(Value::as_str)
                    == Some(self.vectorize.selected_media_id.as_str())
                    && image.get("kind").and_then(Value::as_str) == Some("photo")
                    && image.get("available").and_then(Value::as_bool) == Some(true)
            })
    }

    pub(super) fn vectorize_preflight_matches_current(&self) -> bool {
        let Some(preflight) = self.vectorize.preflight.as_ref() else {
            return false;
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            return false;
        };
        let expected_revision = project.current_revision;
        let expected_prompt_hash = format!(
            "{:x}",
            Sha256::digest(self.vectorize.prompt.trim().as_bytes())
        );
        preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("draftId").and_then(Value::as_str)
                == Some(self.shell.draft_id.as_str())
            && preflight.get("expectedRevision").and_then(Value::as_i64) == Some(expected_revision)
            && preflight.get("sourceMediaId").and_then(Value::as_str)
                == Some(self.vectorize.selected_media_id.as_str())
            && preflight.get("profile").and_then(Value::as_str)
                == Some(self.vectorize.profile.as_str())
            && preflight.get("promptSha256").and_then(Value::as_str)
                == Some(expected_prompt_hash.as_str())
            && self.vectorize_link_ready()
            && self.vectorize_selected_photo_available()
    }

    pub(super) fn vectorize_result_matches_current(&self) -> bool {
        let Some(result) = self.vectorize.result.as_ref() else {
            return false;
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            return false;
        };
        result.get("format").and_then(Value::as_str) == Some("track-content-vectorize-result-v1")
            && result.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && result.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && result.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
            && result.get("expectedRevision").and_then(Value::as_i64)
                == Some(project.current_revision)
            && result.get("jobId").and_then(Value::as_str) == Some(self.vectorize.job_id.as_str())
            && self.vectorize_link_ready()
    }

    pub(super) fn visual_variation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_visual_variation_inputs();
        let io_context = ui.ctx().clone();
        self.visual_variation.io.ui_context = Some(io_context.clone());
        self.poll_visual_variation_io(&io_context);
        ui.heading("Variations visuelles");
        ui.label("Inspection, précontrôle, rendu MP4 image-only et ajout transactionnel d’une piste miroir au brouillon CapCut lié.");
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && !self.shell.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte verrouillé").strong());
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    self.shell.project_id.as_str()
                }
            ));
            ui.label(format!(
                "draftId : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    self.shell.draft_id.as_str()
                }
            ));
            if let Some(project) = &active {
                ui.small(format!(
                    "Titre Studio : {} · titre CapCut : {}",
                    project.title,
                    project.capcut_title.as_deref().unwrap_or("non lié")
                ));
            }
            if !link_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet dont le draftId est lié et dont les titres Studio et CapCut correspondent exactement.");
            }
            if ui.button("Changer de projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Médias vidéo du brouillon").strong());
            ui.small("Inspecte d’abord le brouillon. Coche explicitement chaque vidéo à traiter comme média réutilisé ou hybride; aucune vidéo n’est sélectionnée par défaut.");
            let media = self
                .visual_variation
                .report
                .as_ref()
                .and_then(|report| report.get("media"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucun rapport chargé. Utilise l’action d’inspection ci-dessous.");
            } else {
                let mut changed = false;
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        for item in &media {
                            let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else {
                                continue;
                            };
                            let mut selected =
                                self.visual_variation.selected_ids.contains(media_id);
                            let label = format!(
                                "{} · {} occurrence(s) · {}",
                                item.get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Vidéo sans nom"),
                                item.get("occurrenceCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                if item.get("available").and_then(Value::as_bool) == Some(true) {
                                    "source disponible"
                                } else {
                                    "source absente"
                                }
                            );
                            if ui.checkbox(&mut selected, label).changed() {
                                if selected {
                                    self.visual_variation
                                        .selected_ids
                                        .insert(media_id.to_owned());
                                } else {
                                    self.visual_variation.selected_ids.remove(media_id);
                                }
                                changed = true;
                            }
                            ui.small(format!(
                                "{} · {} · miroir {}",
                                item.get("fileName").and_then(Value::as_str).unwrap_or("—"),
                                item.get("duration")
                                    .and_then(Value::as_f64)
                                    .map(|value| format!("{value:.1} s"))
                                    .unwrap_or_else(|| "durée inconnue".to_owned()),
                                if item.get("mirrored").and_then(Value::as_bool) == Some(true) {
                                    "actif"
                                } else {
                                    "inactif ou mixte"
                                }
                            ));
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.visual_variation.selected_ids = media
                            .iter()
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        changed = true;
                    }
                    if ui.button("Tout désélectionner").clicked() {
                        self.visual_variation.selected_ids.clear();
                        changed = true;
                    }
                    ui.label(format!(
                        "{} sélectionnée(s)",
                        self.visual_variation.selected_ids.len()
                    ));
                });
                if changed {
                    self.visual_variation.preflight = None;
                    self.scripts.plan = None;
                    self.scripts.inputs.insert(
                        "mediaIds".to_owned(),
                        serde_json::to_string(
                            &self
                                .visual_variation
                                .selected_ids
                                .iter()
                                .collect::<Vec<_>>(),
                        )
                        .unwrap_or_else(|_| "[]".to_owned()),
                    );
                }
            }
        });

        if let Some(preflight) = &self.visual_variation.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                let ready = preflight.get("status").and_then(Value::as_str) == Some("ready");
                ui.label(
                    egui::RichText::new(if ready {
                        "Précontrôle prêt"
                    } else {
                        "Précontrôle bloqué"
                    })
                    .strong(),
                );
                ui.label(format!(
                    "Action : {} · recette : {}",
                    preflight
                        .get("action")
                        .and_then(Value::as_str)
                        .unwrap_or("—"),
                    preflight
                        .get("recipeId")
                        .and_then(Value::as_str)
                        .unwrap_or("—")
                ));
                if let Some(blockers) = preflight.get("blockers").and_then(Value::as_array) {
                    for blocker in blockers.iter().filter_map(Value::as_str) {
                        ui.colored_label(crate::ui_theme::error(ui), blocker);
                    }
                }
                if let Some(ffmpeg) = preflight.get("ffmpeg") {
                    ui.small(format!(
                        "FFmpeg : {} · encodeur {}",
                        ffmpeg
                            .get("version")
                            .and_then(Value::as_str)
                            .unwrap_or("non requis ou indisponible"),
                        ffmpeg.get("encoder").and_then(Value::as_str).unwrap_or("—")
                    ));
                }
                ui.small(format!(
                    "Taille estimée : {:.1} Mio · espace libre : {}",
                    preflight
                        .get("estimatedOutputBytes")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                        / 1_048_576.0,
                    preflight
                        .get("freeBytes")
                        .and_then(Value::as_f64)
                        .map(|bytes| format!("{:.1} Mio", bytes / 1_048_576.0))
                        .unwrap_or_else(|| "non vérifié".to_owned())
                ));
            });
        }

        self.render_module_action_shortcuts(ui, "visual-variation");

        let watcher_receipt = self.visual_variation.watcher_receipt.clone();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Surveillance miroir persistante").strong());
            ui.small("Le watcher ne traite que les médias explicitement choisis. Son état est conservé dans SQLite et son worker est relancé au démarrage de Desktop.");
            if ui.button("Choisir l’action « Consulter l’état »").clicked() {
                self.shell.module_action_id = "capcut.visual-variation-watch-status".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
                self.scripts.pending_approval = None;
            }
            if let Some(receipt) = watcher_receipt {
                ui.separator();
                if let Some(watcher) = receipt.get("watcher").filter(|value| !value.is_null()) {
                    let status = watcher
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown");
                    ui.label(format!("État : {}", visual_watcher_status_label(status)));
                    ui.small(format!(
                        "Médias suivis : {} · dernier append : {}",
                        watcher
                            .get("mediaIds")
                            .and_then(Value::as_array)
                            .map(Vec::len)
                            .unwrap_or(0),
                        watcher
                            .get("lastOperationId")
                            .and_then(Value::as_str)
                            .unwrap_or("aucun")
                    ));
                    let stale_binding = watcher.get("draftId").and_then(Value::as_str)
                        != Some(self.shell.draft_id.as_str())
                        || watcher.get("projectTitle").and_then(Value::as_str)
                            != active.as_ref().map(|project| project.title.as_str());
                    if stale_binding
                        && watcher.get("enabled").and_then(Value::as_bool) == Some(true)
                    {
                        ui.colored_label(crate::ui_theme::warning(ui), "Cette configuration active pointe vers un ancien draft ou titre. Arrête-la avant de démarrer la surveillance sur la liaison actuelle.");
                    } else if stale_binding {
                        ui.small(
                            "Configuration conservée pour un ancien draft; elle est inactive.",
                        );
                    }
                    if let Some(error) = watcher
                        .get("error")
                        .and_then(Value::as_str)
                        .filter(|error| !error.is_empty())
                    {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                    if let Some(last_result) = watcher.get("lastResult") {
                        ui.small(format!(
                            "Dernier résultat : {}",
                            last_result
                                .get("status")
                                .and_then(Value::as_str)
                                .unwrap_or("reçu conservé")
                        ));
                    }
                } else {
                    ui.label("Aucune surveillance enregistrée pour ce projet.");
                }
                if let Some(service) = receipt.get("service") {
                    let running = service.get("running").and_then(Value::as_bool) == Some(true);
                    let heartbeat_at = service.get("heartbeatAtMs").and_then(Value::as_i64);
                    let heartbeat_stale =
                        heartbeat_at.is_some_and(visual_watcher_heartbeat_is_stale);
                    let worker_label = if !running {
                        "arrêté ou non démarré"
                    } else if heartbeat_stale {
                        "processus joignable, signal ancien — worker possiblement bloqué"
                    } else {
                        "actif"
                    };
                    ui.label(format!("Worker : {worker_label}"));
                    if let Some(pid) = service.get("workerPid").and_then(Value::as_u64) {
                        ui.small(format!("PID {pid}"));
                    }
                    if let Some(heartbeat) = heartbeat_at {
                        ui.small(format!(
                            "Dernier signal : {}",
                            visual_watcher_heartbeat_label(heartbeat)
                        ));
                    }
                }
                if receipt.get("pendingAppend").and_then(Value::as_bool) == Some(true) {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Un append déjà engagé se termine ou restaure sa sauvegarde avant l’arrêt.",
                    );
                }
                if receipt
                    .get("pendingResourceAdmission")
                    .and_then(Value::as_bool)
                    == Some(true)
                {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Arrêt en attente : le worker quitte avant de demander un bail d’écriture.",
                    );
                }
            } else {
                ui.label("État non chargé. Sélectionne « Consulter l’état » dans les actions natives, puis exécute l’action de lecture.");
            }
        });

        self.visual_variation_io_status_ui(ui);
        if let Some(error) = &self.visual_variation.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.visual_variation.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }

        let stored = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id
                    && artifact.tool_id == "visual-variation"
            })
            .cloned()
            .collect::<Vec<_>>();
        if !stored.is_empty() {
            ui.heading(format!(
                "Résultats et rapports enregistrés · {}",
                stored.len()
            ));
            for artifact in stored {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {}", artifact.name, artifact.kind));
                    if ui.small_button("Copier le chemin").clicked() {
                        ui.ctx().copy_text(artifact.storage_ref.clone());
                    }
                    if ui
                        .small_button(if artifact.mime_type == "video/mp4" {
                            "Lire / ouvrir"
                        } else {
                            "Ouvrir"
                        })
                        .clicked()
                    {
                        self.enqueue_visual_variation_io(
                            ui.ctx(),
                            self.shell.project_id.clone(),
                            String::new(),
                            String::new(),
                            artifact.artifact_id.clone(),
                            VisualVariationIoJob::OpenArtifact {
                                storage_ref: artifact.storage_ref.clone(),
                            },
                            "Ouverture de l’artefact Variations visuelles…",
                        );
                    }
                });
            }
        }
        if let Some(report) = &self.visual_variation.report {
            let mut text = serde_json::to_string_pretty(report).unwrap_or_default();
            if ui.button("Copier le rapport d’inspection").clicked() {
                ui.ctx().copy_text(text.clone());
            }
            egui::CollapsingHeader::new("Rapport complet d’inspection").show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .interactive(false)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        }
    }

    fn ensure_voice_result_worker(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if self.voice.voice_result_io.worker_tx.is_some()
            && self.voice.voice_result_io.worker_rx.is_some()
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<VoiceResultIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<VoiceResultIoReply>();
        let worker_ctx = ctx.clone();
        std::thread::Builder::new()
            .name("voice-result-registration".to_owned())
            .spawn(move || {
                while let Ok(VoiceResultIoRequest(pending)) = request_rx.recv() {
                    let context = pending.context.clone();
                    let result = match pending.kind {
                        VoiceResultIoKind::Tts => {
                            process_voice_tts_run(&pending.run, pending.draft_id)
                        }
                        VoiceResultIoKind::Sync => {
                            process_voice_sync_run(&pending.run, pending.project.as_ref())
                        }
                    };
                    if reply_tx
                        .send(VoiceResultIoReply { context, result })
                        .is_err()
                    {
                        break;
                    }
                    worker_ctx.request_repaint();
                }
            })
            .map_err(|error| {
                format!("Impossible de démarrer le worker d’inscription vocale : {error}")
            })?;
        self.voice.voice_result_io.worker_tx = Some(request_tx);
        self.voice.voice_result_io.worker_rx = Some(reply_rx);
        Ok(())
    }

    fn sync_voice_result_project(&mut self) {
        if self.voice.voice_result_io.active_project_id != self.shell.project_id {
            self.voice.voice_result_io.active_project_id = self.shell.project_id.clone();
            self.voice.voice_result_io.project_generation = self
                .voice
                .voice_result_io
                .project_generation
                .wrapping_add(1)
                .max(1);
        }
    }

    fn enqueue_voice_result_io(&mut self, run: &Value, kind: VoiceResultIoKind) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let allowed = match kind {
            VoiceResultIoKind::Tts => {
                matches!(script_id, "audio.tts-preflight" | "audio.tts-generate")
            }
            VoiceResultIoKind::Sync => matches!(
                script_id,
                "audio.capcut-sync-preflight" | "audio.capcut-sync-apply"
            ),
        };
        if !allowed
            || matches!(
                run.get("status").and_then(Value::as_str),
                Some("queued" | "running")
            )
        {
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty() || project_id.is_empty() {
            return;
        }
        if !self
            .voice
            .voice_result_io
            .seen_runs
            .insert((project_id.clone(), run_id.clone()))
        {
            return;
        }
        self.sync_voice_result_project();
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id);
        let context = {
            let io = &mut self.voice.voice_result_io;
            io.next_id = io.next_id.wrapping_add(1).max(1);
            VoiceResultIoContext {
                id: io.next_id,
                project_id: project_id.clone(),
                project_generation: if io.active_project_id == project_id {
                    io.project_generation
                } else {
                    0
                },
                run_id,
                script_id: script_id.to_owned(),
                request_path: run
                    .pointer("/inputs/requestPath")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                request_sha256: run
                    .pointer("/inputs/requestSha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            }
        };
        let pending = VoiceResultIoPending {
            context: context.clone(),
            run: run.clone(),
            draft_id: project.and_then(|project| project.draft_id.clone()),
            project: project.map(|project| VoiceResultProjectBinding {
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
                current_revision: project.current_revision,
            }),
            kind,
        };
        let ctx = self
            .voice
            .voice_result_io
            .ui_context
            .clone()
            .unwrap_or_default();
        let message = self.ensure_voice_result_worker(&ctx).err();
        if let Some(message) = message {
            self.voice
                .voice_result_io
                .failures
                .insert(context.id, message.clone());
            self.voice
                .voice_result_io
                .retries
                .entry(project_id.clone())
                .or_default()
                .push(pending);
            if project_id == self.shell.project_id {
                self.voice.tts_error = Some(message);
            }
            return;
        }
        let sent = self
            .voice
            .voice_result_io
            .worker_tx
            .as_ref()
            .map(|sender| sender.send(VoiceResultIoRequest(pending.clone())));
        match sent {
            Some(Ok(())) => {
                self.voice
                    .voice_result_io
                    .pending
                    .insert(context.id, pending);
                self.voice.voice_result_io.status.insert(
                    project_id,
                    "Vérification du reçu vocal et inscription durable en cours…".to_owned(),
                );
            }
            Some(Err(error)) => {
                let message =
                    format!("Worker Voice indisponible; le résultat reste réessayable : {error}");
                self.voice
                    .voice_result_io
                    .failures
                    .insert(context.id, message.clone());
                self.voice
                    .voice_result_io
                    .retries
                    .entry(project_id.clone())
                    .or_default()
                    .push(pending);
                if project_id == self.shell.project_id {
                    self.voice.tts_error = Some(message);
                }
            }
            None => {
                let message =
                    "Worker Voice indisponible; le résultat reste réessayable.".to_owned();
                self.voice
                    .voice_result_io
                    .failures
                    .insert(context.id, message.clone());
                self.voice
                    .voice_result_io
                    .retries
                    .entry(project_id.clone())
                    .or_default()
                    .push(pending);
                if project_id == self.shell.project_id {
                    self.voice.tts_error = Some(message);
                }
            }
        }
    }

    pub(super) fn poll_voice_result_io(&mut self, ctx: &egui::Context) {
        self.sync_voice_result_project();
        self.voice.voice_result_io.ui_context = Some(ctx.clone());
        let mut replies = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self.voice.voice_result_io.worker_rx.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(reply) => replies.push(reply),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.voice.voice_result_io.worker_rx = None;
            self.voice.voice_result_io.worker_tx = None;
            for (_, pending) in std::mem::take(&mut self.voice.voice_result_io.pending) {
                replies.push(VoiceResultIoReply {
                    context: pending.context,
                    result: Err(
                        "Le worker Voice s’est arrêté avant l’accusé d’inscription durable."
                            .to_owned(),
                    ),
                });
            }
        }
        for reply in replies {
            let Some(pending) = self.voice.voice_result_io.pending.remove(&reply.context.id) else {
                continue;
            };
            let project_id = reply.context.project_id.clone();
            let project_is_current = self.shell.project_id == project_id
                && self.voice.voice_result_io.active_project_id == project_id
                && self.voice.voice_result_io.project_generation
                    == reply.context.project_generation;
            let request_is_current = project_is_current
                && match reply.context.script_id.as_str() {
                    "audio.tts-preflight" | "audio.tts-generate" => {
                        self.voice.tts_request_path.as_ref().is_some_and(|path| {
                            path.to_string_lossy().as_ref() == reply.context.request_path.as_str()
                        }) && self.voice.tts_request_sha256 == reply.context.request_sha256
                    }
                    _ => {
                        self.voice.sync_request_path.as_ref().is_some_and(|path| {
                            path.to_string_lossy().as_ref() == reply.context.request_path.as_str()
                        }) && self.voice.sync_request_sha256 == reply.context.request_sha256
                    }
                };
            match reply.result {
                Ok(output) => {
                    self.voice
                        .voice_result_io
                        .failures
                        .remove(&reply.context.id);
                    let retries_empty = if let Some(retries) =
                        self.voice.voice_result_io.retries.get_mut(&project_id)
                    {
                        retries.retain(|item| item.context.id != reply.context.id);
                        retries.is_empty()
                    } else {
                        false
                    };
                    if retries_empty {
                        self.voice.voice_result_io.retries.remove(&project_id);
                    }
                    if project_is_current {
                        self.shell.operations = output.operations.clone();
                        self.voice.tts_artifacts = output
                            .artifacts
                            .into_iter()
                            .filter(|artifact| artifact.tool_id == "voice")
                            .collect();
                        if request_is_current {
                            self.voice.tts_error = output.operation.error.clone();
                        }
                        if request_is_current {
                            match output.effect {
                                VoiceResultUiEffect::Tts {
                                    receipt,
                                    purpose,
                                    saved_partial_batch,
                                    request_id,
                                } => {
                                    let script_id = reply.context.script_id.as_str();
                                    if output.operation.status == "completed"
                                        && script_id == "audio.tts-preflight"
                                    {
                                        if let Some(receipt) = receipt.as_ref() {
                                            if request_id.as_deref()
                                                == Some(self.voice.tts_request_id.as_str())
                                                && voice_tts_preflight_request_id(receipt)
                                                    == Some(self.voice.tts_request_id.as_str())
                                            {
                                                self.voice.tts_preflight = Some(receipt.clone());
                                                self.voice.tts_notice = Some("Edge TTS, FFmpeg, destination et bail partagé vérifiés. Le texte n’a pas été transmis.".to_owned());
                                            }
                                        }
                                    } else if script_id == "audio.tts-generate"
                                        && (output.operation.status == "completed"
                                            || saved_partial_batch)
                                    {
                                        self.voice.tts_request_stale = true;
                                        self.voice.tts_preflight = None;
                                        if purpose == "audition" {
                                            self.voice.tts_audition_history =
                                                saved_voice_auditions(&output.operations);
                                            self.voice.tts_audition_result =
                                                self.voice.tts_audition_history.first().cloned();
                                            self.voice.tts_audition_opened_request_id = None;
                                            self.voice.tts_approved_signature = None;
                                            self.voice.tts_approved_audition_request_id = None;
                                            self.voice.tts_batch_mode = false;
                                            self.voice.tts_notice = Some(if saved_partial_batch {
                                                "Batch partiel enregistré. Les auditions terminées restent disponibles dans l’historique; ouvre et écoute un profil avant de le valider pour la narration.".to_owned()
                                            } else if receipt.as_ref().is_some_and(|receipt| {
                                                receipt.get("format").and_then(Value::as_str)
                                                    == Some(
                                                        "track-content-voice-tts-batch-result-v1",
                                                    )
                                            }) {
                                                "Les quatre auditions vérifiées sont enregistrées. Ouvre et écoute le profil choisi dans l’historique avant de le valider pour la narration.".to_owned()
                                            } else {
                                                "Audition enregistrée. Ouvre et écoute le MP3, puis valide explicitement la voix avant toute narration complète.".to_owned()
                                            });
                                        } else {
                                            self.voice.tts_result = receipt;
                                            self.voice.tts_notice = Some("La narration complète, son SRT et son rapport ont été vérifiés et enregistrés dans les résultats du projet.".to_owned());
                                        }
                                    }
                                }
                                VoiceResultUiEffect::Sync {
                                    receipt,
                                    request_path,
                                    request_sha256,
                                    preflight_fingerprint,
                                } => {
                                    if output.operation.status == "completed"
                                        && reply.context.script_id == "audio.capcut-sync-preflight"
                                    {
                                        self.voice.sync_preflight = receipt.clone();
                                        if self.voice.sync_request_path.as_ref().is_some_and(
                                            |path| {
                                                path.to_string_lossy().as_ref()
                                                    == request_path.as_str()
                                            },
                                        ) && self.voice.sync_request_sha256 == request_sha256
                                        {
                                            self.shell.module_action_id =
                                                "audio.capcut-sync-apply".to_owned();
                                            self.scripts.selected_id =
                                                self.shell.module_action_id.clone();
                                            self.scripts.inputs.clear();
                                            self.scripts
                                                .inputs
                                                .insert("requestPath".to_owned(), request_path);
                                            self.scripts
                                                .inputs
                                                .insert("requestSha256".to_owned(), request_sha256);
                                            self.scripts.inputs.insert(
                                                "preflightFingerprint".to_owned(),
                                                preflight_fingerprint,
                                            );
                                            self.scripts.plan = None;
                                        }
                                        self.voice.tts_notice = Some("Précontrôle prêt : identité du projet, brouillon, artefacts, CapCut fermé, miroirs, FFmpeg et espace vérifiés. Prépare le plan puis confirme l’écriture dans Desktop.".to_owned());
                                    } else if output.operation.status == "completed" {
                                        self.voice.tts_notice = Some("Synchronisation terminée : les nouvelles pistes et le rapport vérifié sont disponibles dans les résultats Desktop.".to_owned());
                                    }
                                }
                            }
                        }
                    }
                    if !self
                        .voice
                        .voice_result_io
                        .pending
                        .values()
                        .any(|item| item.context.project_id == project_id)
                    {
                        self.voice.voice_result_io.status.remove(&project_id);
                    }
                }
                Err(error) => {
                    self.voice
                        .voice_result_io
                        .failures
                        .insert(reply.context.id, error.clone());
                    self.voice
                        .voice_result_io
                        .retries
                        .entry(project_id.clone())
                        .or_default()
                        .push(pending);
                    self.voice.voice_result_io.status.remove(&project_id);
                    if request_is_current {
                        self.voice.tts_error = Some(error);
                    }
                }
            }
        }
        if self
            .voice
            .voice_result_io
            .pending
            .values()
            .any(|pending| pending.context.project_id == self.shell.project_id)
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub(super) fn voice_result_io_status_ui(&mut self, ui: &mut egui::Ui) {
        let project_id = self.shell.project_id.clone();
        if let Some(status) = self.voice.voice_result_io.status.get(&project_id) {
            ui.label(status);
        }
        let retries = self
            .voice
            .voice_result_io
            .retries
            .get(&project_id)
            .cloned()
            .unwrap_or_default();
        for pending in retries {
            if let Some(error) = self.voice.voice_result_io.failures.get(&pending.context.id) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if ui
                .button(format!(
                    "Réessayer l’inscription du résultat vocal {}",
                    pending.context.run_id
                ))
                .clicked()
            {
                self.retry_voice_result_io(ui.ctx(), pending.context.id);
            }
        }
    }

    pub(super) fn voice_result_io_pending(&self) -> bool {
        !self.voice.voice_result_io.pending.is_empty()
    }

    fn retry_voice_result_io(&mut self, ctx: &egui::Context, id: u64) {
        self.sync_voice_result_project();
        let project_id = self.shell.project_id.clone();
        let (mut pending, retries_empty) = {
            let Some(retries) = self.voice.voice_result_io.retries.get_mut(&project_id) else {
                return;
            };
            let Some(index) = retries.iter().position(|pending| pending.context.id == id) else {
                return;
            };
            let pending = retries.remove(index);
            (pending, retries.is_empty())
        };
        if retries_empty {
            self.voice.voice_result_io.retries.remove(&project_id);
        }
        pending.context.project_generation = self.voice.voice_result_io.project_generation;
        self.voice.voice_result_io.failures.remove(&id);
        self.voice.tts_error = None;
        if let Err(error) = self.ensure_voice_result_worker(ctx) {
            self.voice
                .voice_result_io
                .failures
                .insert(id, error.clone());
            self.voice
                .voice_result_io
                .retries
                .entry(project_id.clone())
                .or_default()
                .push(pending);
            self.voice.tts_error = Some(error);
            return;
        }
        match self
            .voice
            .voice_result_io
            .worker_tx
            .as_ref()
            .map(|sender| sender.send(VoiceResultIoRequest(pending.clone())))
        {
            Some(Ok(())) => {
                self.voice.voice_result_io.pending.insert(id, pending);
                self.voice.voice_result_io.status.insert(
                    project_id,
                    "Nouvelle tentative d’inscription durable du résultat vocal…".to_owned(),
                );
            }
            Some(Err(error)) => {
                let message =
                    format!("Worker Voice indisponible; le résultat reste réessayable : {error}");
                self.voice
                    .voice_result_io
                    .failures
                    .insert(id, message.clone());
                self.voice
                    .voice_result_io
                    .retries
                    .entry(project_id)
                    .or_default()
                    .push(pending);
                self.voice.tts_error = Some(message);
            }
            None => {
                let message =
                    "Worker Voice indisponible; le résultat reste réessayable.".to_owned();
                self.voice
                    .voice_result_io
                    .failures
                    .insert(id, message.clone());
                self.voice
                    .voice_result_io
                    .retries
                    .entry(project_id)
                    .or_default()
                    .push(pending);
                self.voice.tts_error = Some(message);
            }
        }
    }

    pub(super) fn process_voice_tts_script_result(&mut self, run: &Value) {
        self.enqueue_voice_result_io(run, VoiceResultIoKind::Tts);
    }

    pub(super) fn process_voice_sync_script_result(&mut self, run: &Value) {
        self.enqueue_voice_result_io(run, VoiceResultIoKind::Sync);
    }

    pub(super) fn process_visual_variation_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("capcut.visual-variation-") {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty()
            || !self
                .visual_variation
                .io
                .seen_runs
                .insert((project_id.clone(), run_id.clone()))
        {
            return;
        }
        let binding = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| VisualVariationProjectBinding {
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
            });
        let input_fingerprint =
            visual_variation_input_fingerprint(run.get("inputs").unwrap_or(&Value::Null));
        let context = self
            .visual_variation
            .io
            .ui_context
            .clone()
            .unwrap_or_default();
        self.enqueue_visual_variation_io(
            &context,
            project_id,
            run_id,
            input_fingerprint,
            String::new(),
            VisualVariationIoJob::ProcessRun {
                run: run.clone(),
                binding,
            },
            "Vérification des reçus et inscription du résultat Variations visuelles…",
        );
    }
}

fn process_voice_sync_run(
    run: &Value,
    project_binding: Option<&VoiceResultProjectBinding>,
) -> Result<VoiceResultIoOutput, String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let request_path = run
        .pointer("/inputs/requestPath")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let request_sha256 = run
        .pointer("/inputs/requestSha256")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let request = local_voice_sync_request(&request_path, &request_sha256);
    let project = project_binding;
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let receipt = script_stdout_json(run);
    let mut operation_status = if status == "completed" {
        "completed"
    } else {
        "failed"
    };
    let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
    let mut artifacts = Vec::new();
    let mut preflight_fingerprint = run
        .pointer("/inputs/preflightFingerprint")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let result = (|| -> Result<(), String> {
        let request = request.as_ref().ok_or_else(|| {
            "La demande de synchronisation est absente, hors de Desktop, modifiée ou illisible."
                .to_owned()
        })?;
        if request.get("project_id").and_then(Value::as_str) != Some(project_id.as_str()) {
            return Err(
                "projectId du run et de la demande de synchronisation diffèrent.".to_owned(),
            );
        }
        let project =
            project.ok_or_else(|| "Le projet du run n’existe plus dans Desktop.".to_owned())?;
        let draft_id = request
            .get("draft_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let title = request
            .get("project_title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let revision = request
            .get("expected_revision")
            .and_then(Value::as_i64)
            .unwrap_or_default();
        if project.draft_id.as_deref() != Some(draft_id)
            || project.title != title
            || project.capcut_title.as_deref() != Some(title)
            || project.current_revision != revision
        {
            return Err("Le reçu ne correspond plus au draftId, au titre exact ou à la révision du projet Desktop.".to_owned());
        }
        let receipt = receipt
            .as_ref()
            .ok_or_else(|| "La synchronisation CapCut s’est terminée sans reçu JSON.".to_owned())?;
        match script_id {
            "audio.capcut-sync-preflight" => {
                let fingerprint = receipt
                    .get("fingerprint")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if receipt.get("format").and_then(Value::as_str)
                    != Some("track-content-capcut-voice-sync-preflight-v1")
                    || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || receipt.get("ready").and_then(Value::as_bool) != Some(true)
                    || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                    || receipt.get("projectTitle").and_then(Value::as_str) != Some(title)
                    || receipt.get("expectedRevision").and_then(Value::as_i64) != Some(revision)
                    || receipt.get("operationId").and_then(Value::as_str)
                        != request.get("operation_id").and_then(Value::as_str)
                    || fingerprint.len() != 64
                    || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    return Err("Le reçu du précontrôle ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
                }
                preflight_fingerprint = fingerprint.to_owned();
            }
            "audio.capcut-sync-apply" => {
                if preflight_fingerprint.len() != 64
                    || !preflight_fingerprint
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit())
                    || receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-capcut-voice-sync-result-v1")
                    || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || receipt.get("status").and_then(Value::as_str) != Some("completed")
                    || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                    || receipt.get("projectTitle").and_then(Value::as_str) != Some(title)
                    || receipt.get("expectedRevision").and_then(Value::as_i64) != Some(revision)
                    || receipt.get("operationId").and_then(Value::as_str)
                        != request.get("operation_id").and_then(Value::as_str)
                    || receipt.get("fingerprint").and_then(Value::as_str)
                        != Some(preflight_fingerprint.as_str())
                    || receipt.get("safeCopy").and_then(Value::as_bool) != Some(false)
                    || receipt.get("changedCurrentDraft").and_then(Value::as_bool) != Some(true)
                    || receipt
                        .get("preservedExistingTracks")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || receipt
                        .pointer("/timelineAudit/ok")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || receipt
                        .pointer("/timelineAudit/count")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        == 0
                {
                    return Err("Le reçu d’écriture n’atteste pas les pistes append-only et l’audit du brouillon courant.".to_owned());
                }
                let items = receipt
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .filter(|items| items.len() == 1)
                    .ok_or_else(|| {
                        "Le reçu doit contenir exactement le rapport de synchronisation.".to_owned()
                    })?;
                let item = &items[0];
                if item.get("kind").and_then(Value::as_str) != Some("report")
                    || item.get("mimeType").and_then(Value::as_str) != Some("application/json")
                    || item
                        .get("metadata")
                        .and_then(|metadata| metadata.get("operationId"))
                        .and_then(Value::as_str)
                        != request.get("operation_id").and_then(Value::as_str)
                    || item
                        .get("metadata")
                        .and_then(|metadata| metadata.get("draftId"))
                        .and_then(Value::as_str)
                        != Some(draft_id)
                {
                    return Err(
                        "L’artefact du reçu n’est pas le rapport attendu de ce brouillon."
                            .to_owned(),
                    );
                }
                let audio_artifact_id = request
                    .get("audio_artifact_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let report_artifact_id = request
                    .get("report_artifact_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let source_artifacts =
                    Database::open().and_then(|database| database.list_artifacts(&project_id))?;
                let source_request_id = source_artifacts.iter().find(|artifact| artifact.artifact_id == audio_artifact_id
                    && artifact.tool_id == "voice" && artifact.kind == "audio").and_then(|artifact| artifact.metadata.get("requestId")).and_then(Value::as_str)
                    .filter(|request_id| source_artifacts.iter().any(|artifact| artifact.artifact_id == report_artifact_id
                        && artifact.tool_id == "voice" && artifact.kind == "report"
                        && artifact.metadata.get("requestId").and_then(Value::as_str) == Some(*request_id)))
                    .ok_or_else(|| "Les artefacts Edge TTS source ne sont plus liés à une même génération du projet.".to_owned())?;
                if item.pointer("/metadata/requestId").and_then(Value::as_str)
                    != Some(source_request_id)
                {
                    return Err("Le rapport de synchronisation ne référence pas la génération Edge TTS sélectionnée.".to_owned());
                }
                let storage_ref = item
                    .get("storageRef")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let artifact_path = local_desktop_artifact_path(storage_ref)?;
                let local_app_data = crate::desktop_data::local_root_os()
                    .map(PathBuf::from)
                    .ok_or_else(|| {
                        "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport Desktop est indisponible."
                            .to_owned()
                    })?;
                let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()));
                let expected_path = local_app_data
                    .join("TrackContent")
                    .join("Desktop")
                    .join("artifacts")
                    .join("voice")
                    .join(&project_key[..24])
                    .join(format!(
                        "capcut-sync-{}",
                        request
                            .get("operation_id")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                    ))
                    .join("rapport.json");
                if artifact_path
                    != expected_path.canonicalize().map_err(|error| {
                        format!("Le dossier du rapport de synchronisation est absent : {error}")
                    })?
                {
                    return Err(
                        "Le rapport ne se trouve pas dans le dossier de résultats Desktop attendu."
                            .to_owned(),
                    );
                }
                let info = std::fs::symlink_metadata(&artifact_path)
                    .map_err(|error| format!("Lecture du rapport CapCut impossible : {error}"))?;
                if !info.is_file()
                    || info.file_type().is_symlink()
                    || info.len() == 0
                    || info.len() > VOICE_SYNC_REPORT_MAX_BYTES
                    || item.get("sizeBytes").and_then(Value::as_u64) != Some(info.len())
                {
                    return Err(
                        "Le rapport CapCut est absent, lié ou dépasse la limite de 8 Mio."
                            .to_owned(),
                    );
                }
                let bytes = read_local_file_limited(
                    &artifact_path,
                    VOICE_SYNC_REPORT_MAX_BYTES,
                    "rapport JSON de synchronisation voix CapCut",
                )?;
                let actual_sha256 = format!("{:x}", Sha256::digest(&bytes));
                if item
                    .get("sha256")
                    .and_then(Value::as_str)
                    .is_none_or(|expected| !expected.eq_ignore_ascii_case(&actual_sha256))
                {
                    return Err(
                        "L’empreinte du rapport de synchronisation ne correspond pas au reçu."
                            .to_owned(),
                    );
                }
                let report: Value = serde_json::from_slice(&bytes).map_err(|error| {
                    format!("Le rapport de synchronisation n’est pas un JSON valide : {error}")
                })?;
                if report.get("format").and_then(Value::as_str)
                    != Some("track-content-capcut-voice-sync-result-v1")
                    || report.get("operationId").and_then(Value::as_str)
                        != request.get("operation_id").and_then(Value::as_str)
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || report.get("draftId").and_then(Value::as_str) != Some(draft_id)
                    || report.get("fingerprint").and_then(Value::as_str)
                        != Some(preflight_fingerprint.as_str())
                    || report.get("safeCopy").and_then(Value::as_bool) != Some(false)
                    || report.get("changedCurrentDraft").and_then(Value::as_bool) != Some(true)
                    || report
                        .get("preservedExistingTracks")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || report.pointer("/timelineAudit/ok").and_then(Value::as_bool) != Some(true)
                {
                    return Err("Le contenu du rapport CapCut ne correspond pas au reçu de synchronisation.".to_owned());
                }
                let created = completed_at_ms.unwrap_or(created_at_ms);
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("voice-capcut-sync-{}", request.get("operation_id").and_then(Value::as_str).unwrap_or_default()),
                    project_id: project_id.clone(), tool_id: "voice".to_owned(), kind: "report".to_owned(),
                    name: item.get("name").and_then(Value::as_str).unwrap_or("Rapport de synchronisation voix CapCut").to_owned(),
                    mime_type: "application/json".to_owned(), storage_ref: artifact_path.to_string_lossy().into_owned(),
                    sha256: actual_sha256, prompt: None,
                    metadata: json!({"requestId": source_request_id,
                        "operationId": request.get("operation_id"), "draftId": draft_id, "sizeBytes": bytes.len()}),
                    created_at_ms: created, updated_at_ms: created,
                });
            }
            _ => unreachable!(),
        }
        Ok(())
    })();

    if let Err(error) = result {
        operation_status = "failed";
        operation_error = Some(error);
        artifacts.clear();
    }
    if status != "completed" {
        operation_status = "failed";
    }
    let draft_id = request
        .as_ref()
        .and_then(|request| request.get("draft_id"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let completed_receipt = receipt.clone().unwrap_or(Value::Null);
    let operation = OperationRecord {
        operation_id: format!("voice-capcut-sync-agent-{run_id}"),
        project_id: project_id.clone(),
        draft_id,
        tool_id: "voice".to_owned(),
        status: operation_status.to_owned(),
        settings: json!({"scriptId": script_id, "requestSha256": request_sha256, "preflightFingerprint": preflight_fingerprint}),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: completed_receipt,
        error: operation_error.clone(),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    let saved = Database::open().and_then(|mut database| {
        if artifacts.is_empty() {
            database.save_operation_record(&operation)?;
        } else {
            database.save_operation_and_artifacts(&operation, &artifacts)?;
        }
        Ok((
            database.list_operations(&project_id)?,
            database.list_artifacts(&project_id)?,
        ))
    });
    match saved {
        Ok((operations, registered_artifacts)) => Ok(VoiceResultIoOutput {
            operation,
            operations,
            artifacts: registered_artifacts,
            effect: VoiceResultUiEffect::Sync {
                receipt,
                request_path,
                request_sha256,
                preflight_fingerprint,
            },
        }),
        Err(error) => {
            let mut failed = operation;
            failed.status = "failed".to_owned();
            failed.error = Some(format!(
                "Résultat de synchronisation non inscrit dans SQLite : {error}"
            ));
            let fallback =
                Database::open().and_then(|mut database| database.save_operation_record(&failed));
            match fallback {
                Ok(()) => Err(format!(
                    "Le résultat de synchronisation n’a pas été inscrit dans SQLite : {error}"
                )),
                Err(fallback_error) => Err(format!(
                    "Le résultat de synchronisation n’a pas été inscrit dans SQLite : {error}; l’échec n’a pas pu être consigné non plus : {fallback_error}"
                )),
            }
        }
    }
}

fn process_voice_tts_run(
    run: &Value,
    draft_id: Option<String>,
) -> Result<VoiceResultIoOutput, String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let request_path = run
        .pointer("/inputs/requestPath")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let request_metadata = if request_path.is_empty() {
        None
    } else {
        local_voice_request_metadata(&request_path)
    };
    let expected_request_id = request_metadata
        .as_ref()
        .map(|metadata| metadata.request_id.as_str());
    let expected_purpose = request_metadata
        .as_ref()
        .map(|metadata| metadata.purpose.as_str())
        .unwrap_or("audition");
    let expected_approved_audition_id = request_metadata
        .as_ref()
        .and_then(|metadata| metadata.approved_audition_id.as_deref());
    let expected_request_sha256 = request_metadata
        .as_ref()
        .map(|metadata| metadata.request_sha256.as_str());
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let receipt = run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            entry
                .get("message")
                .and_then(Value::as_str)
                .and_then(|line| serde_json::from_str::<Value>(line).ok())
        });
    let mut receipt_error = None;
    let mut artifacts = Vec::new();
    let mut saved_partial_batch = false;
    let mut validated_tts_receipt = false;
    let mut operation_status = if status == "completed" {
        "completed"
    } else {
        "failed"
    };
    let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);

    if status == "completed" {
        match receipt.as_ref() {
            None => {
                operation_status = "failed";
                operation_error =
                    Some("La commande vocale s’est terminée sans reçu JSON.".to_owned());
            }
            Some(receipt) if script_id == "audio.tts-preflight" => {
                if !request_metadata.as_ref().is_some_and(|metadata| {
                    voice_tts_preflight_matches(receipt, metadata, &project_id)
                }) {
                    operation_status = "failed";
                    operation_error = Some("Le reçu Edge TTS ne correspond pas au projet, à la demande ou au précontrôle v1/v2.".to_owned());
                }
            }
            Some(receipt)
                if script_id == "audio.tts-generate"
                    && receipt.get("format").and_then(Value::as_str)
                        == Some("track-content-voice-tts-batch-result-v1") =>
            {
                let validated = request_metadata.as_ref().filter(|metadata| {
                    metadata.schema_version == 2
                        && metadata.purpose == "audition"
                        && metadata.project_id == project_id
                        && Some(metadata.request_id.as_str()) == expected_request_id
                }).ok_or_else(|| "Le reçu batch Edge TTS n’est lié à aucune demande v2 Desktop.".to_owned())
                .and_then(|metadata| {
                    let local_app_data = crate::desktop_data::local_root_os()
                        .map(PathBuf::from)
                        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le reçu TTS ne peut pas être vérifié.".to_owned())?;
                    let validated = voice_tts_batch_result_artifacts(
                        receipt, metadata, &local_app_data, created_at_ms,
                    )?;
                    if receipt.get("status").and_then(Value::as_str) == Some("partial") {
                        saved_partial_batch = true;
                        operation_status = "failed";
                        let completed = receipt.get("completedProfileCount").and_then(Value::as_u64).unwrap_or(0);
                        operation_error = Some(format!(
                            "Le batch a conservé {completed} audition(s) vérifiée(s); un profil a échoué et les profils suivants n’ont pas été lancés."
                        ));
                    }
                    Ok(validated)
                });
                match validated {
                    Ok(validated) => {
                        artifacts = validated;
                        validated_tts_receipt = true;
                    }
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(error);
                    }
                }
            }
            Some(receipt)
                if script_id == "audio.tts-generate"
                    && receipt.get("format").and_then(Value::as_str)
                        == Some("track-content-voice-tts-result-v1") =>
            {
                let validated = request_metadata
                    .as_ref()
                    .filter(|metadata| {
                        metadata.schema_version == 1
                            && metadata.project_id == project_id
                            && metadata.request_id == expected_request_id.unwrap_or_default()
                    })
                    .map(|metadata| {
                        let profile = metadata.profiles.first().ok_or_else(|| {
                            "La demande TTS vérifiée ne contient aucun profil.".to_owned()
                        })?;
                        let local_app_data = crate::desktop_data::local_root_os()
                            .map(PathBuf::from)
                            .ok_or_else(|| {
                                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le reçu TTS ne peut pas être vérifié."
                                    .to_owned()
                            })?;
                        voice_tts_result_artifacts(
                            receipt,
                            &metadata.project_id,
                            &metadata.request_id,
                            &metadata.request_sha256,
                            profile,
                            &metadata.voice,
                            &metadata.language,
                            &metadata.purpose,
                            metadata.approved_audition_id.as_deref(),
                            &local_app_data,
                            created_at_ms,
                        )
                    });
                match validated {
                    Some(Ok(validated)) => {
                        artifacts = validated;
                        validated_tts_receipt = true;
                    }
                    Some(Err(error)) => {
                        operation_status = "failed";
                        operation_error = Some(error);
                    }
                    None => {
                        operation_status = "failed";
                        operation_error = Some(
                            "Le reçu TTS individuel ne correspond à aucune demande v1 vérifiable."
                                .to_owned(),
                        );
                    }
                }
            }
            Some(receipt) => {
                let artifacts_json = receipt.get("artifacts").and_then(Value::as_array);
                if receipt.get("format").and_then(Value::as_str)
                    != Some("track-content-voice-tts-result-v1")
                    || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || receipt.get("status").and_then(Value::as_str) != Some("completed")
                    || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || receipt.get("requestId").and_then(Value::as_str)
                        != expected_request_id.as_deref()
                    || receipt.get("requestSha256").and_then(Value::as_str)
                        != expected_request_sha256
                    || receipt.get("purpose").and_then(Value::as_str) != Some(expected_purpose)
                    || receipt
                        .get("approvedAuditionRequestId")
                        .and_then(Value::as_str)
                        != expected_approved_audition_id
                    || artifacts_json.is_none_or(|items| items.len() != 3)
                {
                    operation_status = "failed";
                    operation_error = Some(
                        "Le reçu de narration ne correspond pas au projet ou au schéma v1."
                            .to_owned(),
                    );
                } else if let Some(items) = artifacts_json {
                    let request_id = expected_request_id.as_deref().unwrap_or_default();
                    let project_key = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
                    let expected_dir = crate::desktop_data::local_root_os()
                        .map(PathBuf::from)
                        .map(|root| {
                            root.join("TrackContent")
                                .join("Desktop")
                                .join("artifacts")
                                .join("voice")
                                .join(&project_key[..24])
                                .join(format!("tts-{request_id}"))
                        })
                        .and_then(|path| path.canonicalize().ok());
                    if expected_dir.is_none() {
                        operation_status = "failed";
                        operation_error = Some("Le dossier de résultats Edge TTS est absent de la bibliothèque Desktop attendue.".to_owned());
                    }
                    let mut registered_kinds = BTreeSet::new();
                    for (index, item) in items.iter().enumerate() {
                        if operation_status == "failed" {
                            break;
                        }
                        let storage_ref = item
                            .get("storageRef")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let artifact_path = match local_desktop_artifact_path(storage_ref) {
                            Ok(path) => path,
                            Err(error) => {
                                receipt_error = Some(error);
                                break;
                            }
                        };
                        let kind = item.get("kind").and_then(Value::as_str).unwrap_or_default();
                        let expected_name = match kind {
                            "audio" => "narration.mp3",
                            "subtitle" => "narration-mot-par-mot.srt",
                            "report" => "rapport.json",
                            _ => "",
                        };
                        if expected_name.is_empty()
                            || artifact_path.parent() != expected_dir.as_deref()
                            || artifact_path.file_name().and_then(|name| name.to_str())
                                != Some(expected_name)
                            || !registered_kinds.insert(kind.to_owned())
                        {
                            receipt_error = Some(format!(
                                "La sortie vocale {} ne correspond pas au dossier ou au nom attendu.",
                                index + 1
                            ));
                            break;
                        }
                        let max_bytes = match kind {
                            "audio" => VOICE_TTS_AUDIO_MAX_BYTES,
                            "subtitle" => VOICE_TTS_SUBTITLE_MAX_BYTES,
                            "report" => VOICE_TTS_REPORT_MAX_BYTES,
                            _ => {
                                receipt_error = Some(format!(
                                    "Type de sortie voix inconnu pour l’artefact {}.",
                                    index + 1
                                ));
                                break;
                            }
                        };
                        let (actual_sha, size_bytes) = match hash_local_file_limited(
                            &artifact_path,
                            max_bytes,
                            "sortie Edge TTS",
                        ) {
                            Ok(result) => result,
                            Err(error) => {
                                receipt_error = Some(format!(
                                    "Impossible de vérifier {} : {error}",
                                    artifact_path.display()
                                ));
                                break;
                            }
                        };
                        let expected_sha = item
                            .get("sha256")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        if expected_sha.len() != 64
                            || !actual_sha.eq_ignore_ascii_case(expected_sha)
                            || item.get("sizeBytes").and_then(Value::as_u64) != Some(size_bytes)
                        {
                            receipt_error = Some(format!(
                                "La taille ou l’empreinte SHA-256 de la sortie vocale {} ne correspond pas au reçu.",
                                index + 1
                            ));
                            break;
                        }
                        let mut metadata = item
                            .get("metadata")
                            .and_then(Value::as_object)
                            .cloned()
                            .unwrap_or_default();
                        metadata.insert("requestId".to_owned(), json!(request_id));
                        metadata.insert("sizeBytes".to_owned(), json!(size_bytes));
                        artifacts.push(ArtifactRecord {
                            artifact_id: format!(
                                "voice-tts-{}-{index}",
                                receipt
                                    .get("requestId")
                                    .and_then(Value::as_str)
                                    .unwrap_or(run_id)
                            ),
                            project_id: project_id.clone(),
                            tool_id: "voice".to_owned(),
                            kind: kind.to_owned(),
                            name: item
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("Résultat voix")
                                .to_owned(),
                            mime_type: item
                                .get("mimeType")
                                .and_then(Value::as_str)
                                .unwrap_or("application/octet-stream")
                                .to_owned(),
                            storage_ref: artifact_path.to_string_lossy().into_owned(),
                            sha256: actual_sha,
                            prompt: None,
                            metadata: Value::Object(metadata),
                            created_at_ms,
                            updated_at_ms: created_at_ms,
                        });
                    }
                    if let Some(error) = receipt_error.take() {
                        artifacts.clear();
                        operation_status = "failed";
                        operation_error = Some(error);
                    }
                    if operation_status != "failed"
                        && registered_kinds
                            != BTreeSet::from([
                                "audio".to_owned(),
                                "subtitle".to_owned(),
                                "report".to_owned(),
                            ])
                    {
                        artifacts.clear();
                        operation_status = "failed";
                        operation_error = Some("Le reçu Edge TTS ne contient pas exactement un MP3, un SRT et un rapport.".to_owned());
                    }
                }
            }
        }
    }

    let outputs = receipt.clone().unwrap_or(Value::Null);
    let operation = OperationRecord {
        operation_id: format!("voice-agent-{run_id}"),
        project_id: project_id.clone(),
        draft_id,
        tool_id: "voice".to_owned(),
        status: operation_status.to_owned(),
        settings: json!({"scriptId": script_id, "purpose": expected_purpose, "approvedAuditionRequestId": expected_approved_audition_id, "requestSha256": expected_request_sha256, "receiptValidated": validated_tts_receipt}),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs,
        error: operation_error.clone(),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    let saved = Database::open().and_then(|mut database| {
        let _ = database.ensure_project_record(&project_id);
        if artifacts.is_empty() {
            database.save_operation_record(&operation)?;
        } else {
            database.save_operation_and_artifacts(&operation, &artifacts)?;
        }
        Ok((
            database.list_operations(&project_id)?,
            database.list_artifacts(&project_id)?,
        ))
    });
    match saved {
        Ok((operations, registered_artifacts)) => Ok(VoiceResultIoOutput {
            operation,
            operations,
            artifacts: registered_artifacts,
            effect: VoiceResultUiEffect::Tts {
                receipt,
                purpose: expected_purpose.to_owned(),
                saved_partial_batch,
                request_id: request_metadata.map(|metadata| metadata.request_id),
            },
        }),
        Err(error) => {
            let mut failed = operation;
            failed.status = "failed".to_owned();
            failed.error = Some(format!("Résultat vocal non inscrit dans SQLite : {error}"));
            let fallback = Database::open().and_then(|mut database| {
                let _ = database.ensure_project_record(&failed.project_id);
                database.save_operation_record(&failed)
            });
            match fallback {
                Ok(()) => Err(format!(
                    "Le résultat n’a pas été inscrit dans SQLite : {error}"
                )),
                Err(fallback_error) => Err(format!(
                    "Le résultat n’a pas été inscrit dans SQLite : {error}; l’échec n’a pas pu être consigné non plus : {fallback_error}"
                )),
            }
        }
    }
}

fn execute_visual_variation_io_job(
    job: VisualVariationIoJob,
) -> Result<VisualVariationIoOutput, String> {
    match job {
        VisualVariationIoJob::ProcessRun { run, binding } => {
            process_visual_variation_run(&run, binding.as_ref())
                .map(VisualVariationIoOutput::RunStored)
        }
        VisualVariationIoJob::OpenArtifact { storage_ref } => {
            let path = local_desktop_artifact_path(&storage_ref)?;
            Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map_err(|error| format!("Impossible d’ouvrir l’artefact : {error}"))?;
            Ok(VisualVariationIoOutput::ArtifactOpened)
        }
    }
}

fn process_visual_variation_run(
    run: &Value,
    binding: Option<&VisualVariationProjectBinding>,
) -> Result<OperationRecord, String> {
    let registration = build_visual_variation_registration(run, binding);
    let (operation, artifacts) = match registration {
        Ok(registration) => registration,
        Err(reason) => {
            record_visual_variation_failure_worker(run, binding, &reason)?;
            return Err(reason);
        }
    };
    let saved = Database::open().and_then(|mut database| {
        if artifacts.is_empty() {
            database.save_operation_record(&operation)
        } else {
            database.save_operation_and_artifacts(&operation, &artifacts)
        }
    });
    match saved {
        Ok(()) => Ok(operation),
        Err(error) => {
            let reason = format!("Le résultat n’a pas pu être enregistré dans SQLite : {error}");
            record_visual_variation_failure_worker(run, binding, &reason)?;
            Err(reason)
        }
    }
}

fn record_visual_variation_failure_worker(
    run: &Value,
    binding: Option<&VisualVariationProjectBinding>,
    reason: &str,
) -> Result<(), String> {
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if project_id.is_empty() || project_id == "desktop-global" {
        return Ok(());
    }
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .unwrap_or("run-inconnu");
    let operation = OperationRecord {
        operation_id: format!("visual-variation-agent-{run_id}"),
        project_id: project_id.to_owned(),
        draft_id: binding.and_then(|project| project.draft_id.clone()),
        tool_id: "visual-variation".to_owned(),
        status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
            "cancelled"
        } else {
            "failed"
        }
        .to_owned(),
        settings: json!({"scriptId": run.get("scriptId")}),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: Value::Null,
        error: Some(reason.to_owned()),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    Database::open()
        .and_then(|mut database| database.save_operation_record(&operation))
        .map_err(|error| {
            format!("{reason} · et la consignation de cet échec a aussi échoué : {error}")
        })
}

fn build_visual_variation_registration(
    run: &Value,
    binding: Option<&VisualVariationProjectBinding>,
) -> Result<(OperationRecord, Vec<ArtifactRecord>), String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let receipt = run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            entry
                .get("message")
                .and_then(Value::as_str)
                .and_then(|line| serde_json::from_str::<Value>(line).ok())
        });

    if status != "completed" {
        return Err(run
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("L’action de variation visuelle s’est interrompue.")
            .to_owned());
    }
    let receipt = receipt
        .as_ref()
        .ok_or_else(|| "Le script s’est terminé sans reçu JSON consultable.".to_owned())?;
    let expected_project = run
        .pointer("/inputs/projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let expected_title = run
        .pointer("/inputs/projectTitle")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if project_id.is_empty()
        || expected_project != project_id
        || binding.is_none_or(|project| {
            project.draft_id.as_deref() != Some(draft_id)
                || project.title != expected_title
                || project.capcut_title.as_deref() != Some(expected_title)
        })
    {
        return Err(
            "Le reçu ne correspond pas au projectId, au draftId et aux titres Studio/CapCut liés."
                .to_owned(),
        );
    }

    match script_id {
        "capcut.visual-variation-watch-status"
        | "capcut.visual-variation-watch-start"
        | "capcut.visual-variation-watch-stop" => {
            let expected_action = match script_id {
                "capcut.visual-variation-watch-status" => "watch-status",
                "capcut.visual-variation-watch-start" => "watch-start",
                _ => "watch-stop",
            };
            if receipt.get("format").and_then(Value::as_str)
                != Some("track-content-visual-variation-watch-v1")
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || receipt.get("action").and_then(Value::as_str) != Some(expected_action)
                || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                || receipt.get("projectTitle").and_then(Value::as_str) != Some(expected_title)
                || receipt
                    .pointer("/service/running")
                    .and_then(Value::as_bool)
                    .is_none()
            {
                return Err("Le reçu du watcher ne correspond pas à l’action, au projet lié ou au schéma v1.".to_owned());
            }
            let watcher = receipt.get("watcher").filter(|value| !value.is_null());
            let watcher_binding_matches = watcher.is_some_and(|watcher| {
                watcher.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && watcher.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && watcher.get("projectTitle").and_then(Value::as_str) == Some(expected_title)
            });
            let actual_stale_binding = watcher.is_some() && !watcher_binding_matches;
            let watcher_status_known = watcher.is_none_or(|watcher| {
                watcher
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| {
                        matches!(
                            status,
                            "watching"
                                | "waiting-stability"
                                | "waiting-capcut-close"
                                | "waiting-resources"
                                | "processing"
                                | "stopping"
                                | "up-to-date"
                                | "needs-media-selection"
                                | "error"
                                | "stopped"
                        )
                    })
            });
            if watcher.is_some_and(|watcher| {
                watcher.get("projectId").and_then(Value::as_str) != Some(project_id)
            }) || !watcher_status_known
            {
                return Err("La configuration persistée du watcher cible un autre projet ou un état inconnu.".to_owned());
            }
            match script_id {
                "capcut.visual-variation-watch-status" => {
                    if receipt.get("watcherConfigured").and_then(Value::as_bool)
                        != Some(watcher.is_some())
                        || receipt.get("staleBinding").and_then(Value::as_bool)
                            != Some(actual_stale_binding)
                    {
                        return Err("Le statut du watcher n’annonce pas correctement l’absence de configuration ou une liaison obsolète.".to_owned());
                    }
                }
                "capcut.visual-variation-watch-start" => {
                    if watcher.is_none()
                        || !watcher_binding_matches
                        || watcher.is_some_and(|watcher| {
                            watcher.get("enabled").and_then(Value::as_bool) != Some(true)
                        })
                    {
                        return Err("Le démarrage n’a pas renvoyé une configuration active pour la liaison exacte.".to_owned());
                    }
                }
                "capcut.visual-variation-watch-stop" => {
                    if watcher.is_none()
                        || watcher.is_some_and(|watcher| {
                            watcher.get("enabled").and_then(Value::as_bool) != Some(false)
                        })
                        || receipt.get("stopRequested").and_then(Value::as_bool) != Some(true)
                    {
                        return Err("L’arrêt n’a pas renvoyé une configuration désactivée et un reçu de demande d’arrêt.".to_owned());
                    }
                }
                _ => unreachable!("les actions watcher sont filtrées avant ce bras"),
            }
            let created_at_ms = run
                .get("createdAt")
                .and_then(parse_run_timestamp_ms)
                .unwrap_or_default();
            return Ok((
                OperationRecord {
                    operation_id: format!("visual-variation-watcher-{run_id}"),
                    project_id: project_id.to_owned(),
                    draft_id: Some(draft_id.to_owned()),
                    tool_id: "visual-variation".to_owned(),
                    status: "completed".to_owned(),
                    settings: json!({"scriptId": script_id, "action": expected_action}),
                    inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
                    outputs: receipt.clone(),
                    error: None,
                    created_at_ms,
                    started_at_ms,
                    completed_at_ms,
                    duration_ms: started_at_ms
                        .zip(completed_at_ms)
                        .map(|(start, end)| (end - start).max(0)),
                },
                Vec::new(),
            ));
        }
        "capcut.visual-variation-inspect" => {
            if receipt.get("format").and_then(Value::as_str)
                != Some("track-content-visual-variation-inspect")
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                || receipt.pointer("/report/draftId").and_then(Value::as_str) != Some(draft_id)
                || receipt.pointer("/report/name").and_then(Value::as_str) != Some(expected_title)
            {
                return Err(
                    "Le reçu d’inspection ne correspond pas au brouillon actif ou au schéma v1."
                        .to_owned(),
                );
            }
        }
        "capcut.visual-variation-preflight" => {
            if receipt.get("format").and_then(Value::as_str)
                != Some("track-content-visual-variation-preflight")
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                || receipt.get("projectTitle").and_then(Value::as_str) != Some(expected_title)
            {
                return Err("Le reçu du précontrôle ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
            }
            if receipt.get("report").is_some_and(|report| {
                report.get("draftId").and_then(Value::as_str) != Some(draft_id)
            }) {
                return Err("Le précontrôle contient un rapport d’un autre brouillon.".to_owned());
            }
        }
        "capcut.visual-variation-mirror" | "capcut.visual-variation-render" => {
            if receipt.get("format").and_then(Value::as_str)
                != Some("track-content-visual-variation-result")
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
                let result = receipt
                    .get("result")
                    .ok_or_else(|| "Le rapport miroir est absent.".to_owned())?;
                let already_applied =
                    result.get("alreadyApplied").and_then(Value::as_bool) == Some(true);
                if result.get("safeAppend").and_then(Value::as_bool) != Some(true)
                    || result.pointer("/target/draftId").and_then(Value::as_str) != Some(draft_id)
                    || result.pointer("/target/name").and_then(Value::as_str)
                        != Some(expected_title)
                    || result.pointer("/audit/sameDraft").and_then(Value::as_bool) != Some(true)
                    || result
                        .pointer("/audit/existingTracksPreserved")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || result
                        .pointer("/audit/timelinesInSync")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || (!already_applied
                        && result
                            .pointer("/audit/appendedTrackVerified")
                            .and_then(Value::as_bool)
                            != Some(true))
                {
                    return Err("La piste miroir n’a pas passé l’audit du draft lié, des pistes existantes et des timelines synchronisées.".to_owned());
                }
            } else if receipt.get("action").and_then(Value::as_str) != Some("render") {
                return Err("Le reçu n’annonce pas l’action de rendu demandée.".to_owned());
            }
        }
        _ => {
            return Ok((
                OperationRecord {
                    operation_id: format!("visual-variation-agent-{run_id}"),
                    project_id: project_id.to_owned(),
                    draft_id: Some(draft_id.to_owned()),
                    tool_id: "visual-variation".to_owned(),
                    status: "failed".to_owned(),
                    settings: json!({"scriptId": script_id}),
                    inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
                    outputs: Value::Null,
                    error: Some("Commande de variation visuelle inconnue.".to_owned()),
                    created_at_ms: run
                        .get("createdAt")
                        .and_then(parse_run_timestamp_ms)
                        .unwrap_or_default(),
                    started_at_ms,
                    completed_at_ms,
                    duration_ms: started_at_ms
                        .zip(completed_at_ms)
                        .map(|(start, end)| (end - start).max(0)),
                },
                Vec::new(),
            ));
        }
    }

    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let artifacts_json = receipt
        .get("artifacts")
        .and_then(Value::as_array)
        .ok_or_else(|| "Le reçu ne déclare aucun artefact.".to_owned())?;
    if artifacts_json.is_empty() {
        return Err("Le reçu ne déclare aucun artefact.".to_owned());
    }
    if artifacts_json.len() > VISUAL_MAX_ARTIFACTS_PER_RUN {
        return Err(format!(
            "Le reçu déclare {} artefacts; la limite est de {VISUAL_MAX_ARTIFACTS_PER_RUN}.",
            artifacts_json.len()
        ));
    }
    let mut artifacts = Vec::with_capacity(artifacts_json.len());
    for (index, item) in artifacts_json.iter().enumerate() {
        let storage_ref = item
            .get("storageRef")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("L’artefact {} n’a pas de chemin Desktop.", index + 1))?;
        let path = local_desktop_artifact_path(storage_ref)?;
        let kind = item.get("kind").and_then(Value::as_str).unwrap_or("report");
        let (max_bytes, label) = match kind {
            "video" => (VISUAL_VIDEO_MAX_BYTES, "vidéo MP4 de variation"),
            "report" => (VISUAL_REPORT_MAX_BYTES, "rapport JSON de variation"),
            _ => return Err(format!("Type d’artefact inattendu dans le reçu : {kind}.")),
        };
        let (actual_sha, size_bytes) = hash_local_file_limited(&path, max_bytes, label)
            .map_err(|error| format!("Impossible de vérifier {} : {error}", path.display()))?;
        let expected_sha = item
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if expected_sha.len() != 64
            || !actual_sha.eq_ignore_ascii_case(expected_sha)
            || item.get("sizeBytes").and_then(Value::as_u64) != Some(size_bytes)
        {
            return Err(format!(
                "La taille ou l’empreinte SHA-256 de l’artefact {} ne correspond pas au reçu.",
                index + 1
            ));
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Résultat de variation")
            .to_owned();
        let kind = item
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("report")
            .to_owned();
        let mime_type = item
            .get("mimeType")
            .and_then(Value::as_str)
            .unwrap_or("application/json")
            .to_owned();
        artifacts.push(ArtifactRecord {
            artifact_id: format!("visual-variation-agent-{run_id}-{index}"),
            project_id: project_id.to_owned(),
            tool_id: "visual-variation".to_owned(),
            kind,
            name,
            mime_type,
            storage_ref: path.to_string_lossy().into_owned(),
            sha256: actual_sha,
            prompt: None,
            metadata: item
                .get("metadata")
                .cloned()
                .unwrap_or_else(|| json!({"agentRunId": run_id})),
            created_at_ms,
            updated_at_ms: created_at_ms,
        });
    }
    let receipt_status = if script_id == "capcut.visual-variation-preflight"
        && receipt.get("status").and_then(Value::as_str) == Some("blocked")
    {
        "blocked"
    } else {
        "completed"
    };
    let operation = OperationRecord {
        operation_id: format!("visual-variation-agent-{run_id}"),
        project_id: project_id.to_owned(),
        draft_id: Some(draft_id.to_owned()),
        tool_id: "visual-variation".to_owned(),
        status: receipt_status.to_owned(),
        settings: json!({
            "scriptId": script_id,
            "recipeId": run.pointer("/inputs/recipeId"),
            "targetAction": run.pointer("/inputs/targetAction"),
            "desiredHorizontal": run.pointer("/inputs/desiredHorizontal")
        }),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: receipt.clone(),
        error: None,
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    Ok((operation, artifacts))
}

fn visual_variation_input_fingerprint(value: &impl serde::Serialize) -> String {
    serde_json::to_vec(value)
        .map(|serialized| format!("{:x}", Sha256::digest(serialized)))
        .unwrap_or_default()
}

fn visual_variation_success_notice(
    script_id: &str,
    operation: &OperationRecord,
    project_id: &str,
) -> String {
    if script_id == "capcut.visual-variation-watch-start" {
        "Surveillance activée : configuration enregistrée et état visible dans ce module."
            .to_owned()
    } else if script_id == "capcut.visual-variation-watch-stop" {
        "Arrêt demandé; consulte l’état pour vérifier la fin de transaction ou l’arrêt du worker."
            .to_owned()
    } else if script_id == "capcut.visual-variation-watch-status" {
        "État du watcher actualisé depuis SQLite.".to_owned()
    } else if operation.status == "blocked" {
        "Précontrôle enregistré : une ou plusieurs gardes bloquent cette action.".to_owned()
    } else {
        format!("Résultat vérifié et enregistré dans le projet {project_id}.")
    }
}
