//! Voice TTS result ingestion: background hashing, SQLite receipts, and run polling.

use super::{
    Database, OperationRecord, PathBuf, TrackContentApp, Value,
    egui, json, local_voice_request_metadata, parse_run_timestamp_ms, saved_voice_auditions,
    voice_tts_batch_result_artifacts, voice_tts_preflight_matches, voice_tts_preflight_request_id,
    voice_tts_result_artifacts,
};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

const VOICE_PREFLIGHT_REGISTRATION_TIMEOUT: Duration = Duration::from_secs(60);
const VOICE_GENERATION_REGISTRATION_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone)]
struct VoiceResultIoContext {
    id: u64,
    project_id: String,
    project_generation: u64,
    script_id: String,
    request_path: String,
    request_sha256: String,
    started_at: Instant,
}

#[derive(Clone)]
struct VoiceResultIoPending {
    context: VoiceResultIoContext,
    run: Value,
    draft_id: Option<String>,
}

struct VoiceResultIoRequest(VoiceResultIoPending);

struct VoiceResultIoReply {
    context: VoiceResultIoContext,
    result: Result<VoiceResultIoOutput, String>,
}

struct VoiceResultIoOutput {
    operation: OperationRecord,
    operations: Vec<OperationRecord>,
    effect: VoiceResultUiEffect,
}

enum VoiceResultUiEffect {
    Tts {
        receipt: Option<Value>,
        purpose: String,
        request_id: Option<String>,
    },
}

/// Background registration for completed TTS runs used by Montage vidéo.
pub(super) struct VoiceTtsResultIoState {
    worker_tx: Option<Sender<VoiceResultIoRequest>>,
    worker_rx: Option<Receiver<VoiceResultIoReply>>,
    pending: HashMap<u64, VoiceResultIoPending>,
    seen_runs: HashSet<(String, String)>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    ui_context: Option<egui::Context>,
}

impl Default for VoiceTtsResultIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            pending: HashMap::new(),
            seen_runs: HashSet::new(),
            active_project_id: String::new(),
            project_generation: 0,
            next_id: 0,
            ui_context: None,
        }
    }
}

impl TrackContentApp {
    fn ensure_voice_result_worker(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if self.voice.tts_result_io.worker_tx.is_some()
            && self.voice.tts_result_io.worker_rx.is_some()
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<VoiceResultIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<VoiceResultIoReply>();
        let worker_ctx = ctx.clone();
        std::thread::Builder::new()
            .name("voice-tts-result-registration".to_owned())
            .spawn(move || {
                while let Ok(VoiceResultIoRequest(pending)) = request_rx.recv() {
                    let context = pending.context.clone();
                    let result = process_voice_tts_run(&pending.run, pending.draft_id);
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
                format!("Impossible de démarrer l’inscription des résultats TTS : {error}")
            })?;
        self.voice.tts_result_io.worker_tx = Some(request_tx);
        self.voice.tts_result_io.worker_rx = Some(reply_rx);
        Ok(())
    }

    fn sync_voice_result_project(&mut self) {
        if self.voice.tts_result_io.active_project_id != self.shell.project_id {
            self.voice.tts_result_io.active_project_id = self.shell.project_id.clone();
            self.voice.tts_result_io.project_generation = self
                .voice
                .tts_result_io
                .project_generation
                .wrapping_add(1)
                .max(1);
        }
    }

    fn enqueue_voice_result_io(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(script_id, "audio.tts-preflight" | "audio.tts-generate")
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
        let run_key = (project_id.clone(), run_id.clone());
        if self.voice.tts_result_io.seen_runs.contains(&run_key) {
            return;
        }
        self.sync_voice_result_project();
        let draft_id = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .and_then(|project| project.draft_id.clone());
        let context = {
            let io = &mut self.voice.tts_result_io;
            io.next_id = io.next_id.wrapping_add(1).max(1);
            VoiceResultIoContext {
                id: io.next_id,
                project_id: project_id.clone(),
                project_generation: if io.active_project_id == project_id {
                    io.project_generation
                } else {
                    0
                },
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
                started_at: Instant::now(),
            }
        };
        let pending = VoiceResultIoPending {
            context: context.clone(),
            run: run.clone(),
            draft_id,
        };
        let ctx = self
            .voice
            .tts_result_io
            .ui_context
            .clone()
            .unwrap_or_default();
        if let Err(error) = self.ensure_voice_result_worker(&ctx) {
            if project_id == self.shell.project_id {
                self.voice.tts_error = Some(error);
            }
            return;
        }
        match self
            .voice
            .tts_result_io
            .worker_tx
            .as_ref()
            .map(|sender| sender.send(VoiceResultIoRequest(pending.clone())))
        {
            Some(Ok(())) => {
                self.voice.tts_result_io.pending.insert(context.id, pending);
                self.voice.tts_result_io.seen_runs.insert(run_key);
            }
            Some(Err(error)) => {
                if project_id == self.shell.project_id {
                    self.voice.tts_error = Some(format!(
                        "Le worker TTS est indisponible; le résultat n’a pas été inscrit : {error}"
                    ));
                }
            }
            None => {
                if project_id == self.shell.project_id {
                    self.voice.tts_error = Some(
                        "Le worker TTS est indisponible; le résultat n’a pas été inscrit."
                            .to_owned(),
                    );
                }
            }
        }
    }

    pub(super) fn poll_voice_result_io(&mut self, ctx: &egui::Context) {
        self.sync_voice_result_project();
        self.voice.tts_result_io.ui_context = Some(ctx.clone());
        let mut replies = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self.voice.tts_result_io.worker_rx.as_ref() {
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
        let registration_timed_out = self.voice.tts_result_io.pending.values().any(|pending| {
            let timeout = match pending.context.script_id.as_str() {
                "audio.tts-generate" => VOICE_GENERATION_REGISTRATION_TIMEOUT,
                _ => VOICE_PREFLIGHT_REGISTRATION_TIMEOUT,
            };
            pending.context.started_at.elapsed() >= timeout
        });
        if disconnected || registration_timed_out {
            self.voice.tts_result_io.worker_rx = None;
            self.voice.tts_result_io.worker_tx = None;
            for pending in self.voice.tts_result_io.pending.values() {
                let is_generation = pending.context.script_id == "audio.tts-generate";
                let error = if disconnected && is_generation {
                    "Le worker TTS s’est arrêté avant l’inscription durable du résultat. Vérifie le journal de cette exécution avant de relancer la synthèse, pour éviter un doublon.".to_owned()
                } else if disconnected {
                    "Le worker TTS s’est arrêté avant la validation du reçu. Relance « Tester la voix » pour refaire le précontrôle; aucune synthèse audio n’a été lancée.".to_owned()
                } else if pending.context.script_id == "audio.tts-generate" {
                    "Le délai d’inscription du résultat Edge TTS a expiré. Vérifie le journal de cette exécution avant de relancer la synthèse, pour éviter un doublon.".to_owned()
                } else {
                    "Le délai de validation du reçu Edge TTS a expiré. Relance « Tester la voix » pour refaire le précontrôle; aucune synthèse audio n’a été lancée.".to_owned()
                };
                replies.push(VoiceResultIoReply {
                    context: pending.context.clone(),
                    result: Err(error),
                });
            }
        }
        for reply in replies {
            if self
                .voice
                .tts_result_io
                .pending
                .remove(&reply.context.id)
                .is_none()
            {
                continue;
            }
            let project_id = reply.context.project_id.clone();
            let project_is_current = self.shell.project_id == project_id
                && self.voice.tts_result_io.active_project_id == project_id
                && self.voice.tts_result_io.project_generation == reply.context.project_generation;
            let request_is_current = project_is_current
                && self.voice.tts_request_path.as_ref().is_some_and(|path| {
                    path.to_string_lossy().as_ref() == reply.context.request_path.as_str()
                })
                && self.voice.tts_request_sha256 == reply.context.request_sha256;
            match reply.result {
                Ok(output) => {
                    if project_is_current {
                        self.shell.operations = output.operations;
                        if request_is_current {
                            self.voice.tts_error = output.operation.error.clone();
                            match output.effect {
                                VoiceResultUiEffect::Tts {
                                    receipt,
                                    purpose,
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
                                            }
                                        }
                                    } else if script_id == "audio.tts-generate"
                                        && output.operation.status == "completed"
                                    {
                                        self.voice.tts_request_stale = true;
                                        self.voice.tts_preflight = None;
                                        if purpose == "audition" {
                                            self.voice.tts_audition_history =
                                                saved_voice_auditions(&self.shell.operations);
                                            self.voice.tts_approved_signature = None;
                                            self.voice.tts_approved_audition_request_id = None;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Err(error) => {
                    if request_is_current {
                        self.voice.tts_error = Some(error);
                    }
                }
            }
        }
        if self
            .voice
            .tts_result_io
            .pending
            .values()
            .any(|pending| pending.context.project_id == self.shell.project_id)
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub(super) fn process_voice_tts_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(script_id, "audio.tts-preflight" | "audio.tts-generate") {
            let project_id = run
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let request_path = run.pointer("/inputs/requestPath").and_then(Value::as_str);
            let request_sha256 = run.pointer("/inputs/requestSha256").and_then(Value::as_str);
            let editor = &mut self.workspaces.editing_studio_ui;
            let active_script_id = match &editor.audio_tts_status {
                super::app_state::AudioTtsStatus::Preflight => Some("audio.tts-preflight"),
                super::app_state::AudioTtsStatus::Generating => Some("audio.tts-generate"),
                _ => None,
            };
            let matches_current_request = project_id == editor.audio_tts_project_id.as_str()
                && request_path == editor.audio_tts_request_path.as_deref()
                && request_sha256 == Some(editor.audio_tts_request_sha256.as_str())
                && active_script_id == Some(script_id);
            let incoming_run_id = run.get("runId").and_then(Value::as_str);
            let previous_is_terminal = editor.audio_tts_run.as_ref().is_some_and(|previous| {
                previous.get("runId").and_then(Value::as_str) == incoming_run_id
                    && previous
                        .get("status")
                        .and_then(Value::as_str)
                        .is_some_and(|status| !matches!(status, "queued" | "running"))
            });
            if matches_current_request && !previous_is_terminal {
                editor.audio_tts_run = Some(run.clone());
            }
        }
        self.enqueue_voice_result_io(run);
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
    let mut artifacts = Vec::new();
    let mut validated_tts_receipt = false;
    let run_succeeded = matches!(status, "completed" | "succeeded");
    let run_cancelled = status == "cancelled";
    let mut operation_status = if run_succeeded {
        "completed"
    } else if run_cancelled {
        "cancelled"
    } else {
        "failed"
    };
    let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
    if !run_succeeded && !run_cancelled && operation_error.is_none() {
        operation_error = Some(format!(
            "Le run vocal s’est terminé avec le statut « {status} » sans détail d’erreur."
        ));
    }

    if run_succeeded {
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
                    operation_error = Some(
                        "Le reçu Edge TTS ne correspond pas au projet ou à la demande v1."
                            .to_owned(),
                    );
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
                        metadata.project_id == project_id
                            && metadata.request_id == expected_request_id.unwrap_or_default()
                    })
                    .map(|metadata| {
                        let profile = &metadata.profile;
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
                            metadata.candidate_mode,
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
            Some(receipt)
                if script_id == "audio.tts-generate"
                    && receipt.get("format").and_then(Value::as_str)
                        == Some("track-content-voice-tts-batch-result-v1") =>
            {
                let validated = request_metadata
                    .as_ref()
                    .filter(|metadata| {
                        metadata.batch
                            && metadata.purpose == "audition"
                            && metadata.project_id == project_id
                            && metadata.request_id == expected_request_id.unwrap_or_default()
                    })
                    .map(|metadata| {
                        let local_app_data = crate::desktop_data::local_root_os()
                            .map(PathBuf::from)
                            .ok_or_else(|| {
                                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les reçus du lot ne peuvent pas être vérifiés."
                                    .to_owned()
                            })?;
                        voice_tts_batch_result_artifacts(
                            receipt,
                            metadata,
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
                            "Le reçu groupé ne correspond à aucune demande v2 vérifiable."
                                .to_owned(),
                        );
                    }
                }
            }
            Some(_) => {
                operation_status = "failed";
                operation_error = Some(
                    "Le reçu Edge TTS ne correspond pas à une demande individuelle v1 vérifiable."
                        .to_owned(),
                );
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
        database.list_operations(&project_id)
    });
    match saved {
        Ok(operations) => Ok(VoiceResultIoOutput {
            operation,
            operations,
            effect: VoiceResultUiEffect::Tts {
                receipt,
                purpose: expected_purpose.to_owned(),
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
