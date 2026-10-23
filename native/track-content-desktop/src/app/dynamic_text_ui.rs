//! Native editor, preflight and result handling for dynamic text.
//!
//! Draft state stays on TrackContentApp, while project persistence and worker contracts remain authoritative.

use super::{Screen, TrackContentApp, parse_hex_color, parse_run_timestamp_ms};
use crate::storage::{ArtifactRecord, Database, OperationRecord};
use eframe::egui;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DynamicTextIoKind {
    LoadDraft,
    SaveDraft,
    CreateRequest,
    SaveOutputs,
    RegisterRender,
    RemoveRequest,
}

#[derive(Clone)]
struct DynamicTextIoContext {
    id: u64,
    kind: DynamicTextIoKind,
    project_id: String,
    active_project_id: String,
    project_generation: u64,
    draft_revision: u64,
}

enum DynamicTextIoJob {
    LoadDraft,
    SaveDraft {
        serialized: String,
    },
    CreateRequest {
        request_id: String,
        request: Value,
    },
    SaveOutputs {
        draft: crate::dynamic_text::Draft,
    },
    RegisterRender {
        draft_id: Option<String>,
        receipt: Option<Value>,
        failure_reason: String,
        failure_operation: Option<OperationRecord>,
    },
    RemoveRequest {
        path: PathBuf,
    },
}

enum DynamicTextIoOutput {
    DraftLoaded {
        draft: crate::dynamic_text::Draft,
        artifacts: Vec<ArtifactRecord>,
    },
    DraftSaved,
    RequestCreated {
        request_id: String,
        path: PathBuf,
    },
    OutputsSaved {
        saved: crate::dynamic_text::SavedOutputs,
        refreshed: Result<(Vec<OperationRecord>, Vec<ArtifactRecord>), String>,
    },
    RenderRegistered {
        operation_id: String,
        refreshed: Result<(Vec<OperationRecord>, Vec<ArtifactRecord>), String>,
    },
    RenderRejected {
        reason: String,
        failure_recorded: bool,
        failure_record_error: Option<String>,
        operations: Option<Result<Vec<OperationRecord>, String>>,
    },
    RequestRemoved {
        path: PathBuf,
    },
}

struct DynamicTextIoRequest {
    context: DynamicTextIoContext,
    job: DynamicTextIoJob,
    repaint: Option<egui::Context>,
}

struct DynamicTextIoReply {
    context: DynamicTextIoContext,
    result: Result<DynamicTextIoOutput, String>,
}

pub(super) struct DynamicTextIoState {
    worker_tx: Option<Sender<DynamicTextIoRequest>>,
    worker_rx: Option<Receiver<DynamicTextIoReply>>,
    repaint: Option<egui::Context>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    load_in_flight: Option<DynamicTextIoContext>,
    load_failed_project_id: Option<String>,
    draft_revision: u64,
    draft_persisted_revision: u64,
    draft_save_in_flight: Option<DynamicTextIoContext>,
    draft_save_pending: Option<(String, u64, String)>,
    request_in_flight: Option<DynamicTextIoContext>,
    request_quality: Option<String>,
    outputs_in_flight: Option<DynamicTextIoContext>,
    render_in_flight: Option<(DynamicTextIoContext, Value, bool)>,
    render_retry_run: Option<(String, Value)>,
}

impl Default for DynamicTextIoState {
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
            request_in_flight: None,
            request_quality: None,
            outputs_in_flight: None,
            render_in_flight: None,
            render_retry_run: None,
        }
    }
}

fn dynamic_text_project_id(project_id: &str) -> String {
    if project_id.trim().is_empty() {
        "desktop-global".to_owned()
    } else {
        project_id.to_owned()
    }
}

fn execute_dynamic_text_io(
    context: &DynamicTextIoContext,
    job: DynamicTextIoJob,
) -> Result<DynamicTextIoOutput, String> {
    match job {
        DynamicTextIoJob::LoadDraft => {
            let database = Database::open()?;
            let draft = match database
                .setting_text(&format!("dynamic-text-draft:{}", context.project_id))?
            {
                Some(serialized) => {
                    let mut draft = serde_json::from_str::<crate::dynamic_text::Draft>(&serialized)
                        .map_err(|error| {
                            format!(
                                "Le brouillon dynamique du projet ne peut pas être lu : {error}"
                            )
                        })?;
                    draft.refresh_cues();
                    draft
                }
                None => crate::dynamic_text::Draft::default(),
            };
            let artifacts = if context.project_id == "desktop-global" {
                Vec::new()
            } else {
                database
                    .list_artifacts(&context.project_id)?
                    .into_iter()
                    .filter(|artifact| artifact.tool_id == "dynamic-text")
                    .collect()
            };
            Ok(DynamicTextIoOutput::DraftLoaded { draft, artifacts })
        }
        DynamicTextIoJob::SaveDraft { serialized } => {
            Database::open()?.set_setting_text(
                &format!("dynamic-text-draft:{}", context.project_id),
                &serialized,
            )?;
            Ok(DynamicTextIoOutput::DraftSaved)
        }
        DynamicTextIoJob::CreateRequest {
            request_id,
            request,
        } => {
            let local_app_data = crate::desktop_data::local_root_os()
                .map(PathBuf::from)
                .ok_or_else(|| {
                    "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande de rendu Desktop ne peut pas être créée.".to_owned()
                })?;
            let request_dir = local_app_data
                .join("TrackContent")
                .join("Desktop")
                .join("agent-inputs");
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
            let request_path =
                request_dir.join(format!("dynamic-text-{}.json", uuid::Uuid::new_v4()));
            let serialized = serde_json::to_vec_pretty(&request).map_err(|error| {
                format!("Impossible de sérialiser la demande de rendu : {error}")
            })?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&request_path)
                .map_err(|error| format!("Impossible d’écrire la demande de rendu : {error}"))?;
            let write_result =
                std::io::Write::write_all(&mut file, &serialized).and_then(|_| file.sync_all());
            drop(file);
            if let Err(error) = write_result {
                let cleanup_error = std::fs::remove_file(&request_path).err();
                return Err(match cleanup_error {
                    Some(cleanup_error) => format!(
                        "Écriture de la demande de rendu incomplète : {error}; nettoyage du fichier incomplet impossible : {cleanup_error}"
                    ),
                    None => format!("Écriture de la demande de rendu incomplète : {error}"),
                });
            }
            Ok(DynamicTextIoOutput::RequestCreated {
                request_id,
                path: request_path,
            })
        }
        DynamicTextIoJob::SaveOutputs { draft } => {
            let saved = crate::dynamic_text::save_outputs(&context.project_id, None, &draft)?;
            let refreshed = Database::open().and_then(|database| {
                Ok((
                    database.list_operations(&context.project_id)?,
                    database.list_artifacts(&context.project_id)?,
                ))
            });
            Ok(DynamicTextIoOutput::OutputsSaved { saved, refreshed })
        }
        DynamicTextIoJob::RegisterRender {
            draft_id,
            receipt,
            failure_reason,
            failure_operation,
        } => match receipt {
            Some(receipt) => match crate::dynamic_text::save_render_receipt(
                &context.project_id,
                draft_id.as_deref(),
                &receipt,
            ) {
                Ok(saved) => {
                    let refreshed = Database::open().and_then(|database| {
                        Ok((
                            database.list_operations(&context.project_id)?,
                            database.list_artifacts(&context.project_id)?,
                        ))
                    });
                    Ok(DynamicTextIoOutput::RenderRegistered {
                        operation_id: saved.operation.operation_id,
                        refreshed,
                    })
                }
                Err(reason) => {
                    let record_result = failure_operation
                        .as_ref()
                        .cloned()
                        .ok_or_else(|| {
                            "Le projet actif ne permet pas de consigner cet échec.".to_owned()
                        })
                        .and_then(|mut operation| {
                            operation.error = Some(reason.clone());
                            Database::open()?.save_operation_record(&operation)
                        });
                    let failure_record_error = record_result.as_ref().err().cloned();
                    let failure_recorded = record_result.is_ok();
                    let operations = failure_recorded.then(|| {
                        Database::open()
                            .and_then(|database| database.list_operations(&context.project_id))
                    });
                    Ok(DynamicTextIoOutput::RenderRejected {
                        reason,
                        failure_recorded,
                        failure_record_error,
                        operations,
                    })
                }
            },
            None => {
                let record_result = failure_operation
                    .as_ref()
                    .cloned()
                    .ok_or_else(|| {
                        "Le projet actif ne permet pas de consigner cet échec.".to_owned()
                    })
                    .and_then(|mut operation| {
                        operation.error = Some(failure_reason.clone());
                        Database::open()?.save_operation_record(&operation)
                    });
                let failure_record_error = record_result.as_ref().err().cloned();
                let failure_recorded = record_result.is_ok();
                let operations = failure_recorded.then(|| {
                    Database::open()
                        .and_then(|database| database.list_operations(&context.project_id))
                });
                Ok(DynamicTextIoOutput::RenderRejected {
                    reason: failure_reason,
                    failure_recorded,
                    failure_record_error,
                    operations,
                })
            }
        },
        DynamicTextIoJob::RemoveRequest { path } => {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(format!(
                        "Impossible de supprimer la demande de rendu périmée {} : {error}",
                        path.display()
                    ));
                }
            }
            Ok(DynamicTextIoOutput::RequestRemoved { path })
        }
    }
}

fn merge_dynamic_text_saved_outputs(
    app: &mut TrackContentApp,
    saved: crate::dynamic_text::SavedOutputs,
) {
    app.shell
        .operations
        .retain(|operation| operation.operation_id != saved.operation.operation_id);
    app.shell.operations.push(saved.operation);
    for artifact in saved.artifacts {
        if !app
            .shell
            .artifacts
            .iter()
            .any(|existing| existing.artifact_id == artifact.artifact_id)
        {
            app.shell.artifacts.push(artifact);
        }
    }
    app.dynamic_text.artifacts = app
        .shell
        .artifacts
        .iter()
        .filter(|artifact| artifact.tool_id == "dynamic-text")
        .cloned()
        .collect();
}

impl TrackContentApp {
    fn ensure_dynamic_text_worker(&mut self) -> Result<(), String> {
        if self
            .dynamic_text
            .io
            .as_ref()
            .is_some_and(|io| io.worker_tx.is_some() && io.worker_rx.is_some())
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<DynamicTextIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<DynamicTextIoReply>();
        std::thread::Builder::new()
            .name("dynamic-text-persistence".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let context = request.context;
                    let result = execute_dynamic_text_io(&context, request.job);
                    let repaint = request.repaint;
                    if reply_tx
                        .send(DynamicTextIoReply { context, result })
                        .is_err()
                    {
                        break;
                    }
                    if let Some(repaint) = repaint {
                        repaint.request_repaint();
                    }
                }
            })
            .map_err(|error| {
                format!("Impossible de démarrer le worker de persistance Texte dynamique : {error}")
            })?;
        let io = self
            .dynamic_text
            .io
            .get_or_insert_with(DynamicTextIoState::default);
        io.worker_tx = Some(request_tx);
        io.worker_rx = Some(reply_rx);
        Ok(())
    }

    fn set_dynamic_text_active_context(&mut self, repaint: Option<egui::Context>) {
        let active_project_id = dynamic_text_project_id(&self.shell.project_id);
        let io = self
            .dynamic_text
            .io
            .get_or_insert_with(DynamicTextIoState::default);
        if io.active_project_id != active_project_id {
            io.active_project_id = active_project_id;
            io.project_generation = io.project_generation.wrapping_add(1);
            io.load_failed_project_id = None;
        }
        if repaint.is_some() {
            io.repaint = repaint;
        }
    }

    fn enqueue_dynamic_text_io(
        &mut self,
        kind: DynamicTextIoKind,
        project_id: String,
        draft_revision: u64,
        job: DynamicTextIoJob,
    ) -> Result<DynamicTextIoContext, String> {
        self.ensure_dynamic_text_worker()?;
        self.set_dynamic_text_active_context(None);
        let io = self
            .dynamic_text
            .io
            .get_or_insert_with(DynamicTextIoState::default);
        let context = DynamicTextIoContext {
            id: io.next_id,
            kind,
            project_id,
            active_project_id: io.active_project_id.clone(),
            project_generation: io.project_generation,
            draft_revision,
        };
        io.next_id = io.next_id.wrapping_add(1).max(1);
        let request = DynamicTextIoRequest {
            context: context.clone(),
            job,
            repaint: io.repaint.clone(),
        };
        let sender = io.worker_tx.as_ref().cloned().ok_or_else(|| {
            "Le worker de persistance Texte dynamique n’est pas disponible.".to_owned()
        })?;
        sender.send(request).map_err(|_| {
            "Le worker de persistance Texte dynamique s’est arrêté avant la demande.".to_owned()
        })?;
        Ok(context)
    }

    fn ensure_dynamic_text_draft_loaded(&mut self) {
        let project_id = dynamic_text_project_id(&self.shell.project_id);
        self.set_dynamic_text_active_context(None);
        if self.dynamic_text.loaded_project_id == project_id {
            return;
        }
        let dirty = self.dynamic_text.io.as_ref().is_some_and(|io| {
            io.draft_revision > io.draft_persisted_revision
                && !self.dynamic_text.loaded_project_id.is_empty()
        });
        if dirty {
            self.dynamic_text.error = Some(format!(
                "Le brouillon Texte dynamique de {} n’est pas encore enregistré. Réessaie sa sauvegarde avant de charger un autre projet.",
                self.dynamic_text.loaded_project_id
            ));
            return;
        }
        let io = self
            .dynamic_text
            .io
            .get_or_insert_with(DynamicTextIoState::default);
        if io.load_in_flight.is_some()
            || io.load_failed_project_id.as_deref() == Some(project_id.as_str())
        {
            return;
        }
        if matches!(
            self.shell.module_action_id.as_str(),
            "video.dynamic-text-preflight" | "video.dynamic-text-render"
        ) {
            self.shell.module_action_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
        match self.enqueue_dynamic_text_io(
            DynamicTextIoKind::LoadDraft,
            project_id.clone(),
            0,
            DynamicTextIoJob::LoadDraft,
        ) {
            Ok(context) => {
                self.dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default)
                    .load_in_flight = Some(context);
                self.dynamic_text.notice = Some(format!(
                    "Chargement du brouillon et des résultats du projet {project_id}…"
                ));
            }
            Err(error) => {
                self.dynamic_text.error = Some(error);
                self.dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default)
                    .load_failed_project_id = Some(project_id);
            }
        }
    }

    fn prepare_dynamic_text_render_request(&mut self) {
        self.dynamic_text.error = None;
        if self
            .dynamic_text
            .io
            .as_ref()
            .is_some_and(|io| io.request_in_flight.is_some())
        {
            return;
        }
        let request = match self
            .dynamic_text
            .draft
            .render_request(&self.shell.project_id, &self.dynamic_text.quality)
        {
            Ok(request) => request,
            Err(error) => {
                self.dynamic_text.error = Some(error);
                return;
            }
        };
        let request_id = request
            .get("request_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_id = self.shell.project_id.clone();
        let revision = self
            .dynamic_text
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        let quality = self.dynamic_text.quality.clone();
        match self.enqueue_dynamic_text_io(
            DynamicTextIoKind::CreateRequest,
            project_id,
            revision,
            DynamicTextIoJob::CreateRequest {
                request_id,
                request,
            },
        ) {
            Ok(context) => {
                let io = self
                    .dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default);
                io.request_in_flight = Some(context);
                io.request_quality = Some(quality);
                self.dynamic_text.notice =
                    Some("Écriture durable de la demande de rendu en arrière-plan…".to_owned());
            }
            Err(error) => self.dynamic_text.error = Some(error),
        }
    }

    fn prepare_dynamic_text_render_action(&mut self) {
        let Some(request_path) = self.dynamic_text.request_path.clone() else {
            self.dynamic_text.error = Some(
                "Crée une demande de rendu et termine son précontrôle avant de préparer le MP4."
                    .to_owned(),
            );
            return;
        };
        let ready = self
            .dynamic_text
            .preflight
            .as_ref()
            .is_some_and(|preflight| {
                preflight.get("ready").and_then(Value::as_bool) == Some(true)
                    && preflight.get("projectId").and_then(Value::as_str)
                        == Some(self.shell.project_id.as_str())
                    && preflight.get("quality").and_then(Value::as_str)
                        == Some(self.dynamic_text.quality.as_str())
                    && preflight.get("requestId").and_then(Value::as_str)
                        == Some(self.dynamic_text.request_id.as_str())
            });
        if !ready {
            self.dynamic_text.error = Some(
                "Le précontrôle exécuté ne correspond pas au projet et à la qualité sélectionnés."
                    .to_owned(),
            );
            return;
        }
        let script_id = "video.dynamic-text-render";
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path.display().to_string());
        self.scripts.plan = None;
        let inputs = json!({ "requestPath": request_path.display().to_string() });
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": inputs }),
        );
    }

    pub(super) fn process_dynamic_text_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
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
        if script_id == "video.dynamic-text-preflight" {
            if status != "completed" {
                self.dynamic_text.preflight = None;
                self.dynamic_text.error = Some(
                    run.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Le précontrôle du rendu a échoué.")
                        .to_owned(),
                );
                return;
            }
            let Some(preflight) = receipt else {
                self.dynamic_text.preflight = None;
                self.dynamic_text.error =
                    Some("Le précontrôle s’est terminé sans reçu JSON vérifiable.".to_owned());
                return;
            };
            let request_path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
                == self
                    .dynamic_text
                    .request_path
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string())
                    .as_deref();
            let valid = preflight.get("format").and_then(Value::as_str)
                == Some("track-content-dynamic-text-preflight-v1")
                && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                && preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
                && preflight.get("quality").and_then(Value::as_str)
                    == Some(self.dynamic_text.quality.as_str())
                && preflight.get("requestId").and_then(Value::as_str)
                    == Some(self.dynamic_text.request_id.as_str())
                && request_path_matches;
            if valid {
                self.dynamic_text.preflight = Some(preflight);
                self.dynamic_text.error = None;
                self.dynamic_text.notice = Some("Précontrôle moteur réussi. Les versions et la destination sont vérifiées; la taille disque est une estimation d’admission.".to_owned());
            } else {
                self.dynamic_text.preflight = None;
                self.dynamic_text.error = Some("Le reçu du précontrôle ne correspond pas à la demande, au projet ou à la qualité active.".to_owned());
            }
            return;
        }
        if script_id != "video.dynamic-text-render" {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() {
            return;
        }
        self.enqueue_dynamic_text_render(run.clone(), false);
    }

    fn build_dynamic_text_failure_operation(&self, run: &Value) -> Option<OperationRecord> {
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
            .unwrap_or(&self.dynamic_text.quality);
        Some(OperationRecord {
            operation_id: format!("dynamic-text-agent-{run_id}"),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "dynamic-text".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({ "quality": quality }),
            inputs: json!({ "agentRunId": run_id, "requestPath": run.pointer("/inputs/requestPath") }),
            outputs: json!({}),
            error: None,
            created_at_ms: created_at,
            started_at_ms: started_at,
            completed_at_ms: completed_at,
            duration_ms: started_at
                .zip(completed_at)
                .map(|(start, end)| (end - start).max(0)),
        })
    }

    fn flush_dynamic_text_draft_save(&mut self) {
        let pending = {
            let io = self
                .dynamic_text
                .io
                .get_or_insert_with(DynamicTextIoState::default);
            if io.draft_save_in_flight.is_some() {
                None
            } else {
                io.draft_save_pending.take()
            }
        };
        let Some((project_id, revision, serialized)) = pending else {
            return;
        };
        match self.enqueue_dynamic_text_io(
            DynamicTextIoKind::SaveDraft,
            project_id.clone(),
            revision,
            DynamicTextIoJob::SaveDraft {
                serialized: serialized.clone(),
            },
        ) {
            Ok(context) => {
                self.dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default)
                    .draft_save_in_flight = Some(context);
            }
            Err(error) => {
                let io = self
                    .dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default);
                io.draft_save_pending = Some((project_id, revision, serialized));
                self.dynamic_text.error = Some(error);
            }
        }
    }

    fn retry_dynamic_text_draft_save(&mut self) {
        let project_id = self.dynamic_text.loaded_project_id.clone();
        if project_id.is_empty() {
            return;
        }
        let revision = self
            .dynamic_text
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        if let Ok(serialized) = serde_json::to_string(&self.dynamic_text.draft) {
            let io = self
                .dynamic_text
                .io
                .get_or_insert_with(DynamicTextIoState::default);
            io.draft_save_pending = Some((project_id, revision, serialized));
            self.dynamic_text.error = None;
            self.flush_dynamic_text_draft_save();
        }
    }

    fn enqueue_dynamic_text_render(&mut self, run: Value, retry: bool) {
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
            self.dynamic_text.error = Some(
                "Le rendu Texte dynamique ne contient pas un projectId et un runId valides."
                    .to_owned(),
            );
            return;
        }
        if self.dynamic_text.registered_run_id == run_id {
            return;
        }
        if let Some(io) = self.dynamic_text.io.as_ref() {
            if io
                .render_in_flight
                .as_ref()
                .is_some_and(|(_, pending_run, _)| {
                    pending_run.get("runId").and_then(Value::as_str) == Some(run_id.as_str())
                })
            {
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
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let completed = status == "completed";
        let receipt = if completed {
            run.get("logs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                .find_map(|entry| {
                    entry
                        .get("message")
                        .and_then(Value::as_str)
                        .and_then(|line| serde_json::from_str::<Value>(line).ok())
                })
        } else {
            None
        };
        let failure_reason = if completed {
            "Le reçu du rendu n’a pas pu être inscrit.".to_owned()
        } else {
            run.get("error")
                .and_then(Value::as_str)
                .unwrap_or("Le rendu a été interrompu avant la création du MP4.")
                .to_owned()
        };
        let failure_operation = self.build_dynamic_text_failure_operation(&run);
        let draft_id = self.draft_id_if_project(&project_id).map(str::to_owned);
        let revision = self
            .dynamic_text
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        match self.enqueue_dynamic_text_io(
            DynamicTextIoKind::RegisterRender,
            project_id.clone(),
            revision,
            DynamicTextIoJob::RegisterRender {
                draft_id,
                receipt,
                failure_reason,
                failure_operation,
            },
        ) {
            Ok(context) => {
                let io = self
                    .dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default);
                io.render_retry_run = None;
                io.render_in_flight = Some((context, run, completed));
                self.dynamic_text.error = None;
                self.dynamic_text.notice = Some(
                    "Vérification du reçu et enregistrement du rendu en arrière-plan…".to_owned(),
                );
            }
            Err(error) => {
                self.dynamic_text.error = Some(error);
                self.dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default)
                    .render_retry_run = Some((project_id, run));
            }
        }
    }

    fn retry_dynamic_text_render_registration(&mut self) {
        let retry_run = self
            .dynamic_text
            .io
            .as_mut()
            .and_then(|io| io.render_retry_run.take())
            .map(|(_, run)| run);
        if let Some(run) = retry_run {
            self.enqueue_dynamic_text_render(run, true);
        }
    }

    fn poll_dynamic_text_io(&mut self, ctx: &egui::Context) {
        self.set_dynamic_text_active_context(Some(ctx.clone()));
        let mut replies = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self
            .dynamic_text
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
        if disconnected {
            if let Some(io) = self.dynamic_text.io.as_mut() {
                io.worker_tx = None;
                io.worker_rx = None;
                io.load_in_flight = None;
                io.draft_save_in_flight = None;
                io.request_in_flight = None;
                io.outputs_in_flight = None;
                if let Some((context, run, _)) = io.render_in_flight.take() {
                    io.render_retry_run = Some((context.project_id, run));
                }
            }
            self.dynamic_text.error = Some(
                "Le worker Texte dynamique s’est arrêté sans terminer toutes ses opérations. Les brouillons en mémoire ont été conservés; réessaie l’enregistrement.".to_owned(),
            );
        }
        for reply in replies {
            self.apply_dynamic_text_io_reply(reply);
        }
        self.flush_dynamic_text_draft_save();
        let pending = self.dynamic_text.io.as_ref().is_some_and(|io| {
            io.load_in_flight.is_some()
                || io.draft_save_in_flight.is_some()
                || io.draft_save_pending.is_some()
                || io.request_in_flight.is_some()
                || io.outputs_in_flight.is_some()
                || io.render_in_flight.is_some()
        });
        if pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }

    fn apply_dynamic_text_io_reply(&mut self, reply: DynamicTextIoReply) {
        let context = reply.context;
        let current_project = dynamic_text_project_id(&self.shell.project_id);
        let active_context_matches = self.dynamic_text.io.as_ref().is_some_and(|io| {
            io.active_project_id == current_project
                && context.active_project_id == current_project
                && io.project_generation == context.project_generation
        });
        let is_current_target = active_context_matches && context.project_id == current_project;
        let matching_request = match context.kind {
            DynamicTextIoKind::LoadDraft => self
                .dynamic_text
                .io
                .as_ref()
                .and_then(|io| io.load_in_flight.as_ref())
                .is_some_and(|pending| pending.id == context.id),
            DynamicTextIoKind::SaveDraft => self
                .dynamic_text
                .io
                .as_ref()
                .and_then(|io| io.draft_save_in_flight.as_ref())
                .is_some_and(|pending| pending.id == context.id),
            DynamicTextIoKind::CreateRequest => self
                .dynamic_text
                .io
                .as_ref()
                .and_then(|io| io.request_in_flight.as_ref())
                .is_some_and(|pending| pending.id == context.id),
            DynamicTextIoKind::SaveOutputs => self
                .dynamic_text
                .io
                .as_ref()
                .and_then(|io| io.outputs_in_flight.as_ref())
                .is_some_and(|pending| pending.id == context.id),
            DynamicTextIoKind::RegisterRender => self
                .dynamic_text
                .io
                .as_ref()
                .and_then(|io| io.render_in_flight.as_ref())
                .is_some_and(|(pending, _, _)| pending.id == context.id),
            DynamicTextIoKind::RemoveRequest => true,
        };
        if !matching_request {
            if let Ok(DynamicTextIoOutput::RequestCreated { path, .. }) = reply.result {
                self.queue_dynamic_text_request_cleanup(path, context.project_id);
            }
            return;
        }
        match reply.result {
            Err(error) => match context.kind {
                DynamicTextIoKind::LoadDraft => {
                    let io = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default);
                    io.load_in_flight = None;
                    if is_current_target {
                        io.load_failed_project_id = Some(context.project_id);
                        self.dynamic_text.error = Some(error);
                        self.dynamic_text.notice = None;
                    }
                }
                DynamicTextIoKind::SaveDraft => {
                    let io = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default);
                    io.draft_save_in_flight = None;
                    if self.dynamic_text.loaded_project_id == context.project_id {
                        self.dynamic_text.error = Some(format!(
                            "Le brouillon reste en mémoire, mais sa sauvegarde a échoué : {error}"
                        ));
                    }
                }
                DynamicTextIoKind::CreateRequest => {
                    let io = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default);
                    io.request_in_flight = None;
                    io.request_quality = None;
                    if is_current_target {
                        self.dynamic_text.error = Some(error);
                        self.dynamic_text.notice = None;
                    }
                }
                DynamicTextIoKind::SaveOutputs => {
                    self.dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default)
                        .outputs_in_flight = None;
                    if is_current_target {
                        self.dynamic_text.error = Some(error);
                        self.dynamic_text.notice = None;
                    }
                }
                DynamicTextIoKind::RegisterRender => {
                    let pending = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default)
                        .render_in_flight
                        .take();
                    if let Some((_, run, _)) = pending {
                        self.dynamic_text
                            .io
                            .get_or_insert_with(DynamicTextIoState::default)
                            .render_retry_run = Some((context.project_id.clone(), run));
                    }
                    if is_current_target {
                        self.dynamic_text.error = Some(error);
                        self.dynamic_text.notice = None;
                    }
                }
                DynamicTextIoKind::RemoveRequest => {
                    if is_current_target {
                        self.dynamic_text.error = Some(error);
                    }
                }
            },
            Ok(output) => match output {
                DynamicTextIoOutput::DraftLoaded { draft, artifacts } => {
                    let io = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default);
                    io.load_in_flight = None;
                    if is_current_target {
                        self.dynamic_text.draft = draft;
                        self.dynamic_text.artifacts = artifacts;
                        self.dynamic_text.loaded_project_id = context.project_id;
                        io.draft_revision = 0;
                        io.draft_persisted_revision = 0;
                        io.draft_save_pending = None;
                        io.load_failed_project_id = None;
                        self.dynamic_text.request_path = None;
                        self.dynamic_text.request_id.clear();
                        self.dynamic_text.preflight = None;
                        self.dynamic_text.error = None;
                        self.dynamic_text.notice = None;
                    }
                }
                DynamicTextIoOutput::DraftSaved => {
                    let io = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default);
                    io.draft_save_in_flight = None;
                    if self.dynamic_text.loaded_project_id == context.project_id
                        && io.draft_persisted_revision < context.draft_revision
                    {
                        io.draft_persisted_revision = context.draft_revision;
                        if io.draft_revision == context.draft_revision
                            && io.draft_save_pending.is_none()
                        {
                            self.dynamic_text.error = None;
                            self.dynamic_text.notice = Some(
                                "Brouillon Texte dynamique enregistré dans Desktop.".to_owned(),
                            );
                        }
                    }
                }
                DynamicTextIoOutput::RequestCreated { request_id, path } => {
                    let expected_quality = self
                        .dynamic_text
                        .io
                        .as_ref()
                        .and_then(|io| io.request_quality.clone());
                    let current_revision = self
                        .dynamic_text
                        .io
                        .as_ref()
                        .map(|io| io.draft_revision)
                        .unwrap_or_default();
                    let io = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default);
                    io.request_in_flight = None;
                    io.request_quality = None;
                    let valid = is_current_target
                        && current_revision == context.draft_revision
                        && expected_quality.as_deref() == Some(self.dynamic_text.quality.as_str());
                    if valid {
                        let script_id = "video.dynamic-text-preflight";
                        self.dynamic_text.request_path = Some(path.clone());
                        self.dynamic_text.request_id = request_id;
                        self.dynamic_text.preflight = None;
                        self.shell.module_action_id = script_id.to_owned();
                        self.scripts.selected_id = script_id.to_owned();
                        self.scripts.inputs.clear();
                        self.scripts
                            .inputs
                            .insert("requestPath".to_owned(), path.display().to_string());
                        self.scripts.plan = None;
                        self.dynamic_text.error = None;
                        self.dynamic_text.notice = Some("Demande versionnée créée pour le projet actif. Le précontrôle du moteur est maintenant disponible dans les actions allowlistées ci-dessous.".to_owned());
                    } else {
                        self.queue_dynamic_text_request_cleanup(path, context.project_id);
                    }
                }
                DynamicTextIoOutput::OutputsSaved { saved, refreshed } => {
                    self.dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default)
                        .outputs_in_flight = None;
                    if is_current_target {
                        match refreshed {
                            Ok((operations, artifacts)) => {
                                self.shell.operations = operations;
                                self.shell.artifacts = artifacts;
                                self.dynamic_text.artifacts = self
                                    .shell
                                    .artifacts
                                    .iter()
                                    .filter(|artifact| artifact.tool_id == "dynamic-text")
                                    .cloned()
                                    .collect();
                                self.dynamic_text.error = None;
                                self.dynamic_text.notice = Some(format!(
                                    "{} opération enregistrée avec le SRT et le manifeste dans le centre de résultats.",
                                    saved.operation.operation_id
                                ));
                            }
                            Err(error) => {
                                merge_dynamic_text_saved_outputs(self, saved);
                                self.dynamic_text.error = Some(format!(
                                    "Les sorties sont enregistrées, mais l’actualisation du centre de résultats a échoué : {error}"
                                ));
                            }
                        }
                    }
                }
                DynamicTextIoOutput::RenderRegistered {
                    operation_id,
                    refreshed,
                } => {
                    let pending = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default)
                        .render_in_flight
                        .take();
                    let Some((_, run, _)) = pending else {
                        return;
                    };
                    self.dynamic_text.registered_run_id = run
                        .get("runId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if let Some(io) = self.dynamic_text.io.as_mut() {
                        io.render_retry_run = None;
                    }
                    if is_current_target {
                        match refreshed {
                            Ok((operations, artifacts)) => {
                                self.shell.operations = operations;
                                self.shell.artifacts = artifacts;
                                self.dynamic_text.artifacts = self
                                    .shell
                                    .artifacts
                                    .iter()
                                    .filter(|artifact| artifact.tool_id == "dynamic-text")
                                    .cloned()
                                    .collect();
                                self.dynamic_text.error = None;
                            }
                            Err(error) => {
                                self.dynamic_text.error = Some(format!(
                                    "MP4 inscrit, mais l’actualisation des résultats a échoué : {error}"
                                ));
                            }
                        }
                        self.dynamic_text.notice = Some(format!(
                            "MP4 vérifié et inscrit dans l’opération {operation_id}."
                        ));
                        self.dynamic_text.request_path = None;
                        self.dynamic_text.request_id.clear();
                        self.dynamic_text.preflight = None;
                        if self.shell.module_action_id == "video.dynamic-text-render" {
                            self.shell.module_action_id.clear();
                            self.scripts.inputs.clear();
                            self.scripts.plan = None;
                        }
                    }
                }
                DynamicTextIoOutput::RenderRejected {
                    reason,
                    failure_recorded,
                    failure_record_error,
                    operations,
                } => {
                    let pending = self
                        .dynamic_text
                        .io
                        .get_or_insert_with(DynamicTextIoState::default)
                        .render_in_flight
                        .take();
                    let Some((_, run, completed)) = pending else {
                        return;
                    };
                    let run_id = run
                        .get("runId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if !completed && failure_recorded {
                        self.dynamic_text.registered_run_id = run_id;
                        if let Some(io) = self.dynamic_text.io.as_mut() {
                            io.render_retry_run = None;
                        }
                    } else if let Some(io) = self.dynamic_text.io.as_mut() {
                        io.render_retry_run = Some((context.project_id.clone(), run));
                    }
                    if is_current_target {
                        let mut error = format!("Enregistrement du rendu : {reason}");
                        if let Some(record_error) = failure_record_error {
                            error.push_str(&format!(
                                " · la consignation de l’échec a aussi échoué : {record_error}"
                            ));
                        }
                        self.dynamic_text.error = Some(error);
                        self.dynamic_text.notice = None;
                        if let Some(Ok(operations)) = operations {
                            self.shell.operations = operations;
                        }
                    }
                }
                DynamicTextIoOutput::RequestRemoved { path: _ } => {}
            },
        }
    }

    fn queue_dynamic_text_request_cleanup(&mut self, path: PathBuf, project_id: String) {
        if let Err(error) = self.enqueue_dynamic_text_io(
            DynamicTextIoKind::RemoveRequest,
            project_id,
            0,
            DynamicTextIoJob::RemoveRequest { path },
        ) {
            self.dynamic_text.error = Some(format!(
                "Le résultat périmé n’a pas été appliqué et sa demande ne peut pas être nettoyée : {error}"
            ));
        }
    }

    fn persist_dynamic_text_draft(&mut self) {
        let project_id = self.dynamic_text.loaded_project_id.clone();
        if project_id.is_empty() {
            return;
        }
        let serialized = match serde_json::to_string(&self.dynamic_text.draft) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.dynamic_text.error = Some(format!(
                    "Impossible de préparer le brouillon dynamique : {error}"
                ));
                return;
            }
        };
        let io = self
            .dynamic_text
            .io
            .get_or_insert_with(DynamicTextIoState::default);
        io.draft_revision = io.draft_revision.wrapping_add(1).max(1);
        io.draft_save_pending = Some((project_id, io.draft_revision, serialized));
        self.dynamic_text.error = None;
        self.flush_dynamic_text_draft_save();
    }

    fn save_dynamic_text_outputs(&mut self) {
        if self.shell.project_id.trim().is_empty() {
            self.dynamic_text.error = Some(
            "Sélectionne un projet natif avant d’enregistrer les résultats dans son historique."
                .to_owned(),
        );
            return;
        }
        if self
            .dynamic_text
            .io
            .as_ref()
            .is_some_and(|io| io.outputs_in_flight.is_some())
        {
            return;
        }
        let project_id = self.shell.project_id.clone();
        let revision = self
            .dynamic_text
            .io
            .as_ref()
            .map(|io| io.draft_revision)
            .unwrap_or_default();
        match self.enqueue_dynamic_text_io(
            DynamicTextIoKind::SaveOutputs,
            project_id,
            revision,
            DynamicTextIoJob::SaveOutputs {
                draft: self.dynamic_text.draft.clone(),
            },
        ) {
            Ok(context) => {
                self.dynamic_text
                    .io
                    .get_or_insert_with(DynamicTextIoState::default)
                    .outputs_in_flight = Some(context);
                self.dynamic_text.error = None;
                self.dynamic_text.notice =
                    Some("Enregistrement des sorties Texte dynamique dans Desktop…".to_owned());
            }
            Err(error) => self.dynamic_text.error = Some(error),
        }
    }

    fn dynamic_text_editor_panel(
        &mut self,
        ui: &mut egui::Ui,
        include_appearance: bool,
    ) -> (bool, bool) {
        let mut quality_changed = false;
        let mut changed = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading(if include_appearance {
                "Réglages du titre et du texte"
            } else {
                "Réglages"
            });

            ui.label("Qualité du MP4");
            egui::ComboBox::from_id_salt("native-dynamic-text-quality")
                .selected_text(if self.dynamic_text.quality == "final" {
                    "Rendu final · 1080 × 1920"
                } else {
                    "Aperçu · 540 × 960"
                })
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    quality_changed |= ui
                        .selectable_value(
                            &mut self.dynamic_text.quality,
                            "preview".to_owned(),
                            "Aperçu · 540 × 960",
                        )
                        .changed();
                    quality_changed |= ui
                        .selectable_value(
                            &mut self.dynamic_text.quality,
                            "final".to_owned(),
                            "Rendu final · 1080 × 1920",
                        )
                        .changed();
                });
            ui.small("30 fps · 9:16");

            ui.add_space(6.0);
            ui.label("Template");
            egui::ComboBox::from_id_salt("native-dynamic-text-template")
                .selected_text(self.dynamic_text.draft.template().name)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for template in crate::dynamic_text::TEMPLATES {
                        if ui
                            .selectable_label(
                                self.dynamic_text.draft.template_id == template.id,
                                template.name,
                            )
                            .clicked()
                        {
                            self.dynamic_text.draft.set_template(template.id);
                            changed = true;
                        }
                    }
                });
            ui.small(self.dynamic_text.draft.template().description);

            ui.add_space(6.0);
            ui.label("Titre du résultat");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut self.dynamic_text.draft.title)
                        .desired_width(ui.available_width()),
                )
                .changed();
            if include_appearance {
                ui.label("Texte à animer (maximum 5 000 caractères; jusqu’à 400 cues)");
            } else {
                ui.small("Texte à animer (maximum 5 000 caractères; jusqu’à 400 cues)");
            }
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut self.dynamic_text.draft.text)
                        .desired_rows(if include_appearance { 5 } else { 3 })
                        .desired_width(ui.available_width()),
                )
                .changed();
            ui.small(format!(
                "{} / 5 000 caractères",
                self.dynamic_text.draft.text.chars().count()
            ));

            if include_appearance {
                ui.separator();
                ui.label(egui::RichText::new("Rythme et apparence").strong());
                changed |= Self::dynamic_text_appearance_fields(ui, &mut self.dynamic_text.draft);
            }
        });
        (quality_changed, changed)
    }

    fn dynamic_text_appearance_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Rythme et apparence").strong());
            changed = Self::dynamic_text_appearance_fields(ui, &mut self.dynamic_text.draft);
        });
        changed
    }

    fn dynamic_text_appearance_fields(
        ui: &mut egui::Ui,
        draft: &mut crate::dynamic_text::Draft,
    ) -> bool {
        let mut changed = ui
            .add(
                egui::Slider::new(
                    &mut draft.duration_seconds,
                    crate::dynamic_text::MIN_DURATION_SECONDS
                        ..=crate::dynamic_text::MAX_DURATION_SECONDS,
                )
                .text("Durée (secondes)"),
            )
            .changed();
        changed |= ui
            .checkbox(&mut draft.show_progress, "Afficher la barre de progression")
            .changed();
        ui.horizontal_wrapped(|ui| {
            ui.label("Couleur accent");
            let mut accent = parse_hex_color(&draft.accent_color).unwrap_or(egui::Color32::WHITE);
            if ui.color_edit_button_srgba(&mut accent).changed() {
                draft.accent_color =
                    format!("#{:02x}{:02x}{:02x}", accent.r(), accent.g(), accent.b());
                changed = true;
            }
            ui.monospace(&draft.accent_color);
        });
        ui.small(format!(
            "Zone sûre : {} · maximum {} ligne(s)",
            draft.template().safe_zone,
            draft.template().max_lines
        ));
        changed
    }

    fn dynamic_text_preview_panel(&self, ui: &mut egui::Ui, compact: bool) {
        crate::ui_theme::media_preview(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading("Aperçu natif · 9:16");
                let template = self.dynamic_text.draft.template();
                let foreground =
                    parse_hex_color(template.primary_color).unwrap_or(egui::Color32::WHITE);
                let accent = parse_hex_color(&self.dynamic_text.draft.accent_color)
                    .unwrap_or(crate::ui_theme::success(ui));
                let max_stage_width = if compact { 148.0 } else { 240.0 };
                let stage_width = ui
                    .available_width()
                    .min(max_stage_width)
                    .clamp(112.0, 240.0);
                let stage_inner_width = stage_width - 24.0;
                let stage_inner_height = stage_width * (16.0 / 9.0) - 24.0;
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(8, 12, 14))
                    .stroke(egui::Stroke::new(
                        1.0,
                        ui.visuals().widgets.noninteractive.bg_stroke.color,
                    ))
                    .corner_radius(egui::CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(12, 12))
                    .show(ui, |ui| {
                        ui.set_max_width(stage_inner_width);
                        ui.set_min_size(egui::vec2(stage_inner_width, stage_inner_height));
                        ui.vertical_centered(|ui| {
                            ui.add_space(stage_width * 0.44);
                            ui.colored_label(accent, &self.dynamic_text.draft.title);
                            ui.add_space(stage_width * 0.07);
                            ui.colored_label(
                                foreground,
                                self.dynamic_text
                                    .draft
                                    .cues
                                    .first()
                                    .map(|cue| cue.text.as_str())
                                    .unwrap_or("Le texte apparaîtra ici."),
                            );
                            ui.add_space(stage_width * 0.13);
                            if self.dynamic_text.draft.show_progress {
                                ui.add(
                                    egui::ProgressBar::new(0.35)
                                        .desired_width(stage_inner_width.min(200.0))
                                        .text(egui::RichText::new("Aperçu de progression").small()),
                                );
                            }
                        });
                    });
                ui.small(format!(
                    "{} · {} fps · {}",
                    template.name,
                    crate::dynamic_text::FPS,
                    if template.capcut_editable {
                        "CapCut éditable"
                    } else {
                        "effet MP4"
                    }
                ));
                ui.small("Aperçu statique des réglages; le MP4 apparaît après le rendu confirmé.");
            });
        });
    }

    fn dynamic_text_controls_and_outputs(&mut self, ui: &mut egui::Ui, render_active: bool) {
        let preflight = self.dynamic_text.draft.preflight();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new(if preflight.ready {
                    "Précontrôle prêt"
                } else {
                    "Précontrôle bloquant"
                })
                .strong(),
            );
            ui.label(format!(
                "{} mot(s) · environ {} ligne(s) · {} seconde(s)",
                preflight.word_count,
                preflight.estimated_lines,
                self.dynamic_text.draft.duration_seconds
            ));
            for blocker in &preflight.blockers {
                ui.colored_label(crate::ui_theme::error(ui), blocker);
            }
            for warning in &preflight.warnings {
                ui.colored_label(crate::ui_theme::warning(ui), warning);
            }
            ui.small(
                "Le domaine garde la limite de durée et la distribution des mots du module web.",
            );
        });
        ui.collapsing(
            format!(
                "Cues synchronisés · {} mot(s)",
                self.dynamic_text.draft.cues.len()
            ),
            |ui| {
                egui::ScrollArea::vertical()
                    .max_height(190.0)
                    .show(ui, |ui| {
                        egui::Grid::new("native-dynamic-text-cues")
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("Début");
                                ui.strong("Durée");
                                ui.strong("Rôle");
                                ui.strong("Texte");
                                ui.end_row();
                                for cue in &self.dynamic_text.draft.cues {
                                    ui.monospace(format!(
                                        "{:.2} s",
                                        cue.start_us as f64 / 1_000_000.0
                                    ));
                                    ui.monospace(format!(
                                        "{:.2} s",
                                        cue.duration_us as f64 / 1_000_000.0
                                    ));
                                    ui.label(&cue.role);
                                    ui.label(&cue.text);
                                    ui.end_row();
                                }
                            });
                    });
            },
        );
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Exports").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copier le SRT").clicked() {
                    ui.ctx().copy_text(self.dynamic_text.draft.srt());
                }
                if ui.button("Copier le manifeste JSON").clicked() {
                    ui.ctx().copy_text(
                        serde_json::to_string_pretty(&self.dynamic_text.draft.manifest())
                            .unwrap_or_default(),
                    );
                }
            });
            if ui
                .add_enabled(
                    preflight.ready
                        && !self.shell.project_id.is_empty()
                        && !self
                            .dynamic_text
                            .io
                            .as_ref()
                            .is_some_and(|io| io.outputs_in_flight.is_some()),
                    egui::Button::new("Enregistrer SRT + manifeste dans les résultats"),
                )
                .clicked()
            {
                self.save_dynamic_text_outputs();
            }
            if ui
                .add_enabled(
                    preflight.ready
                        && !self.shell.project_id.is_empty()
                        && !render_active
                        && !self
                            .dynamic_text
                            .io
                            .as_ref()
                            .is_some_and(|io| io.request_in_flight.is_some()),
                    egui::Button::new("Créer la demande et préparer le précontrôle du MP4"),
                )
                .clicked()
            {
                self.prepare_dynamic_text_render_request();
            }
            if self
                .dynamic_text
                .io
                .as_ref()
                .is_some_and(|io| io.request_in_flight.is_some())
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Écriture de la demande en arrière-plan…");
                });
            }
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Rendu MP4").strong());
            if let Some(path) = &self.dynamic_text.request_path {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Demande liée au draft affiché :");
                    ui.monospace(path.display().to_string());
                    if ui.small_button("Copier le chemin").clicked() {
                        ui.ctx().copy_text(path.display().to_string());
                    }
                });
            } else {
                ui.label(
                    "La demande de rendu sera créée depuis le draft courant et son projectId natif.",
                );
            }
            if let Some(preflight) = &self.dynamic_text.preflight {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(crate::ui_theme::success(ui), "Précontrôle moteur réussi");
                    if let Some(disk) = preflight.get("disk") {
                        ui.label(format!(
                            "Disque : {} Mio libres; estimation d’admission {} Mio.",
                            disk.get("availableMiB")
                                .and_then(Value::as_u64)
                                .unwrap_or(0),
                            disk.get("requiredFreeMiB")
                                .and_then(Value::as_u64)
                                .unwrap_or(0)
                        ));
                    }
                });
                if ui.button("Préparer le plan de rendu allowlisté…").clicked() {
                    self.prepare_dynamic_text_render_action();
                }
            } else if self.dynamic_text.request_path.is_some() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Termine le précontrôle de l’action ci-dessous avant de préparer le rendu.",
                );
            }
            ui.small("Le rendu final demande une confirmation Desktop et le bail partagé heavy-render. Les seuils de disque et de ressources sont des estimations; aucun pic matériel n’est encore mesuré.");
        });
    }

    fn apply_dynamic_text_editor_changes(&mut self, quality_changed: bool, changed: bool) {
        if quality_changed {
            self.dynamic_text.request_path = None;
            self.dynamic_text.request_id.clear();
            self.dynamic_text.preflight = None;
            self.dynamic_text.error = None;
            if matches!(
                self.shell.module_action_id.as_str(),
                "video.dynamic-text-preflight" | "video.dynamic-text-render"
            ) {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
            }
        }
        if changed {
            self.dynamic_text.draft.title =
                self.dynamic_text.draft.title.chars().take(160).collect();
            self.dynamic_text.draft.refresh_cues();
            self.persist_dynamic_text_draft();
            self.dynamic_text.request_path = None;
            self.dynamic_text.request_id.clear();
            self.dynamic_text.preflight = None;
            self.dynamic_text.error = None;
            if matches!(
                self.shell.module_action_id.as_str(),
                "video.dynamic-text-preflight" | "video.dynamic-text-render"
            ) {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
            }
        }
    }

    pub(super) fn dynamic_text_module_screen(&mut self, ui: &mut egui::Ui) {
        self.poll_dynamic_text_io(ui.ctx());
        self.ensure_dynamic_text_draft_loaded();
        let project_id = dynamic_text_project_id(&self.shell.project_id);
        if self.dynamic_text.loaded_project_id != project_id {
            let dirty = self.dynamic_text.io.as_ref().is_some_and(|io| {
                io.draft_revision > io.draft_persisted_revision
                    && !self.dynamic_text.loaded_project_id.is_empty()
            });
            ui.heading("Texte dynamique");
            crate::ui_theme::workspace_panel(ui, |ui| {
                if dirty {
                    ui.label(format!(
                        "Le brouillon chargé pour {} n’est pas encore durable; le nouveau projet n’est pas chargé pour préserver son contenu.",
                        self.dynamic_text.loaded_project_id
                    ));
                    let save_pending = self.dynamic_text.io.as_ref().is_some_and(|io| {
                        io.draft_save_in_flight.is_some() || io.draft_save_pending.is_some()
                    });
                    if save_pending {
                        ui.spinner();
                        ui.label("Sauvegarde du brouillon en arrière-plan…");
                    } else if ui
                        .button("Réessayer la sauvegarde du brouillon précédent")
                        .clicked()
                    {
                        self.retry_dynamic_text_draft_save();
                    }
                } else {
                    let load_failed = self.dynamic_text.io.as_ref().is_some_and(|io| {
                        io.load_failed_project_id.as_deref() == Some(project_id.as_str())
                    });
                    ui.label(format!("Chargement des données du projet {project_id}…"));
                    if load_failed && ui.button("Réessayer le chargement").clicked() {
                        if let Some(io) = self.dynamic_text.io.as_mut() {
                            io.load_failed_project_id = None;
                        }
                    }
                }
                if let Some(error) = &self.dynamic_text.error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
            return;
        }
        ui.heading("Texte dynamique");
        ui.label(
            "Cues synchronisés, vérification de la zone sûre, sous-titres SRT et manifeste JSON.",
        );
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Contexte du projet").strong());
                if let Some(project) = &active_project {
                    ui.label(format!(
                        "{} · révision {} · source {}",
                        project.title, project.current_revision, project.source
                    ));
                }
                if ui.button("Changer le projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    self.shell.project_id.as_str()
                }
            ));
            ui.label(format!(
                "draftId CapCut : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    self.shell.draft_id.as_str()
                }
            ));
        });

        let render_active = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("video.dynamic-text-render")
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let wide_layout = ui.available_width() >= 1120.0;
        if wide_layout {
            ui.columns(3, |columns| {
                let (quality_changed, changed) =
                    self.dynamic_text_editor_panel(&mut columns[0], true);
                self.apply_dynamic_text_editor_changes(quality_changed, changed);
                self.dynamic_text_preview_panel(&mut columns[1], false);
                self.dynamic_text_controls_and_outputs(&mut columns[2], render_active);
            });
        } else {
            ui.columns(2, |columns| {
                let (quality_changed, changed) =
                    self.dynamic_text_editor_panel(&mut columns[0], false);
                self.apply_dynamic_text_editor_changes(quality_changed, changed);
                self.dynamic_text_preview_panel(&mut columns[1], true);
            });
            let appearance_changed = self.dynamic_text_appearance_panel(ui);
            self.apply_dynamic_text_editor_changes(false, appearance_changed);
            self.dynamic_text_controls_and_outputs(ui, render_active);
        }
        if !self.dynamic_text.artifacts.is_empty() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Résultats enregistrés").strong());
                for artifact in self.dynamic_text.artifacts.clone() {
                    self.module_artifact_actions(ui, &artifact);
                }
            });
        }
        self.artifact_video_preview_screen(ui);
        if let Some(error) = &self.dynamic_text.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.dynamic_text.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        let draft_dirty = self
            .dynamic_text
            .io
            .as_ref()
            .is_some_and(|io| io.draft_revision > io.draft_persisted_revision);
        let draft_save_pending =
            self.dynamic_text.io.as_ref().is_some_and(|io| {
                io.draft_save_in_flight.is_some() || io.draft_save_pending.is_some()
            });
        if draft_dirty {
            if draft_save_pending {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Brouillon non durable : sauvegarde en arrière-plan…");
                });
            } else if ui
                .small_button("Réessayer la sauvegarde du brouillon")
                .clicked()
            {
                self.retry_dynamic_text_draft_save();
            }
        }
        if self
            .dynamic_text
            .io
            .as_ref()
            .and_then(|io| io.render_retry_run.as_ref())
            .is_some_and(|(project_id, _)| project_id == &self.shell.project_id)
            && ui
                .small_button("Réessayer l’inscription du rendu MP4")
                .clicked()
        {
            self.retry_dynamic_text_render_registration();
        }
        self.render_module_action_form(ui, "dynamic-text");
    }
}
