//! Desktop editor, preflight and result handling for Quiz video.
//!
//! Draft state remains attached to TrackContentApp; render commands still use the registered worker contract.

use super::{Screen, TrackContentApp, parse_run_timestamp_ms};
use crate::storage::{Database, OperationRecord};
use eframe::egui;
use serde_json::{Value, json};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuizVideoIoKind {
    LoadDraft,
    SaveDraft,
    SaveOutputs,
    RegisterRender,
}

#[derive(Clone)]
struct QuizVideoIoContext {
    id: u64,
    kind: QuizVideoIoKind,
    project_id: String,
    active_project_id: String,
    project_generation: u64,
    draft_revision: u64,
}

enum QuizVideoIoJob {
    LoadDraft,
    SaveDraft {
        serialized: String,
    },
    SaveOutputs {
        draft: crate::quiz_video::Draft,
    },
    RegisterRender {
        run_id: String,
        receipt: Option<Value>,
        started_at_ms: Option<i64>,
        completed_at_ms: Option<i64>,
        failure_reason: String,
        failure_operation: Option<OperationRecord>,
    },
}

enum QuizVideoIoOutput {
    DraftLoaded {
        draft: crate::quiz_video::Draft,
        artifacts: Vec<crate::storage::ArtifactRecord>,
    },
    DraftSaved,
    OutputsSaved {
        saved: crate::quiz_video::SavedOutputs,
        refreshed: Result<(Vec<OperationRecord>, Vec<crate::storage::ArtifactRecord>), String>,
    },
    RenderRegistered {
        refreshed: Result<(Vec<OperationRecord>, Vec<crate::storage::ArtifactRecord>), String>,
    },
    RenderRejected {
        reason: String,
        failure_recorded: bool,
        failure_record_error: Option<String>,
        operations: Option<Result<Vec<OperationRecord>, String>>,
    },
}

struct QuizVideoIoRequest {
    context: QuizVideoIoContext,
    job: QuizVideoIoJob,
    repaint: Option<egui::Context>,
}

struct QuizVideoIoReply {
    context: QuizVideoIoContext,
    result: Result<QuizVideoIoOutput, String>,
}

pub(super) struct QuizVideoIoState {
    worker_tx: Option<Sender<QuizVideoIoRequest>>,
    worker_rx: Option<Receiver<QuizVideoIoReply>>,
    repaint: Option<egui::Context>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    load_in_flight: Option<QuizVideoIoContext>,
    load_failed_project_id: Option<String>,
    draft_revision: u64,
    draft_persisted_revision: u64,
    draft_save_in_flight: Option<QuizVideoIoContext>,
    draft_save_pending: Option<(String, u64, String)>,
    outputs_in_flight: Option<QuizVideoIoContext>,
    render_in_flight: Option<(QuizVideoIoContext, Value, bool)>,
    render_retry_run: Option<(String, Value)>,
}

impl Default for QuizVideoIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            repaint: None,
            active_project_id: String::new(),
            project_generation: 0,
            next_id: 0,
            load_in_flight: None,
            load_failed_project_id: None,
            draft_revision: 0,
            draft_persisted_revision: 0,
            draft_save_in_flight: None,
            draft_save_pending: None,
            outputs_in_flight: None,
            render_in_flight: None,
            render_retry_run: None,
        }
    }
}

fn execute_quiz_video_io(
    context: &QuizVideoIoContext,
    job: QuizVideoIoJob,
) -> Result<QuizVideoIoOutput, String> {
    match job {
        QuizVideoIoJob::LoadDraft => {
            let database = Database::open()?;
            let draft =
                match database.setting_text(&format!("quiz-video-draft:{}", context.project_id))? {
                    Some(serialized) => serde_json::from_str::<crate::quiz_video::Draft>(
                        &serialized,
                    )
                    .map_err(|error| format!("Le brouillon Quiz vidéo est illisible : {error}"))?,
                    None => crate::quiz_video::Draft::default(),
                };
            let artifacts = database
                .list_artifacts(&context.project_id)?
                .into_iter()
                .filter(|artifact| artifact.tool_id == "quiz-video")
                .collect();
            Ok(QuizVideoIoOutput::DraftLoaded { draft, artifacts })
        }
        QuizVideoIoJob::SaveDraft { serialized } => {
            Database::open()?.set_setting_text(
                &format!("quiz-video-draft:{}", context.project_id),
                &serialized,
            )?;
            Ok(QuizVideoIoOutput::DraftSaved)
        }
        QuizVideoIoJob::SaveOutputs { draft } => {
            let saved = crate::quiz_video::save_outputs(&context.project_id, &draft)?;
            let refreshed = Database::open().and_then(|database| {
                Ok((
                    database.list_operations(&context.project_id)?,
                    database.list_artifacts(&context.project_id)?,
                ))
            });
            Ok(QuizVideoIoOutput::OutputsSaved { saved, refreshed })
        }
        QuizVideoIoJob::RegisterRender {
            run_id,
            receipt,
            started_at_ms,
            completed_at_ms,
            failure_reason,
            failure_operation,
        } => match receipt {
            Some(receipt) => match crate::quiz_video::save_rendered_artifact(
                &context.project_id,
                &run_id,
                &receipt,
                started_at_ms,
                completed_at_ms,
            ) {
                Ok(()) => {
                    let refreshed = Database::open().and_then(|database| {
                        Ok((
                            database.list_operations(&context.project_id)?,
                            database.list_artifacts(&context.project_id)?,
                        ))
                    });
                    Ok(QuizVideoIoOutput::RenderRegistered { refreshed })
                }
                Err(reason) => {
                    let record_result = failure_operation
                        .map(|mut operation| {
                            operation.error = Some(reason.clone());
                            Database::open()
                                .and_then(|mut database| database.save_operation_record(&operation))
                        })
                        .unwrap_or_else(|| {
                            Err("Le projet actif ne permet pas de consigner cet échec.".to_owned())
                        });
                    let failure_record_error = record_result.as_ref().err().cloned();
                    let failure_recorded = record_result.is_ok();
                    let operations = failure_recorded.then(|| {
                        Database::open()
                            .and_then(|database| database.list_operations(&context.project_id))
                    });
                    Ok(QuizVideoIoOutput::RenderRejected {
                        reason,
                        failure_recorded,
                        failure_record_error,
                        operations,
                    })
                }
            },
            None => {
                let record_result = failure_operation
                    .map(|mut operation| {
                        operation.error = Some(failure_reason.clone());
                        Database::open()
                            .and_then(|mut database| database.save_operation_record(&operation))
                    })
                    .unwrap_or_else(|| {
                        Err("Le projet actif ne permet pas de consigner cet échec.".to_owned())
                    });
                let failure_record_error = record_result.as_ref().err().cloned();
                let failure_recorded = record_result.is_ok();
                let operations = failure_recorded.then(|| {
                    Database::open()
                        .and_then(|database| database.list_operations(&context.project_id))
                });
                Ok(QuizVideoIoOutput::RenderRejected {
                    reason: failure_reason,
                    failure_recorded,
                    failure_record_error,
                    operations,
                })
            }
        },
    }
}

impl TrackContentApp {
    fn ensure_quiz_video_worker(&mut self) -> Result<(), String> {
        if self
            .quiz_video
            .io
            .as_ref()
            .is_some_and(|io| io.worker_tx.is_some() && io.worker_rx.is_some())
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<QuizVideoIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<QuizVideoIoReply>();
        std::thread::Builder::new()
            .name("quiz-video-persistence".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let context = request.context;
                    let result = execute_quiz_video_io(&context, request.job);
                    let repaint = request.repaint;
                    if reply_tx.send(QuizVideoIoReply { context, result }).is_err() {
                        break;
                    }
                    if let Some(repaint) = repaint {
                        repaint.request_repaint();
                    }
                }
            })
            .map_err(|error| {
                format!("Impossible de démarrer le worker de persistance Quiz vidéo : {error}")
            })?;
        let io = self
            .quiz_video
            .io
            .get_or_insert_with(QuizVideoIoState::default);
        io.worker_tx = Some(request_tx);
        io.worker_rx = Some(reply_rx);
        Ok(())
    }

    fn set_quiz_video_active_context(&mut self, repaint: Option<egui::Context>) {
        let active_project_id = self.shell.project_id.clone();
        let io = self
            .quiz_video
            .io
            .get_or_insert_with(QuizVideoIoState::default);
        if io.active_project_id != active_project_id {
            io.active_project_id = active_project_id;
            io.project_generation = io.project_generation.wrapping_add(1);
            io.load_failed_project_id = None;
            // A read for the previous project must not block loading the new one.
            // Its reply is discarded by its generation and request id.
            io.load_in_flight = None;
        }
        if repaint.is_some() {
            io.repaint = repaint;
        }
    }

    fn enqueue_quiz_video_io(
        &mut self,
        kind: QuizVideoIoKind,
        project_id: String,
        draft_revision: u64,
        job: QuizVideoIoJob,
    ) -> Result<QuizVideoIoContext, String> {
        self.ensure_quiz_video_worker()?;
        self.set_quiz_video_active_context(None);
        let io = self
            .quiz_video
            .io
            .get_or_insert_with(QuizVideoIoState::default);
        let context = QuizVideoIoContext {
            id: io.next_id,
            kind,
            project_id,
            active_project_id: io.active_project_id.clone(),
            project_generation: io.project_generation,
            draft_revision,
        };
        io.next_id = io.next_id.wrapping_add(1).max(1);
        let request = QuizVideoIoRequest {
            context: context.clone(),
            job,
            repaint: io.repaint.clone(),
        };
        let sender = io.worker_tx.as_ref().cloned().ok_or_else(|| {
            "Le worker de persistance Quiz vidéo n’est pas disponible.".to_owned()
        })?;
        sender.send(request).map_err(|_| {
            "Le worker de persistance Quiz vidéo s’est arrêté avant la demande.".to_owned()
        })?;
        Ok(context)
    }

    fn persist_quiz_video_draft(&mut self) {
        let project_id = self.quiz_video.loaded_project_id.clone();
        if project_id.trim().is_empty() || project_id != self.shell.project_id {
            return;
        }
        let serialized = match serde_json::to_string(&self.quiz_video.draft) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.quiz_video.error = Some(format!(
                    "Sérialisation du brouillon Quiz vidéo impossible : {error}"
                ));
                return;
            }
        };
        let io = self
            .quiz_video
            .io
            .get_or_insert_with(QuizVideoIoState::default);
        io.draft_revision = io.draft_revision.wrapping_add(1).max(1);
        io.draft_save_pending = Some((project_id, io.draft_revision, serialized));
        self.quiz_video.error = None;
        self.flush_quiz_video_draft_save();
    }

    fn flush_quiz_video_draft_save(&mut self) {
        let pending = {
            let io = self
                .quiz_video
                .io
                .get_or_insert_with(QuizVideoIoState::default);
            if io.draft_save_in_flight.is_some() {
                None
            } else {
                io.draft_save_pending.take()
            }
        };
        let Some((project_id, revision, serialized)) = pending else {
            return;
        };
        match self.enqueue_quiz_video_io(
            QuizVideoIoKind::SaveDraft,
            project_id.clone(),
            revision,
            QuizVideoIoJob::SaveDraft {
                serialized: serialized.clone(),
            },
        ) {
            Ok(context) => {
                self.quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default)
                    .draft_save_in_flight = Some(context);
            }
            Err(error) => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                io.draft_save_pending = Some((project_id, revision, serialized));
                self.quiz_video.error = Some(error);
            }
        }
    }

    fn retry_quiz_video_draft_save(&mut self) {
        let project_id = self.quiz_video.loaded_project_id.clone();
        if project_id.trim().is_empty() {
            return;
        }
        let revision = self
            .quiz_video
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        if let Ok(serialized) = serde_json::to_string(&self.quiz_video.draft) {
            let io = self
                .quiz_video
                .io
                .get_or_insert_with(QuizVideoIoState::default);
            io.draft_save_pending = Some((project_id, revision, serialized));
            self.quiz_video.error = None;
            self.flush_quiz_video_draft_save();
        }
    }

    pub(super) fn sync_quiz_video_render_inputs(&mut self) {
        let project_id = self.shell.project_id.clone();
        let request = crate::quiz_video::renderer_request(&project_id, &self.quiz_video.draft);
        self.scripts
            .inputs
            .insert("projectId".to_owned(), project_id);
        self.scripts
            .inputs
            .insert("draftJson".to_owned(), request.to_string());
    }

    fn build_quiz_video_failure_operation(
        &self,
        run: &Value,
        reason: &str,
    ) -> Option<OperationRecord> {
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            return None;
        }
        let created_at = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or("run-inconnu");
        let quality = run
            .pointer("/inputs/quality")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        Some(OperationRecord {
            operation_id: format!("quiz-video-agent-{run_id}"),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "quiz-video".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({ "quality": quality }),
            inputs: json!({ "agentRunId": run_id, "draft": run.pointer("/inputs/draftJson") }),
            outputs: json!({}),
            error: Some(reason.to_owned()),
            created_at_ms: created_at,
            started_at_ms: started_at,
            completed_at_ms: completed_at,
            duration_ms: started_at
                .zip(completed_at)
                .map(|(start, end)| (end - start).max(0)),
        })
    }

    fn enqueue_quiz_video_render_registration(&mut self, run: Value, retry: bool) {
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
        if run_id.is_empty() || project_id.is_empty() || project_id == "desktop-global" {
            self.quiz_video.error = Some(
                "Le rendu Quiz vidéo ne contient pas un projectId et un runId valides.".to_owned(),
            );
            return;
        }
        if self.quiz_video.registered_run_id == run_id {
            return;
        }
        if let Some(io) = self.quiz_video.io.as_ref() {
            if io
                .render_in_flight
                .as_ref()
                .is_some_and(|(_, pending_run, _)| {
                    pending_run.get("runId").and_then(Value::as_str) == Some(run_id.as_str())
                })
            {
                return;
            }
            if io.render_in_flight.is_some() {
                return;
            }
            if !retry
                && io
                    .render_retry_run
                    .as_ref()
                    .is_some_and(|(pending_project, pending_run)| {
                        pending_project == &project_id
                            && pending_run.get("runId").and_then(Value::as_str)
                                == Some(run_id.as_str())
                    })
            {
                return;
            }
        }

        let completed = run.get("status").and_then(Value::as_str) == Some("completed");
        let receipt = if completed {
            run.get("logs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find_map(|entry| {
                    if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
                        return None;
                    }
                    let parsed: Value =
                        serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
                    (parsed.get("format").and_then(Value::as_str)
                        == Some("track-content-quiz-video-render"))
                    .then_some(parsed)
                })
        } else {
            None
        };
        let retryable_receipt = receipt.is_some();
        let failure_reason = if completed && receipt.is_some() {
            "Le reçu du rendu n’a pas pu être inscrit.".to_owned()
        } else if completed {
            "Le rendu est terminé, mais le moteur n’a pas fourni de reçu MP4 vérifiable.".to_owned()
        } else {
            run.get("error")
                .and_then(Value::as_str)
                .unwrap_or("Le rendu Quiz vidéo ne s’est pas terminé.")
                .to_owned()
        };
        let operation = self.build_quiz_video_failure_operation(&run, &failure_reason);
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let revision = self
            .quiz_video
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        match self.enqueue_quiz_video_io(
            QuizVideoIoKind::RegisterRender,
            project_id.clone(),
            revision,
            QuizVideoIoJob::RegisterRender {
                run_id: run_id.clone(),
                receipt,
                started_at_ms,
                completed_at_ms,
                failure_reason,
                failure_operation: operation,
            },
        ) {
            Ok(context) => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                io.render_in_flight = Some((context, run.clone(), retryable_receipt));
                io.render_retry_run = Some((project_id, run.clone()));
                self.quiz_video.render_loaded_run_id = run_id;
                self.quiz_video.notice =
                    Some("Enregistrement du résultat Quiz vidéo en arrière-plan…".to_owned());
            }
            Err(error) => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                io.render_retry_run = Some((project_id, run));
                self.quiz_video.error = Some(error);
            }
        }
    }

    fn ensure_quiz_video_render_result_loaded(&mut self) {
        let Some(run) = self.scripts.run.clone() else {
            return;
        };
        if run.get("scriptId").and_then(Value::as_str) != Some("quiz-video.render") {
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty()
            || run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        {
            return;
        }
        if self.quiz_video.render_loaded_run_id == run_id {
            return;
        }
        self.enqueue_quiz_video_render_registration(run, false);
    }

    fn retry_quiz_video_draft_load(&mut self) {
        if let Some(io) = self.quiz_video.io.as_mut() {
            io.load_failed_project_id = None;
        }
        self.quiz_video.error = None;
        self.ensure_quiz_video_draft_loaded();
    }

    fn retry_quiz_video_render_registration(&mut self) {
        let run = self
            .quiz_video
            .io
            .as_ref()
            .and_then(|io| io.render_retry_run.as_ref())
            .filter(|(project_id, _)| project_id == &self.shell.project_id)
            .map(|(_, run)| run.clone());
        if let Some(run) = run {
            self.enqueue_quiz_video_render_registration(run, true);
        }
    }

    fn save_quiz_video_outputs(&mut self) {
        if self
            .quiz_video
            .io
            .as_ref()
            .is_some_and(|io| io.outputs_in_flight.is_some())
        {
            return;
        }
        let project_id = self.shell.project_id.clone();
        let draft = self.quiz_video.draft.clone();
        let revision = self
            .quiz_video
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        match self.enqueue_quiz_video_io(
            QuizVideoIoKind::SaveOutputs,
            project_id,
            revision,
            QuizVideoIoJob::SaveOutputs { draft },
        ) {
            Ok(context) => {
                self.quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default)
                    .outputs_in_flight = Some(context);
                self.quiz_video.error = None;
                self.quiz_video.notice =
                    Some("Enregistrement du manifeste et du prompt en arrière-plan…".to_owned());
            }
            Err(error) => self.quiz_video.error = Some(error),
        }
    }

    fn poll_quiz_video_io(&mut self, ctx: &egui::Context) {
        self.set_quiz_video_active_context(Some(ctx.clone()));
        let mut replies = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self
            .quiz_video
            .io
            .as_ref()
            .and_then(|io| io.worker_rx.as_ref())
        {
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
        for reply in replies {
            self.apply_quiz_video_io_reply(reply);
        }
        if disconnected {
            if let Some(io) = self.quiz_video.io.as_mut() {
                if let Some(context) = io.draft_save_in_flight.take() {
                    if self.quiz_video.loaded_project_id == context.project_id {
                        if let Ok(serialized) = serde_json::to_string(&self.quiz_video.draft) {
                            let revision = io.draft_revision.max(context.draft_revision);
                            io.draft_save_pending =
                                Some((context.project_id, revision, serialized));
                        }
                    }
                }
                if let Some(context) = io.load_in_flight.take() {
                    io.load_failed_project_id = Some(context.project_id);
                }
                io.outputs_in_flight = None;
                if let Some((context, run, _)) = io.render_in_flight.take() {
                    io.render_retry_run = Some((context.project_id, run));
                }
                io.worker_tx = None;
                io.worker_rx = None;
            }
            self.quiz_video.error.get_or_insert_with(|| {
                "Le worker de persistance Quiz vidéo s’est arrêté; les demandes peuvent être relancées.".to_owned()
            });
        }
    }

    fn apply_quiz_video_io_reply(&mut self, reply: QuizVideoIoReply) {
        let context = reply.context;
        let matching_render_run = self
            .quiz_video
            .io
            .as_ref()
            .and_then(|io| io.render_in_flight.as_ref())
            .filter(|(active, _, _)| active.id == context.id)
            .map(|(_, run, completed)| (run.clone(), *completed));
        let matching = match context.kind {
            QuizVideoIoKind::LoadDraft => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                if io
                    .load_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id)
                {
                    io.load_in_flight = None;
                    true
                } else {
                    false
                }
            }
            QuizVideoIoKind::SaveDraft => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                if io
                    .draft_save_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id)
                {
                    io.draft_save_in_flight = None;
                    true
                } else {
                    false
                }
            }
            QuizVideoIoKind::SaveOutputs => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                if io
                    .outputs_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id)
                {
                    io.outputs_in_flight = None;
                    true
                } else {
                    false
                }
            }
            QuizVideoIoKind::RegisterRender => {
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                if io
                    .render_in_flight
                    .as_ref()
                    .is_some_and(|(active, _, _)| active.id == context.id)
                {
                    io.render_in_flight = None;
                    true
                } else {
                    false
                }
            }
        };
        if !matching {
            return;
        }

        if context.kind == QuizVideoIoKind::SaveDraft {
            let mut flush_pending = false;
            match reply.result {
                Ok(QuizVideoIoOutput::DraftSaved) => {
                    let io = self
                        .quiz_video
                        .io
                        .get_or_insert_with(QuizVideoIoState::default);
                    io.draft_persisted_revision =
                        io.draft_persisted_revision.max(context.draft_revision);
                    if context.project_id == self.quiz_video.loaded_project_id {
                        self.quiz_video.error = None;
                    }
                    flush_pending = true;
                }
                Err(error) => {
                    if self.quiz_video.loaded_project_id == context.project_id {
                        if let Ok(serialized) = serde_json::to_string(&self.quiz_video.draft) {
                            let revision = self
                                .quiz_video
                                .io
                                .as_ref()
                                .map(|io| io.draft_revision.max(context.draft_revision))
                                .unwrap_or(context.draft_revision);
                            self.quiz_video
                                .io
                                .get_or_insert_with(QuizVideoIoState::default)
                                .draft_save_pending =
                                Some((context.project_id.clone(), revision, serialized));
                        }
                        self.quiz_video.error = Some(format!(
                            "Brouillon Quiz vidéo non enregistré : {error}. Le texte est conservé; réessaie la sauvegarde."
                        ));
                    }
                }
                Ok(_) => {}
            }
            if flush_pending {
                self.flush_quiz_video_draft_save();
            }
            return;
        }

        let is_current = context.active_project_id == self.shell.project_id
            && context.active_project_id == context.project_id
            && self
                .quiz_video
                .io
                .as_ref()
                .is_some_and(|io| io.project_generation == context.project_generation);
        if !is_current {
            if context.kind == QuizVideoIoKind::RegisterRender {
                let run_id = matching_render_run
                    .as_ref()
                    .and_then(|(run, _)| run.get("runId").and_then(Value::as_str))
                    .unwrap_or_default()
                    .to_owned();
                let durably_registered = matches!(
                    &reply.result,
                    Ok(QuizVideoIoOutput::RenderRegistered { refreshed: Ok(_) })
                );
                let failure_durably_recorded = matches!(
                    &reply.result,
                    Ok(QuizVideoIoOutput::RenderRejected {
                        failure_recorded: true,
                        failure_record_error: None,
                        operations: Some(Ok(_)),
                        ..
                    })
                ) && matching_render_run
                    .as_ref()
                    .is_some_and(|(_, retryable_receipt)| !*retryable_receipt);
                if durably_registered {
                    self.quiz_video.registered_run_id = run_id;
                    if let Some(io) = self.quiz_video.io.as_mut() {
                        io.render_retry_run = None;
                    }
                } else if failure_durably_recorded {
                    if let Some(io) = self.quiz_video.io.as_mut() {
                        io.render_retry_run = None;
                    }
                }
            }
            return;
        }

        match reply.result {
            Ok(QuizVideoIoOutput::DraftLoaded { draft, artifacts })
                if context.kind == QuizVideoIoKind::LoadDraft
                    && self.shell.project_id == context.project_id =>
            {
                self.quiz_video.draft = draft;
                self.quiz_video.loaded_project_id = context.project_id.clone();
                self.quiz_video.artifacts = artifacts;
                self.shell
                    .artifacts
                    .retain(|artifact| artifact.tool_id != "quiz-video");
                self.shell
                    .artifacts
                    .extend(self.quiz_video.artifacts.clone());
                let io = self
                    .quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default);
                io.draft_revision = 0;
                io.draft_persisted_revision = 0;
                io.load_failed_project_id = None;
                self.quiz_video.error = None;
                self.quiz_video.notice =
                    Some("Brouillon et résultats Quiz vidéo chargés.".to_owned());
            }
            Ok(QuizVideoIoOutput::OutputsSaved { saved, refreshed })
                if context.kind == QuizVideoIoKind::SaveOutputs =>
            {
                match refreshed {
                    Ok((operations, artifacts)) => {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                        self.quiz_video.artifacts = self
                            .shell
                            .artifacts
                            .iter()
                            .filter(|artifact| artifact.tool_id == "quiz-video")
                            .cloned()
                            .collect();
                        self.quiz_video.error = None;
                        self.quiz_video.notice = Some(format!(
                            "{} fichiers enregistrés dans le centre de résultats · {}",
                            saved.artifacts.len(),
                            saved.result_dir.display()
                        ));
                    }
                    Err(error) => {
                        let mut artifacts = self.shell.artifacts.clone();
                        artifacts.retain(|artifact| artifact.tool_id != "quiz-video");
                        artifacts.extend(saved.artifacts.clone());
                        self.shell.artifacts = artifacts;
                        self.quiz_video.artifacts = saved.artifacts;
                        self.shell.operations.retain(|operation| {
                            operation.operation_id != saved.operation.operation_id
                        });
                        self.shell.operations.push(saved.operation);
                        self.quiz_video.error = Some(format!(
                            "Les fichiers sont enregistrés, mais l’actualisation SQLite a échoué : {error}. Réessaie l’enregistrement pour actualiser les résultats."
                        ));
                    }
                }
            }
            Ok(QuizVideoIoOutput::RenderRegistered { refreshed })
                if context.kind == QuizVideoIoKind::RegisterRender =>
            {
                match refreshed {
                    Ok((operations, artifacts)) => {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                        self.quiz_video.artifacts = self
                            .shell
                            .artifacts
                            .iter()
                            .filter(|artifact| artifact.tool_id == "quiz-video")
                            .cloned()
                            .collect();
                        self.quiz_video.registered_run_id = matching_render_run
                            .as_ref()
                            .and_then(|(run, _)| run.get("runId").and_then(Value::as_str))
                            .unwrap_or_default()
                            .to_owned();
                        if let Some(io) = self.quiz_video.io.as_mut() {
                            io.render_retry_run = None;
                        }
                        self.quiz_video.error = None;
                        self.quiz_video.notice = Some(
                            "MP4 vérifié et ajouté au centre des résultats du projet.".to_owned(),
                        );
                        self.shell.error = None;
                    }
                    Err(error) => {
                        self.quiz_video.error = Some(format!(
                            "Le MP4 est durable, mais l’actualisation du centre de résultats a échoué : {error}. Réessaie l’enregistrement."
                        ));
                    }
                }
            }
            Ok(QuizVideoIoOutput::RenderRejected {
                reason,
                failure_recorded,
                failure_record_error,
                operations,
            }) if context.kind == QuizVideoIoKind::RegisterRender => {
                let operations_error = operations
                    .as_ref()
                    .and_then(|result| result.as_ref().err().cloned());
                if let Some(Ok(operations)) = operations {
                    self.shell.operations = operations;
                }
                let retryable_receipt = matching_render_run
                    .as_ref()
                    .is_some_and(|(_, retryable_receipt)| *retryable_receipt);
                if !retryable_receipt
                    && failure_recorded
                    && failure_record_error.is_none()
                    && operations_error.is_none()
                {
                    if let Some(io) = self.quiz_video.io.as_mut() {
                        io.render_retry_run = None;
                    }
                    self.quiz_video.error = Some(reason);
                } else {
                    let detail = failure_record_error.or(operations_error);
                    self.quiz_video.error = Some(match detail {
                        Some(error) => format!(
                            "{reason} · l’échec n’a pas pu être inscrit/actualisé : {error}. Réessaie l’enregistrement."
                        ),
                        None => format!("{reason} · réessaie l’enregistrement du résultat."),
                    });
                }
            }
            Err(error) => match context.kind {
                QuizVideoIoKind::LoadDraft => {
                    self.quiz_video
                        .io
                        .get_or_insert_with(QuizVideoIoState::default)
                        .load_failed_project_id = Some(context.project_id);
                    self.quiz_video.error = Some(format!(
                        "Chargement du brouillon Quiz vidéo impossible : {error}. Réessaie le chargement."
                    ));
                }
                QuizVideoIoKind::SaveOutputs => {
                    self.quiz_video.error = Some(format!(
                        "Enregistrement du manifeste Quiz vidéo impossible : {error}. Le brouillon et les anciens résultats sont conservés; réessaie."
                    ));
                }
                QuizVideoIoKind::RegisterRender => {
                    if let Some((run, _)) = matching_render_run {
                        if let Some(io) = self.quiz_video.io.as_mut() {
                            io.render_retry_run = Some((context.project_id, run.clone()));
                        }
                    }
                    self.quiz_video.error = Some(format!(
                        "Enregistrement du résultat Quiz vidéo impossible : {error}. Réessaie."
                    ));
                }
                QuizVideoIoKind::SaveDraft => unreachable!(),
            },
            Ok(_) => {}
        }
    }

    fn ensure_quiz_video_draft_loaded(&mut self) {
        let project_id = self.shell.project_id.clone();
        if project_id.trim().is_empty() {
            return;
        }
        if self.quiz_video.loaded_project_id == project_id {
            return;
        }
        let (dirty, load_in_flight, load_failed, revision) = {
            let io = self
                .quiz_video
                .io
                .get_or_insert_with(QuizVideoIoState::default);
            (
                io.draft_revision > io.draft_persisted_revision
                    && !self.quiz_video.loaded_project_id.is_empty(),
                io.load_in_flight.is_some(),
                io.load_failed_project_id.as_deref() == Some(project_id.as_str()),
                io.draft_revision,
            )
        };
        if dirty {
            self.quiz_video.error = Some(format!(
                "Le brouillon Quiz vidéo de {} n’est pas encore enregistré. Réessaie sa sauvegarde avant de charger un autre projet.",
                self.quiz_video.loaded_project_id
            ));
            return;
        }
        if load_in_flight || load_failed {
            return;
        }
        match self.enqueue_quiz_video_io(
            QuizVideoIoKind::LoadDraft,
            project_id.clone(),
            revision,
            QuizVideoIoJob::LoadDraft,
        ) {
            Ok(context) => {
                self.quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default)
                    .load_in_flight = Some(context);
                self.quiz_video.notice = Some(format!(
                    "Chargement du brouillon et des résultats du projet {project_id}…"
                ));
            }
            Err(error) => {
                self.quiz_video.error = Some(error);
                self.quiz_video
                    .io
                    .get_or_insert_with(QuizVideoIoState::default)
                    .load_failed_project_id = Some(project_id);
            }
        }
    }

    pub(super) fn quiz_video_module_screen(&mut self, ui: &mut egui::Ui) {
        self.poll_quiz_video_io(ui.ctx());
        if self.shell.project_id.trim().is_empty() {
            ui.heading("Quiz vidéo");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("CONTEXTE REQUIS")
                            .small()
                            .strong()
                            .color(crate::ui_theme::accent(ui)),
                    );
                    ui.separator();
                    ui.heading("Choisis un projet natif");
                });
                ui.label("Les quiz et leurs résultats sont enregistrés avec le projectId actif. Sélectionne un projet pour reprendre son brouillon ou en créer un.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Choisir un projet…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Aucun résultat ne peut être enregistré sans projet.",
                    );
                });
            });
            return;
        }
        self.ensure_quiz_video_draft_loaded();
        self.ensure_quiz_video_render_result_loaded();
        if self.quiz_video.loaded_project_id != self.shell.project_id {
            ui.heading("Quiz vidéo");
            if let Some(error) = &self.quiz_video.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            let (draft_dirty, draft_save_in_flight, load_failed) = self
                .quiz_video
                .io
                .as_ref()
                .map(|io| {
                    (
                        io.draft_revision > io.draft_persisted_revision
                            && !self.quiz_video.loaded_project_id.is_empty(),
                        io.draft_save_in_flight.is_some(),
                        io.load_failed_project_id.as_deref()
                            == Some(self.shell.project_id.as_str()),
                    )
                })
                .unwrap_or_default();
            if draft_dirty {
                ui.label(format!(
                    "Le brouillon de {} doit être enregistré avant de charger le nouveau projet.",
                    self.quiz_video.loaded_project_id
                ));
                if draft_save_in_flight {
                    ui.spinner();
                    ui.label("Sauvegarde du brouillon précédent en cours…");
                } else if ui
                    .button("Réessayer la sauvegarde du brouillon précédent")
                    .clicked()
                {
                    self.retry_quiz_video_draft_save();
                }
            } else if load_failed {
                if ui.button("Réessayer le chargement du brouillon").clicked() {
                    self.retry_quiz_video_draft_load();
                }
            } else {
                ui.label(format!(
                    "Chargement du brouillon du projet {}…",
                    self.shell.project_id
                ));
            }
            return;
        }
        ui.heading("Quiz vidéo · drapeaux d’Afrique");
        ui.small(format!(
            "projectId : {} · draftId CapCut : {}",
            self.shell.project_id,
            if self.shell.draft_id.is_empty() {
                "aucune liaison"
            } else {
                &self.shell.draft_id
            }
        ));
        ui.label("Un indice visuel, trois choix neutres, puis une révélation différée et une explication.");
        let mut changed = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.strong("Pays cible");
            ui.horizontal_wrapped(|ui| {
                for country in crate::quiz_video::COUNTRIES {
                    if ui
                        .selectable_label(
                            self.quiz_video.draft.country_id == country.id,
                            country.name,
                        )
                        .clicked()
                        && self.quiz_video.draft.country_id != country.id
                    {
                        self.quiz_video.draft.set_country(country.id);
                        changed = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.strong("Template d’animation");
            ui.horizontal_wrapped(|ui| {
                for template in crate::quiz_video::TEMPLATES {
                    if ui
                        .selectable_label(
                            self.quiz_video.draft.template_id == template.id,
                            template.name,
                        )
                        .clicked()
                        && self.quiz_video.draft.template_id != template.id
                    {
                        self.quiz_video.draft.set_template(template.id);
                        changed = true;
                    }
                }
            });
            ui.small(self.quiz_video.draft.template().description);
        });
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new("Contenu").strong());
                ui.label("Titre du résultat");
                changed |= ui.add(egui::TextEdit::singleline(&mut self.quiz_video.draft.title).char_limit(160).desired_width(f32::INFINITY)).changed();
                ui.label("Accroche éditoriale · ne doit pas répéter la question");
                changed |= ui.add(egui::TextEdit::singleline(&mut self.quiz_video.draft.hook).char_limit(120).desired_width(f32::INFINITY)).changed();
                ui.label("Question");
                changed |= ui.add(egui::TextEdit::multiline(&mut self.quiz_video.draft.question).char_limit(220).desired_rows(2).desired_width(f32::INFINITY)).changed();
                ui.add_space(5.0);
                ui.label("Réponses · sélectionne la bonne réponse");
                for index in 0..3 {
                    ui.horizontal(|ui| {
                        let letter = char::from(b'A' + index as u8);
                        if ui.selectable_label(self.quiz_video.draft.correct_index == index, letter.to_string()).clicked() {
                            self.quiz_video.draft.correct_index = index;
                            changed = true;
                        }
                        if let Some(option) = self.quiz_video.draft.options.get_mut(index) {
                            changed |= ui.add(egui::TextEdit::singleline(option).char_limit(80).desired_width(ui.available_width())).changed();
                        }
                    });
                }
                ui.label("Explication de la réponse");
                changed |= ui.add(egui::TextEdit::multiline(&mut self.quiz_video.draft.explanation).char_limit(320).desired_rows(3).desired_width(f32::INFINITY)).changed();
                changed |= ui.add(egui::Slider::new(&mut self.quiz_video.draft.duration_seconds, crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS).text("Durée (secondes)")).changed();
            });
            crate::ui_theme::media_preview(&mut columns[1], |ui| {
                ui.label(egui::RichText::new("Aperçu structurel · 9 étapes").strong());
                ui.colored_label(egui::Color32::WHITE, &self.quiz_video.draft.question);
                for (index, option) in self.quiz_video.draft.options.iter().enumerate() {
                    ui.label(format!("{} · {}{}", char::from(b'A' + index as u8), option, if index == self.quiz_video.draft.correct_index { " — réponse cible, révélée à la fin" } else { "" }));
                }
                ui.small(format!("{} · {} s · 9:16 · {} fps", self.quiz_video.draft.template().name, self.quiz_video.draft.duration_seconds, crate::quiz_video::FPS));
                ui.small("Cet aperçu présente la hiérarchie du quiz; il ne simule pas le rendu vidéo animé.");
            });
        });
        if changed {
            self.persist_quiz_video_draft();
        }
        let preflight = self.quiz_video.draft.preflight();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new(if preflight.ready {
                    "Précontrôle prêt"
                } else {
                    "Précontrôle bloqué"
                })
                .strong(),
            );
            for blocker in &preflight.blockers {
                ui.colored_label(crate::ui_theme::error(ui), blocker);
            }
            for warning in &preflight.warnings {
                ui.colored_label(crate::ui_theme::warning(ui), warning);
            }
            ui.label("9 visuels clés");
            egui::Grid::new("quiz-video-keyframes")
                .striped(true)
                .num_columns(3)
                .show(ui, |ui| {
                    ui.strong("Étape");
                    ui.strong("Repère");
                    ui.strong("Objectif");
                    ui.end_row();
                    for item in crate::quiz_video::KEYFRAMES {
                        ui.label(format!("{:02} · {}", item.index, item.label));
                        ui.label(item.timing);
                        ui.label(item.purpose);
                        ui.end_row();
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le prompt").clicked() {
                ui.ctx().copy_text(self.quiz_video.draft.prompt());
            }
            if ui.button("Copier le manifeste JSON").clicked() {
                ui.ctx().copy_text(
                    serde_json::to_string_pretty(&self.quiz_video.draft.manifest())
                        .unwrap_or_default(),
                );
            }
            if ui.button("Copier le JSON de rendu v1").clicked() {
                let request = crate::quiz_video::renderer_request(
                    &self.shell.project_id,
                    &self.quiz_video.draft,
                );
                ui.ctx()
                    .copy_text(serde_json::to_string_pretty(&request).unwrap_or_default());
            }
            let outputs_busy = self
                .quiz_video
                .io
                .as_ref()
                .is_some_and(|io| io.outputs_in_flight.is_some());
            if ui
                .add_enabled(
                    preflight.ready && !outputs_busy,
                    egui::Button::new("Enregistrer le manifeste et le prompt"),
                )
                .clicked()
            {
                self.save_quiz_video_outputs();
            }
        });
        ui.label("Le moteur HyperFrames local partage les ressources déclarées et ne modifie aucun projet CapCut.");
        if let Some(error) = &self.quiz_video.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        let draft_save_retry =
            self.quiz_video.io.as_ref().is_some_and(|io| {
                io.draft_save_in_flight.is_none() && io.draft_save_pending.is_some()
            });
        if draft_save_retry && ui.button("Réessayer la sauvegarde du brouillon").clicked() {
            self.retry_quiz_video_draft_save();
        }
        let render_retry = self
            .quiz_video
            .io
            .as_ref()
            .and_then(|io| io.render_retry_run.as_ref())
            .is_some_and(|(project_id, _)| project_id == &self.shell.project_id)
            && self
                .quiz_video
                .io
                .as_ref()
                .is_some_and(|io| io.render_in_flight.is_none());
        if render_retry
            && ui
                .button("Réessayer l’enregistrement du résultat de rendu")
                .clicked()
        {
            self.retry_quiz_video_render_registration();
        }
        if let Some(notice) = &self.quiz_video.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if !self.quiz_video.artifacts.is_empty() {
            ui.add_space(10.0);
            ui.heading(format!(
                "Résultats enregistrés · {}",
                self.quiz_video.artifacts.len()
            ));
            for artifact in self.quiz_video.artifacts.clone() {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    self.module_artifact_actions(ui, &artifact);
                });
            }
        }
        self.artifact_video_preview_screen(ui);
        self.sync_quiz_video_render_inputs();
        self.render_module_action_shortcuts(ui, "quiz-video");
    }
}
