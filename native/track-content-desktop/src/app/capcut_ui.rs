//! CapCut audit, transition review, and project editing UI.

use super::{
    ArtifactRecord, BTreeMap, Database, Digest, Instant, OpenOptions, OperationRecord, PathBuf,
    Screen, Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value, Write, egui, format_duration,
    format_timestamp, json, local_desktop_artifact_path, parse_run_timestamp_ms,
    script_stdout_json,
};
use std::any::Any;
use std::collections::VecDeque;
use std::future::Future;
use std::io::Read;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::task::{Context, Poll, Wake, Waker};

const CAPCUT_TRANSITION_REPORT_MAX_BYTES: u64 = 32 * 1024 * 1024;
const CAPCUT_PREVIEW_IMAGE_MAX_BYTES: u64 = 10 * 1024 * 1024;
const CAPCUT_PREVIEW_IMAGE_MAX_PIXELS: u64 = 24_000_000;
const CAPCUT_TEMPLATE_JSON_MAX_BYTES: u64 = 1024 * 1024;
const CAPCUT_CUT_NOTES_JSON_MAX_BYTES: u64 = 4 * 1024 * 1024;
const CAPCUT_IO_QUEUE_MAX_JOBS: usize = 64;

pub(super) type CapCutIoPayload = Box<dyn Any + Send>;
type CapCutIoWork = Arc<dyn Fn() -> Result<CapCutIoPayload, String> + Send + Sync>;

struct CapCutIoReply {
    id: u64,
    project_id: String,
    generation: u64,
    operation: String,
    result: Result<CapCutIoPayload, String>,
}

#[derive(Clone)]
pub(super) enum CapCutDialogIntent {
    ImportTemplates,
    ExportTemplates {
        raw: String,
        count: usize,
    },
    ExportAuditReport {
        raw: String,
    },
    MotionImportMedia {
        kind: &'static str,
        slot_index: Option<usize>,
    },
    MotionExportMedia {
        media_id: String,
    },
}

impl CapCutDialogIntent {
    fn label(&self) -> &'static str {
        match self {
            Self::ImportTemplates => "import de templates",
            Self::ExportTemplates { .. } => "export de templates",
            Self::ExportAuditReport { .. } => "export du rapport",
            Self::MotionImportMedia { .. } => "import de média Motion",
            Self::MotionExportMedia { .. } => "export de média Motion",
        }
    }
}

struct CapCutDialogReply {
    id: u64,
    project_id: String,
    generation: u64,
    intent: CapCutDialogIntent,
    selected: Option<Vec<PathBuf>>,
}

struct PendingCapCutDialog {
    id: u64,
    project_id: String,
    generation: u64,
    intent: CapCutDialogIntent,
    receiver: Receiver<CapCutDialogReply>,
}

struct PendingCapCutIo {
    id: u64,
    project_id: String,
    generation: u64,
    operation: String,
    work: CapCutIoWork,
    receiver: Option<Receiver<CapCutIoReply>>,
    error: Option<String>,
}

struct CapCutHistorySnapshot {
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
}

struct CapCutSettingsLoaded {
    templates_raw: Option<String>,
    notes_scope: String,
    notes_raw: Option<String>,
}

struct CapCutAuditPersisted {
    history: CapCutHistorySnapshot,
    path: PathBuf,
    report: Value,
}

struct CapCutTransitionPersisted {
    history: CapCutHistorySnapshot,
    report: Option<Value>,
    status: String,
    error: Option<String>,
    artifact_path: Option<PathBuf>,
}

struct CapCutPreviewPersisted {
    history: CapCutHistorySnapshot,
    cut: u64,
    paths: Option<(PathBuf, PathBuf)>,
    error: Option<String>,
}

/// CapCut-only IO queue. Failed work remains available for an explicit retry;
/// successful replies are applied only to the project generation that asked.
pub(super) struct CapCutIoState {
    generation: u64,
    project_id: String,
    draft_id: String,
    next_id: u64,
    pending: Option<PendingCapCutIo>,
    queued: VecDeque<PendingCapCutIo>,
    dialog: Option<PendingCapCutDialog>,
    dialog_error: Option<String>,
    queue_error: Option<String>,
}

impl Default for CapCutIoState {
    fn default() -> Self {
        Self {
            generation: 0,
            project_id: String::new(),
            draft_id: String::new(),
            next_id: 1,
            pending: None,
            queued: VecDeque::new(),
            dialog: None,
            dialog_error: None,
            queue_error: None,
        }
    }
}

impl CapCutIoState {
    fn bind_context(&mut self, project_id: &str, draft_id: &str) {
        if self.project_id != project_id || self.draft_id != draft_id {
            self.project_id = project_id.to_owned();
            self.draft_id = draft_id.to_owned();
            self.generation = self.generation.wrapping_add(1).max(1);
            self.queue_error = None;
            let generation = self.generation;
            if self.pending.as_ref().is_some_and(|pending| {
                pending.generation != generation
                    && capcut_operation_is_read_only(&pending.operation)
            }) {
                self.pending.take();
            }
            self.queued.retain(|pending| {
                pending.generation == generation
                    || !capcut_operation_is_read_only(&pending.operation)
            });
        }
    }

    fn next_job(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    fn release_stale_read_failure(&mut self, id: u64, current: bool, operation: &str) -> bool {
        if current || !capcut_operation_is_read_only(operation) {
            return false;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.id == id)
        {
            self.pending.take();
            true
        } else {
            false
        }
    }

    fn retain_failure(&mut self, id: u64, error: String) {
        if let Some(pending) = self.pending.as_mut().filter(|pending| pending.id == id) {
            pending.receiver = None;
            pending.error = Some(error);
        }
    }
}

impl TrackContentApp {
    pub(super) fn activate_capcut_io_project(&mut self) {
        self.capcut
            .io
            .bind_context(&self.shell.project_id, &self.shell.draft_id);
        self.start_next_capcut_io_attempt();
    }

    pub(super) fn queue_capcut_io<F>(
        &mut self,
        operation: impl Into<String>,
        project_id: impl Into<String>,
        work: F,
    ) -> bool
    where
        F: Fn() -> Result<CapCutIoPayload, String> + Send + Sync + 'static,
    {
        let operation = operation.into();
        let project_id = project_id.into();
        self.capcut
            .io
            .bind_context(&self.shell.project_id, &self.shell.draft_id);
        self.start_next_capcut_io_attempt();
        let generation = self.capcut.io.generation;
        let coalesce = matches!(
            operation.as_str(),
            "capcut.templates.loaded"
                | "capcut.preview.textures"
                | "capcut.audit.revealed"
                | "motion.draft.loaded"
        );
        if coalesce
            && self.capcut.io.pending.as_ref().is_some_and(|pending| {
                pending.operation == operation
                    && pending.project_id == project_id
                    && pending.generation == generation
            })
        {
            return true;
        }
        if coalesce
            && self.capcut.io.queued.iter().any(|pending| {
                pending.operation == operation
                    && pending.project_id == project_id
                    && pending.generation == generation
            })
        {
            return true;
        }
        let id = self.capcut.io.next_job();
        if !capcut_io_queue_can_accept(
            self.capcut.io.pending.is_some(),
            self.capcut.io.queued.len(),
        ) {
            self.capcut.io.queue_error = Some(format!(
                "La file CapCut est pleine (maximum {CAPCUT_IO_QUEUE_MAX_JOBS} opérations). Attends la fin des opérations en cours, puis relance l’action."
            ));
            return false;
        }
        self.capcut.io.queue_error = None;
        let job = PendingCapCutIo {
            id,
            project_id,
            generation,
            operation,
            work: Arc::new(work),
            receiver: None,
            error: None,
        };
        if self.capcut.io.pending.is_some() {
            self.capcut.io.queued.push_back(job);
        } else {
            self.capcut.io.pending = Some(job);
            self.start_capcut_io_attempt();
        }
        true
    }

    fn start_next_capcut_io_attempt(&mut self) {
        if self.capcut.io.pending.is_none() {
            self.capcut.io.pending = self.capcut.io.queued.pop_front();
            self.start_capcut_io_attempt();
        }
    }

    fn start_capcut_io_attempt(&mut self) {
        let Some(pending) = self.capcut.io.pending.as_mut() else {
            return;
        };
        if pending.receiver.is_some() {
            return;
        }
        let id = pending.id;
        let project_id = pending.project_id.clone();
        let generation = pending.generation;
        let operation = pending.operation.clone();
        let work = Arc::clone(&pending.work);
        let (sender, receiver) = mpsc::sync_channel(1);
        match std::thread::Builder::new()
            .name(format!("capcut-io-{id}"))
            .spawn(move || {
                let reply = CapCutIoReply {
                    id,
                    project_id,
                    generation,
                    operation,
                    result: work(),
                };
                let _ = sender.send(reply);
            }) {
            Ok(_) => {
                pending.receiver = Some(receiver);
                pending.error = None;
            }
            Err(error) => {
                pending.error = Some(format!("Impossible de démarrer le worker CapCut : {error}"))
            }
        }
    }

    pub(super) fn open_capcut_file_dialog<F>(
        &mut self,
        intent: CapCutDialogIntent,
        future: F,
        ctx: egui::Context,
    ) where
        F: Future<Output = Option<Vec<PathBuf>>> + Send + 'static,
    {
        self.activate_capcut_io_project();
        if self.capcut.io.dialog.is_some() {
            self.capcut.io.dialog_error = Some(
                "Un sélecteur de fichiers CapCut est déjà ouvert. Fermez-le ou annulez-le avant d’en ouvrir un autre."
                    .to_owned(),
            );
            return;
        }
        self.capcut.io.dialog_error = None;
        let id = self.capcut.io.next_job();
        let project_id = self.shell.project_id.clone();
        let generation = self.capcut.io.generation;
        let intent_for_reply = intent.clone();
        let thread_project_id = project_id.clone();
        let thread_intent = intent.clone();
        let dialog_ctx = ctx.clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let (sender, receiver) = mpsc::sync_channel(1);
        let spawn_result = std::thread::Builder::new()
            .name(format!("capcut-dialog-{id}"))
            .spawn(move || {
                let selected = block_on_capcut_dialog(future);
                let _ = sender.send(CapCutDialogReply {
                    id,
                    project_id: thread_project_id,
                    generation,
                    intent: thread_intent,
                    selected,
                });
                dialog_ctx.request_repaint();
            });
        if let Err(error) = spawn_result {
            self.capcut.io.dialog_error = Some(format!(
                "Impossible de démarrer le sélecteur de fichiers pour {} : {error}. Relancez l’action depuis son bouton.",
                intent.label()
            ));
            return;
        }
        self.capcut.io.dialog = Some(PendingCapCutDialog {
            id,
            project_id,
            generation,
            intent: intent_for_reply,
            receiver,
        });
    }

    fn poll_capcut_file_dialog(&mut self, ctx: &egui::Context) {
        let received = self
            .capcut
            .io
            .dialog
            .as_ref()
            .map(|dialog| dialog.receiver.try_recv());
        let Some(received) = received else {
            return;
        };
        match received {
            Ok(reply) => {
                let Some(pending) = self.capcut.io.dialog.take() else {
                    return;
                };
                if !capcut_dialog_reply_matches(&pending, &reply) {
                    self.capcut.io.dialog_error = Some(
                        "La réponse du sélecteur CapCut ne correspond pas à la demande active. Relancez l’action depuis son bouton."
                            .to_owned(),
                    );
                    return;
                }
                let current = capcut_dialog_reply_is_current(
                    &reply,
                    &self.shell.project_id,
                    &self.capcut.io.project_id,
                    self.capcut.io.generation,
                );
                let intent_label = reply.intent.label();
                let reply_project_id = reply.project_id.clone();
                self.capcut.io.dialog_error = None;
                if current {
                    if let Some(paths) = reply.selected.filter(|paths| !paths.is_empty()) {
                        self.complete_capcut_file_dialog(reply.intent, paths);
                    }
                } else {
                    self.capcut.io.dialog_error = Some(format!(
                        "Le projet a changé pendant le sélecteur de fichiers {} · projet {}. Aucun fichier n’a été importé ni exporté; relancez l’action pour le projet actif.",
                        intent_label, reply_project_id,
                    ));
                }
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                if let Some(dialog) = self.capcut.io.dialog.take() {
                    self.capcut.io.dialog_error = Some(format!(
                        "Le sélecteur CapCut s’est arrêté avant de répondre pour {} · projet {}. Relancez l’action depuis son bouton.",
                        dialog.intent.label(),
                        dialog.project_id,
                    ));
                }
            }
        }
    }

    fn complete_capcut_file_dialog(&mut self, intent: CapCutDialogIntent, paths: Vec<PathBuf>) {
        match intent {
            CapCutDialogIntent::ImportTemplates => {
                if let Some(path) = paths.into_iter().next() {
                    self.import_capcut_templates(path);
                }
            }
            CapCutDialogIntent::ExportTemplates { raw, count } => {
                if let Some(path) = paths.into_iter().next() {
                    self.export_capcut_templates(path, raw, count);
                }
            }
            CapCutDialogIntent::ExportAuditReport { raw } => {
                if let Some(path) = paths.into_iter().next() {
                    self.export_capcut_report_copy(path, raw);
                }
            }
            motion_intent => self.complete_motion_template_dialog(motion_intent, paths),
        }
    }

    fn retry_capcut_io(&mut self) {
        let Some(pending) = self.capcut.io.pending.as_mut() else {
            return;
        };
        if pending.error.is_none() || pending.receiver.is_some() {
            return;
        }
        pending.error = None;
        self.start_capcut_io_attempt();
    }

    pub(super) fn poll_capcut_io(&mut self, ctx: &egui::Context) {
        self.poll_capcut_file_dialog(ctx);
        let received = self
            .capcut
            .io
            .pending
            .as_ref()
            .and_then(|pending| pending.receiver.as_ref())
            .map(Receiver::try_recv);
        let Some(received) = received else {
            return;
        };
        match received {
            Ok(reply) => {
                let matches_pending = self
                    .capcut
                    .io
                    .pending
                    .as_ref()
                    .is_some_and(|pending| capcut_io_reply_matches(pending, &reply));
                if !matches_pending {
                    self.capcut.io.retain_failure(
                        reply.id,
                        "Réponse du worker CapCut incohérente.".to_owned(),
                    );
                    return;
                }
                let current = capcut_io_reply_is_current(
                    &reply,
                    &self.shell.project_id,
                    &self.capcut.io.project_id,
                    self.capcut.io.generation,
                ) && self
                    .capcut
                    .io
                    .pending
                    .as_ref()
                    .is_some_and(|pending| pending.generation == reply.generation);
                match reply.result {
                    Err(error) => {
                        if self.capcut.io.release_stale_read_failure(
                            reply.id,
                            current,
                            &reply.operation,
                        ) {
                            self.start_next_capcut_io_attempt();
                        } else {
                            self.capcut.io.retain_failure(reply.id, error);
                        }
                    }
                    Ok(payload) => {
                        self.capcut.io.pending.take().expect("pending vérifié");
                        self.start_next_capcut_io_attempt();
                        if current {
                            if reply.operation.starts_with("motion.") {
                                self.workspaces.motion_template_workspace.error = None;
                                self.complete_motion_template_io(&reply.operation, payload, ctx);
                            } else {
                                self.complete_capcut_ui_io(&reply.operation, payload, ctx);
                            }
                        }
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100))
            }
            Err(TryRecvError::Disconnected) => {
                let error =
                    "Le worker CapCut s’est arrêté avant de confirmer son écriture.".to_owned();
                if let Some(id) = self.capcut.io.pending.as_ref().map(|pending| pending.id) {
                    self.capcut.io.retain_failure(id, error.clone());
                }
            }
        }
    }

    fn complete_capcut_ui_io(
        &mut self,
        operation: &str,
        payload: CapCutIoPayload,
        ctx: &egui::Context,
    ) {
        match operation {
            "capcut.audit.saved" => {
                let Ok(saved) = payload.downcast::<CapCutAuditPersisted>() else {
                    self.capcut.audit_error =
                        Some("Réponse de sauvegarde d’audit CapCut invalide.".to_owned());
                    return;
                };
                self.shell.operations = saved.history.operations;
                self.shell.artifacts = saved.history.artifacts;
                self.capcut.audit_report_path = Some(saved.path);
                self.capcut.audit_report = Some(saved.report);
                self.capcut.audit_notice =
                    Some("Audit CapCut enregistré dans Opérations et résultats.".to_owned());
                self.capcut.audit_error = None;
            }
            "capcut.audit.failed" | "capcut.preview.failed" => {
                let Ok(history) = payload.downcast::<CapCutHistorySnapshot>() else {
                    self.capcut.audit_error =
                        Some("Réponse d’historique CapCut invalide.".to_owned());
                    return;
                };
                self.shell.operations = history.operations;
                self.shell.artifacts = history.artifacts;
            }
            "capcut.transition.saved" => {
                let Ok(saved) = payload.downcast::<CapCutTransitionPersisted>() else {
                    self.capcut.audit_error =
                        Some("Réponse d’enregistrement des transitions invalide.".to_owned());
                    return;
                };
                self.shell.operations = saved.history.operations;
                self.shell.artifacts = saved.history.artifacts;
                if let Some(report) = saved.report {
                    self.capcut.audit_report = Some(report);
                }
                if saved.status == "completed" {
                    self.capcut.audit_notice = Some("Action de transitions terminée, vérifiée et enregistrée dans Opérations et résultats.".to_owned());
                    self.capcut.audit_error = None;
                } else if let Some(error) = saved.error {
                    self.capcut.audit_error = Some(format!(
                        "{error} L’opération est visible dans l’historique."
                    ));
                }
                let _ = saved.artifact_path;
            }
            "capcut.preview.saved" => {
                let Ok(saved) = payload.downcast::<CapCutPreviewPersisted>() else {
                    self.capcut.preview_error =
                        Some("Réponse d’enregistrement de l’aperçu invalide.".to_owned());
                    return;
                };
                self.shell.operations = saved.history.operations;
                self.shell.artifacts = saved.history.artifacts;
                if let Some((before, after)) = saved.paths {
                    self.capcut.preview_paths = Some((saved.cut, before, after));
                    self.capcut.preview_textures = None;
                    self.capcut.preview_error = None;
                    self.capcut.audit_notice = Some(format!(
                        "Aperçus avant/après du raccord {} créés, vérifiés et enregistrés dans Opérations et résultats.",
                        saved.cut
                    ));
                } else {
                    self.capcut.preview_error = saved.error;
                }
            }
            "capcut.preview.textures" => {
                let Ok(images) = payload.downcast::<(u64, egui::ColorImage, egui::ColorImage)>()
                else {
                    self.capcut.preview_error =
                        Some("Réponse de lecture des aperçus CapCut invalide.".to_owned());
                    return;
                };
                let (cut, before, after) = *images;
                self.capcut.preview_textures = Some((
                    cut,
                    ctx.load_texture(
                        format!("capcut-cut-{cut}-before"),
                        before,
                        egui::TextureOptions::LINEAR,
                    ),
                    ctx.load_texture(
                        format!("capcut-cut-{cut}-after"),
                        after,
                        egui::TextureOptions::LINEAR,
                    ),
                ));
            }
            "capcut.templates.loaded" => {
                let Ok(loaded) = payload.downcast::<CapCutSettingsLoaded>() else {
                    self.capcut.audit_error =
                        Some("Réponse de chargement des données CapCut invalide.".to_owned());
                    return;
                };
                self.capcut.templates_loaded = true;
                if let Some(raw) = loaded.templates_raw.as_deref() {
                    match crate::capcut_workspace::parse_stored_templates(raw) {
                        Ok(templates) => self.capcut.templates = templates,
                        Err(error) => {
                            self.capcut.audit_error = Some(error);
                            return;
                        }
                    }
                }
                if self.capcut.notes_scope == loaded.notes_scope {
                    match loaded.notes_raw.as_deref() {
                        Some(raw) => match serde_json::from_str::<BTreeMap<u64, String>>(raw) {
                            Ok(notes) => {
                                self.capcut.cut_notes = notes;
                                self.capcut.cut_note = self
                                    .capcut
                                    .cut_notes
                                    .get(&self.capcut.cut_selected)
                                    .cloned()
                                    .unwrap_or_default();
                            }
                            Err(error) => {
                                self.capcut.audit_error = Some(format!(
                                    "Les remarques CapCut locales sont illisibles : {error}"
                                ))
                            }
                        },
                        None => {}
                    }
                }
            }
            "capcut.templates.saved" => {
                let Ok(templates) =
                    payload.downcast::<Vec<crate::capcut_workspace::CapcutTransitionTemplate>>()
                else {
                    self.capcut.audit_error =
                        Some("Réponse de sauvegarde des templates CapCut invalide.".to_owned());
                    return;
                };
                if self.capcut.templates == *templates {
                    self.capcut.templates = *templates;
                    self.capcut.audit_error = None;
                    self.capcut.audit_notice =
                        Some("Templates CapCut enregistrés sur cet ordinateur.".to_owned());
                } else {
                    self.save_capcut_templates();
                }
            }
            "capcut.notes.saved" => {
                let Ok(saved) = payload.downcast::<(String, String, u64)>() else {
                    self.capcut.audit_error =
                        Some("Réponse de sauvegarde de la remarque CapCut invalide.".to_owned());
                    return;
                };
                let (scope, raw, cut) = *saved;
                if self.capcut.notes_scope == scope {
                    match serde_json::from_str::<BTreeMap<u64, String>>(&raw) {
                        Ok(notes) => {
                            self.capcut.cut_notes = notes;
                            let current_value = self.capcut.cut_note.trim();
                            let durable_value = self
                                .capcut
                                .cut_notes
                                .get(&self.capcut.cut_selected)
                                .map(String::as_str)
                                .unwrap_or_default();
                            if current_value != durable_value {
                                self.save_capcut_cut_note();
                                return;
                            }
                        }
                        Err(error) => {
                            self.capcut.audit_error = Some(format!(
                                "La remarque sauvegardée ne peut pas être relue : {error}"
                            ))
                        }
                    }
                    self.capcut.audit_notice = Some(format!(
                        "Remarque du raccord {cut} enregistrée pour ce projet et ce brouillon."
                    ));
                    self.capcut.audit_error = None;
                }
            }
            "capcut.templates.imported" => {
                let Ok(imported) = payload.downcast::<(
                    Vec<crate::capcut_workspace::CapcutTransitionTemplate>,
                    PathBuf,
                )>() else {
                    self.capcut.audit_error =
                        Some("Réponse d’import des templates CapCut invalide.".to_owned());
                    return;
                };
                let (templates, path) = *imported;
                self.capcut.templates = templates;
                self.capcut.audit_notice =
                    Some(format!("Templates importés depuis {}.", path.display()));
            }
            "capcut.templates.exported" => {
                let Ok(exported) = payload.downcast::<(usize, PathBuf)>() else {
                    self.capcut.audit_error =
                        Some("Réponse d’export des templates CapCut invalide.".to_owned());
                    return;
                };
                let (count, path) = *exported;
                self.capcut.audit_notice = Some(format!(
                    "{count} template(s) exporté(s) : {}",
                    path.display()
                ));
            }
            "capcut.audit.exported" => {
                let Ok(path) = payload.downcast::<PathBuf>() else {
                    self.capcut.audit_error =
                        Some("Réponse d’export du rapport CapCut invalide.".to_owned());
                    return;
                };
                self.capcut.audit_notice =
                    Some(format!("Rapport JSON exporté : {}", path.display()));
            }
            "capcut.audit.revealed" => {
                let Ok(result) = payload.downcast::<Result<PathBuf, String>>() else {
                    self.capcut.audit_error =
                        Some("Réponse d’ouverture du rapport CapCut invalide.".to_owned());
                    return;
                };
                match *result {
                    Ok(path) => {
                        self.capcut.audit_notice = Some(format!(
                            "Explorateur lancé pour le rapport CapCut : {}",
                            path.display()
                        ));
                        self.capcut.audit_error = None;
                    }
                    Err(error) => {
                        self.capcut.audit_error = Some(format!(
                            "{error} Clique sur « Ouvrir le rapport enregistré » pour réessayer."
                        ));
                    }
                }
            }
            _ => {
                self.capcut.audit_error =
                    Some(format!("Réponse CapCut non prise en charge : {operation}"))
            }
        }
    }

    pub(super) fn capcut_io_status_ui(&mut self, ui: &mut egui::Ui) {
        let queued_count = self.capcut.io.queued.len();
        let pending = self.capcut.io.pending.as_ref().map(|pending| {
            (
                pending.operation.clone(),
                pending.project_id.clone(),
                pending.error.clone(),
                pending.receiver.is_some(),
            )
        });
        let dialog = self
            .capcut
            .io
            .dialog
            .as_ref()
            .map(|dialog| (dialog.intent.label(), dialog.project_id.clone()));
        let dialog_error = self.capcut.io.dialog_error.clone();
        let queue_error = self.capcut.io.queue_error.clone();
        if pending.is_none()
            && dialog.is_none()
            && dialog_error.is_none()
            && queue_error.is_none()
            && queued_count == 0
        {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if let Some((operation, project_id, error, active)) = pending {
                if let Some(error) = error {
                    ui.colored_label(
                        crate::ui_theme::error(ui),
                        format!("{error} · {operation} · projet {project_id}"),
                    );
                    let retry_label = if operation == "capcut.audit.revealed" {
                        "Réessayer l’ouverture dans l’Explorateur"
                    } else {
                        "Réessayer l’enregistrement CapCut"
                    };
                    if ui.button(retry_label).clicked() {
                        self.retry_capcut_io();
                    }
                } else if active {
                    ui.spinner();
                    ui.small(format!(
                        "Opération CapCut en cours : {operation} · {project_id}"
                    ));
                }
            }
            if let Some((operation, project_id)) = dialog {
                ui.spinner();
                ui.small(format!(
                    "Sélecteur CapCut ouvert : {operation} · {project_id}"
                ));
            }
            if let Some(error) = dialog_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(error) = queue_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if queued_count > 0 {
                ui.small(format!("{queued_count} opération(s) CapCut en attente."));
            }
        });
    }

    fn request_capcut_audit(&mut self) {
        if self.capcut.audit_loading {
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.capcut.audit_error =
                Some("Choisis un projet Desktop avant de lancer l’audit CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        else {
            self.capcut.audit_error =
                Some("Le projet Desktop actif n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || self.shell.draft_id != draft_id
        {
            self.capcut.audit_error = Some("Audit bloqué : le draftId lié et les titres Studio/CapCut doivent correspondre exactement.".to_owned());
            return;
        }
        let Some(_bridge) = &self.scripts.bridge else {
            self.capcut.audit_error =
                Some("Le moteur local des adaptateurs CapCut n’est pas disponible.".to_owned());
            return;
        };
        let context = (
            project.project_id.clone(),
            draft_id.to_owned(),
            project.title.clone(),
        );
        self.capcut.audit_error = None;
        self.capcut.audit_notice = None;
        self.capcut.audit_loading = true;
        self.capcut.audit_started_at = Some(Instant::now());
        self.capcut.audit_requested_context = Some(context.clone());
        if !self.send_script_request(
            "capcut.audit",
            "capcut.audit",
            json!({
                "project_id": project.project_id,
                "draft_id": draft_id,
                "project_title": project.title,
            }),
        ) {
            let duration_ms = self
                .capcut
                .audit_started_at
                .take()
                .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                .unwrap_or_default();
            self.capcut.audit_loading = false;
            self.capcut.audit_requested_context = None;
            let error = self
                .capcut
                .audit_error
                .clone()
                .or_else(|| self.shell.error.clone())
                .unwrap_or_else(|| "Impossible d’envoyer la demande d’audit CapCut.".to_owned());
            self.capcut.audit_error = Some(error.clone());
            self.record_capcut_audit_failure(&context, &error, duration_ms);
        }
    }

    pub(super) fn record_capcut_audit_operation(&mut self, report: &Value, duration_ms: i64) {
        let (Some(project_id), Some(draft_id), Some(project_title)) = (
            report.get("projectId").and_then(Value::as_str),
            report.get("draftId").and_then(Value::as_str),
            report.get("projectTitle").and_then(Value::as_str),
        ) else {
            self.capcut.audit_error = Some(
                "Le reçu d’audit n’a pas les identifiants du projet et du brouillon.".to_owned(),
            );
            return;
        };
        let artifact_dir = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .map(|root| {
                root.join("TrackContent")
                    .join("Desktop")
                    .join("artifacts")
                    .join("capcut")
            });
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation_id = format!("capcut-audit-{}", uuid::Uuid::new_v4());
        let artifact_id = format!("{operation_id}-report");
        let artifact_name = format!("{artifact_id}.json");
        let report = report.clone();
        self.capcut.audit_report = None;
        self.capcut.audit_report_path = None;
        self.capcut.audit_error = None;
        let project_key = project_id.to_owned();
        let draft_key = draft_id.to_owned();
        let project_title = project_title.to_owned();
        self.queue_capcut_io("capcut.audit.saved", project_key.clone(), move || {
            let bytes = serde_json::to_vec_pretty(&report)
                .map_err(|error| format!("Impossible de sérialiser le rapport CapCut : {error}"))?;
            let artifact_dir = artifact_dir.as_ref().ok_or_else(||
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport CapCut ne peut pas être conservé.".to_owned()
            )?;
            let artifact_path = artifact_dir.join(&artifact_name);
            write_capcut_file_idempotent(&artifact_path, &bytes).map_err(|error| {
                format!("Audit terminé, mais le rapport JSON n’a pas pu être écrit : {error}")
            })?;
            let storage_ref = artifact_path.to_string_lossy().into_owned();
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            let summary = report.get("summary").cloned().unwrap_or(Value::Null);
            let operation = OperationRecord {
                operation_id: operation_id.clone(),
                project_id: project_key.clone(),
                draft_id: Some(draft_key.clone()),
                tool_id: "capcut".to_owned(),
                status: "completed".to_owned(),
                settings: json!({"action": "audit-transitions", "readOnly": true}),
                inputs: json!({"projectTitle": project_title, "draftId": draft_key}),
                outputs: json!({"artifactId": artifact_id.clone(), "storageRef": storage_ref, "sha256": sha256, "summary": summary}),
                error: None,
                created_at_ms: completed_at_ms.saturating_sub(duration_ms.max(0)),
                started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
                completed_at_ms: Some(completed_at_ms),
                duration_ms: Some(duration_ms.max(0)),
            };
            let artifact = ArtifactRecord {
                artifact_id: artifact_id.clone(),
                project_id: project_key.clone(),
                tool_id: "capcut".to_owned(),
                kind: "report".to_owned(),
                name: format!("{}-audit-transitions.json", project_title),
                mime_type: "application/json".to_owned(),
                storage_ref,
                sha256,
                prompt: None,
                metadata: json!({"action": "audit-transitions", "draftId": draft_key, "projectTitle": project_title, "summary": summary}),
                created_at_ms: completed_at_ms,
                updated_at_ms: completed_at_ms,
            };
            let mut database = Database::open()?;
            database.save_operation_and_artifact(&operation, &artifact)?;
            let history = CapCutHistorySnapshot {
                operations: database.list_operations(&project_key)?,
                artifacts: database.list_artifacts(&project_key)?,
            };
            Ok(Box::new(CapCutAuditPersisted { history, path: artifact_path.clone(), report: report.clone() }))
        });
    }

    pub(super) fn record_capcut_audit_failure(
        &mut self,
        context: &(String, String, String),
        error: &str,
        duration_ms: i64,
    ) {
        let (project_id, draft_id, project_title) = context;
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("capcut-audit-{}", uuid::Uuid::new_v4()),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "capcut".to_owned(),
            status: "failed".to_owned(),
            settings: json!({"action": "audit-transitions", "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id}),
            outputs: Value::Null,
            error: Some(error.to_owned()),
            created_at_ms: completed_at_ms.saturating_sub(duration_ms.max(0)),
            started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(duration_ms.max(0)),
        };
        let project_id = project_id.clone();
        self.queue_capcut_io("capcut.audit.failed", project_id.clone(), move || {
            let mut database = Database::open()?;
            database.save_operation_record(&operation)?;
            Ok(Box::new(CapCutHistorySnapshot {
                operations: database.list_operations(&project_id)?,
                artifacts: database.list_artifacts(&project_id)?,
            }))
        });
    }

    pub(super) fn process_capcut_transition_script_result(&mut self, run: &Value) {
        let Some(script_id) = run.get("scriptId").and_then(Value::as_str) else {
            return;
        };
        if !matches!(
            script_id,
            "capcut.transitions-apply"
                | "capcut.transitions-remove-all"
                | "capcut.transitions-restore"
        ) {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let Some(run_id) = run.get("runId").and_then(Value::as_str) else {
            return;
        };
        let inputs = run.get("inputs").unwrap_or(&Value::Null);
        let project_id = inputs
            .get("projectId")
            .and_then(Value::as_str)
            .or_else(|| run.get("projectId").and_then(Value::as_str))
            .unwrap_or_default();
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let project_title = inputs
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || draft_id.is_empty() || project_title.is_empty() {
            return;
        }
        let operation_id = format!("capcut-transition-{run_id}");
        let project_id = project_id.to_owned();
        let draft_id = draft_id.to_owned();
        let project_title = project_title.to_owned();
        let script_id = script_id.to_owned();
        let status = status.to_owned();
        let run = run.clone();
        self.queue_capcut_io("capcut.transition.saved", project_id.clone(), move || {
        if Database::open()
            .and_then(|database| database.has_operation(&operation_id, &project_id, "capcut"))?
        {
            let database = Database::open()?;
            return Ok(Box::new(CapCutTransitionPersisted {
                history: CapCutHistorySnapshot {
                    operations: database.list_operations(&project_id)?,
                    artifacts: database.list_artifacts(&project_id)?,
                },
                report: None,
                status: "existing".to_owned(),
                error: None,
                artifact_path: None,
            }));
        }
        let fallback_now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let action = script_id
            .strip_prefix("capcut.transitions-")
            .unwrap_or("unknown");
        let result = if status == "completed" {
            script_stdout_json(&run)
        } else {
            None
        };
        let result_matches = result.as_ref().is_some_and(|value| {
            value.get("format").and_then(Value::as_str)
                == Some("track-content-capcut-transition-result-v1")
                && value.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
                && value.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                && value.get("projectTitle").and_then(Value::as_str) == Some(project_title.as_str())
        });
        let mut record_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let started_at_ms = run
            .get("startedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(fallback_now_ms);
        let completed_at_ms = run
            .get("completedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(fallback_now_ms);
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
            let storage_ref = reference
                .and_then(|item| item.get("storageRef"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let expected_hash = reference
                .and_then(|item| item.get("sha256"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let expected_size = reference
                .and_then(|item| item.get("sizeBytes"))
                .and_then(Value::as_u64)
                .unwrap_or(u64::MAX);
            let verified = (|| -> Result<(PathBuf, Value, String), String> {
                let path = local_desktop_artifact_path(storage_ref)?;
                let (bytes, actual_hash) = read_capcut_file_bounded(
                    &path,
                    CAPCUT_TRANSITION_REPORT_MAX_BYTES,
                    Some(expected_size),
                    "rapport des transitions",
                )?;
                if actual_hash != expected_hash {
                    return Err(
                        "L’empreinte SHA-256 du rapport de transitions ne correspond pas au reçu."
                            .to_owned(),
                    );
                }
                let report: Value = serde_json::from_slice(&bytes).map_err(|error| {
                    format!("Le rapport des transitions n’est pas un JSON valide : {error}")
                })?;
                if report.get("format").and_then(Value::as_str)
                    != Some("track-content-capcut-transition-report-v1")
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || report.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                    || report.get("projectTitle").and_then(Value::as_str) != Some(project_title.as_str())
                    || report.get("action").and_then(Value::as_str) != Some(action)
                {
                    return Err("Le rapport détaillé ne correspond pas à l’action ou à la liaison CapCut active.".to_owned());
                }
                Ok((path, report, actual_hash))
            })();
            match verified {
                Ok((path, report, sha256)) => {
                    let artifact_id = format!("{operation_id}-report");
                    let backup = envelope.get("backup").cloned().unwrap_or(Value::Null);
                    let summary = envelope.get("after").cloned().unwrap_or(Value::Null);
                    let storage_ref = path.to_string_lossy().into_owned();
                    outputs = json!({"artifactId": artifact_id, "storageRef": storage_ref, "sha256": sha256,
                        "backup": backup, "summary": summary});
                    artifact = Some(ArtifactRecord {
                        artifact_id,
                        project_id: project_id.to_owned(),
                        tool_id: "capcut".to_owned(),
                        kind: "report".to_owned(),
                        name: format!("{}-transitions-{action}.json", project_title),
                        mime_type: "application/json".to_owned(),
                        storage_ref,
                        sha256,
                        prompt: None,
                        metadata: json!({"action": action, "draftId": draft_id, "projectTitle": project_title, "backup": backup, "summary": summary}),
                        created_at_ms: completed_at_ms,
                        updated_at_ms: completed_at_ms,
                    });
                    artifact_path = Some(path);
                    loaded_report = Some(report);
                    result_verified = true;
                }
                Err(error) => record_error = Some(error),
            }
        }
        let final_status = match status.as_str() {
            "cancelled" => "cancelled",
            "completed" if result_verified => "completed",
            _ => "failed",
        };
        let operation = OperationRecord {
            operation_id: operation_id.clone(),
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.to_owned()),
            tool_id: "capcut".to_owned(),
            status: final_status.to_owned(),
            settings: json!({"action": action, "scriptId": script_id, "explicitDesktopConfirmation": true}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs,
            error: record_error.clone(),
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        let mut database = Database::open().map_err(|error| format!(
            "L’action CapCut n’a pas pu être inscrite dans SQLite : {error}{}",
            artifact_path.as_ref().map(|path| format!(" Rapport conservé à {}.", path.display())).unwrap_or_default()
        ))?;
        if let Some(artifact) = artifact.as_ref() {
            database.save_operation_and_artifact(&operation, artifact).map_err(|error| format!(
                "L’action CapCut n’a pas pu être inscrite dans SQLite : {error}{}",
                artifact_path.as_ref().map(|path| format!(" Rapport conservé à {}.", path.display())).unwrap_or_default()
            ))?;
        } else {
            database.save_operation_record(&operation).map_err(|error| format!(
                "L’action CapCut n’a pas pu être inscrite dans SQLite : {error}"
            ))?;
        }
        let report = loaded_report.map(|report| json!({"projectId": project_id, "projectTitle": project_title, "draftId": draft_id,
            "summary": report.get("afterSummary").cloned().unwrap_or(Value::Null),
            "audit": report.get("after").cloned().unwrap_or(Value::Null)}));
        Ok(Box::new(CapCutTransitionPersisted {
            history: CapCutHistorySnapshot {
                operations: database.list_operations(&project_id)?,
                artifacts: database.list_artifacts(&project_id)?,
            },
            report,
            status: final_status.to_owned(),
            error: record_error,
            artifact_path,
        }))
        });
    }

    fn request_capcut_cut_previews(&mut self, cut: u64) {
        if self.capcut.preview_loading {
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.capcut.preview_error =
                Some("Choisis un projet Desktop avant de demander un aperçu CapCut.".to_owned());
            return;
        };
        let draft_id = project.draft_id.clone().unwrap_or_default();
        if draft_id.is_empty()
            || self.shell.draft_id != draft_id
            || project.capcut_title.as_deref() != Some(project.title.as_str())
        {
            self.capcut.preview_error = Some("Aperçu bloqué : le draftId lié et les titres Studio/CapCut doivent correspondre exactement.".to_owned());
            return;
        }
        let started_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        self.capcut.preview_loading = true;
        self.capcut.preview_started_at = Some((Instant::now(), started_at_ms));
        self.capcut.preview_context = Some((
            self.shell.project_id.clone(),
            draft_id.clone(),
            project.title.clone(),
            cut,
        ));
        self.capcut.preview_error = None;
        self.send_script_request("capcut.cut.preview", "capcut.cut.preview", json!({
            "project_id": self.shell.project_id, "draft_id": draft_id, "project_title": project.title, "cut": cut,
        }));
    }

    fn capcut_preview_artifact(
        result: &Value,
        side: &str,
        project_id: &str,
        cut: u64,
        operation_id: &str,
    ) -> Result<(ArtifactRecord, PathBuf), String> {
        let item = result
            .get(side)
            .ok_or_else(|| format!("Le JPEG {side} manque dans le reçu d’aperçu."))?;
        let path = item
            .get("storageRef")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .ok_or_else(|| format!("La référence du JPEG {side} est absente."))?;
        let size = item
            .get("sizeBytes")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("La taille du JPEG {side} est absente."))?;
        let expected_sha = item
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let root = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); l’aperçu ne peut pas être vérifié.".to_owned()
            })?
            .join("TrackContent/Desktop")
            .canonicalize()
            .map_err(|error| format!("Les données Desktop sont introuvables : {error}"))?;
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("Le JPEG {side} est introuvable : {error}"))?;
        if !canonical.starts_with(root.join("artifacts/capcut/previews")) || !canonical.is_file() {
            return Err(format!(
                "Le JPEG {side} ne se trouve pas dans le stockage d’aperçus CapCut de Desktop."
            ));
        }
        if size == 0 || size > CAPCUT_PREVIEW_IMAGE_MAX_BYTES {
            return Err(format!(
                "La taille du JPEG {side} ne correspond pas au reçu ou dépasse 10 Mio."
            ));
        }
        let (bytes, actual_sha) = read_capcut_file_bounded(
            &canonical,
            CAPCUT_PREVIEW_IMAGE_MAX_BYTES,
            Some(size),
            &format!("JPEG {side}"),
        )?;
        if expected_sha.len() != 64 || actual_sha != expected_sha {
            return Err(format!(
                "L’empreinte SHA-256 du JPEG {side} ne correspond pas au reçu."
            ));
        }
        let (width, height) = capcut_preview_image_dimensions(&bytes, &format!("JPEG {side}"))?;
        let decoded = image::load_from_memory(&bytes)
            .map_err(|error| format!("Le JPEG {side} est illisible : {error}"))?;
        if (decoded.width(), decoded.height()) != (width, height) {
            return Err(format!(
                "Les dimensions décodées du JPEG {side} ne correspondent pas à son en-tête."
            ));
        }
        let record = ArtifactRecord {
            artifact_id: format!("{operation_id}-{side}"),
            project_id: project_id.to_owned(),
            tool_id: "capcut".to_owned(),
            kind: "preview".to_owned(),
            name: format!("raccord-{cut:04}-{side}.jpg"),
            mime_type: "image/jpeg".to_owned(),
            storage_ref: canonical.display().to_string(),
            sha256: actual_sha,
            prompt: None,
            metadata: json!({"action": "preview-cut", "cut": cut, "side": side, "draftId": result.get("draftId"),
                "trackIndex": item.get("trackIndex"), "timeSeconds": item.get("timeSeconds"), "sizeBytes": size}),
            created_at_ms: 0,
            updated_at_ms: 0,
        };
        Ok((record, canonical))
    }

    pub(super) fn record_capcut_preview_failure(
        &mut self,
        context: &(String, String, String, u64),
        error: &str,
        started_at_ms: i64,
    ) {
        let (project_id, draft_id, project_title, cut) = context;
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("capcut-preview-{}", uuid::Uuid::new_v4()),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "capcut".to_owned(),
            status: "failed".to_owned(),
            settings: json!({"action": "preview-cut", "cut": cut, "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id, "cut": cut}),
            outputs: Value::Null,
            error: Some(error.to_owned()),
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        let project_id = project_id.clone();
        self.queue_capcut_io("capcut.preview.failed", project_id.clone(), move || {
            let mut database = Database::open()?;
            database.save_operation_record(&operation)?;
            Ok(Box::new(CapCutHistorySnapshot {
                operations: database.list_operations(&project_id)?,
                artifacts: database.list_artifacts(&project_id)?,
            }))
        });
    }

    pub(super) fn record_capcut_preview_result(&mut self, result: &Value) {
        self.capcut.preview_loading = false;
        let context = self.capcut.preview_context.take();
        let started = self.capcut.preview_started_at.take();
        let Some((project_id, draft_id, project_title, cut)) = context else {
            self.capcut.preview_error =
                Some("Le reçu d’aperçu CapCut ne correspond à aucune demande active.".to_owned());
            return;
        };
        let Some((_, started_at_ms)) = started else {
            self.capcut.preview_error =
                Some("L’horodatage de départ de l’aperçu CapCut est absent.".to_owned());
            return;
        };
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation_id = format!("capcut-preview-{}", uuid::Uuid::new_v4());
        let result = result.clone();
        let project_key = project_id.clone();
        self.capcut.preview_error = None;
        self.queue_capcut_io("capcut.preview.saved", project_key.clone(), move || {
            let matches = result.get("format").and_then(Value::as_str)
                == Some("track-content-capcut-cut-preview-v1")
                && result.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
                && result.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                && result.get("projectTitle").and_then(Value::as_str) == Some(project_title.as_str())
                && result.get("cut").and_then(Value::as_u64) == Some(cut);
            let verified = if matches {
                Self::capcut_preview_artifact(&result, "before", &project_id, cut, &operation_id)
                    .and_then(|before| Self::capcut_preview_artifact(&result, "after", &project_id, cut, &operation_id)
                        .map(|after| (before, after)))
            } else {
                Err("Le reçu d’aperçu ne correspond pas au projet, au brouillon et au raccord demandés.".to_owned())
            };
            let (before, after, before_path, after_path) = match verified {
                Ok(((before, before_path), (after, after_path))) => (before, after, before_path, after_path),
                Err(error) => {
                    let completed_at_ms = SystemTime::now().duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64).unwrap_or_default();
                    let operation = OperationRecord {
                        operation_id: operation_id.clone(), project_id: project_id.clone(), draft_id: Some(draft_id.clone()),
                        tool_id: "capcut".to_owned(), status: "failed".to_owned(),
                        settings: json!({"action":"preview-cut","cut":cut,"readOnly":true}),
                        inputs: json!({"projectTitle":project_title,"draftId":draft_id,"cut":cut}),
                        outputs: Value::Null, error: Some(error.clone()), created_at_ms: started_at_ms,
                        started_at_ms: Some(started_at_ms), completed_at_ms: Some(completed_at_ms),
                        duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
                    };
                    let mut database = Database::open()?;
                    database.save_operation_record(&operation)?;
                    return Ok(Box::new(CapCutPreviewPersisted {
                        history: CapCutHistorySnapshot { operations: database.list_operations(&project_key)?, artifacts: database.list_artifacts(&project_key)? },
                        cut, paths: None, error: Some(error),
                    }));
                }
            };
            let track_index = before.metadata.get("trackIndex").cloned().unwrap_or(Value::Null);
            let outputs = json!({"cut": cut, "trackIndex": track_index,
                "before": {"storageRef": before.storage_ref, "sha256": before.sha256, "sizeBytes": before.metadata.get("sizeBytes")},
                "after": {"storageRef": after.storage_ref, "sha256": after.sha256, "sizeBytes": after.metadata.get("sizeBytes")}});
            let operation = OperationRecord {
                operation_id: operation_id.clone(), project_id: project_id.clone(), draft_id: Some(draft_id.clone()),
                tool_id: "capcut".to_owned(), status: "completed".to_owned(),
                settings: json!({"action":"preview-cut","cut":cut,"readOnly":true}),
                inputs: json!({"projectTitle":project_title,"draftId":draft_id,"cut":cut}), outputs,
                error: None, created_at_ms: started_at_ms, started_at_ms: Some(started_at_ms),
                completed_at_ms: Some(completed_at_ms),
                duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
            };
            let mut before = before;
            let mut after = after;
            before.created_at_ms = completed_at_ms;
            before.updated_at_ms = completed_at_ms;
            after.created_at_ms = completed_at_ms;
            after.updated_at_ms = completed_at_ms;
            let mut database = Database::open().map_err(|error| format!("Les aperçus ont été générés mais leur enregistrement SQLite a échoué : {error}"))?;
            database.save_operation_and_artifacts(&operation, &[before, after])
                .map_err(|error| format!("Les aperçus ont été générés mais leur enregistrement SQLite a échoué : {error}"))?;
            Ok(Box::new(CapCutPreviewPersisted {
                history: CapCutHistorySnapshot { operations: database.list_operations(&project_key)?, artifacts: database.list_artifacts(&project_key)? },
                cut, paths: Some((before_path, after_path)), error: None,
            }))
        });
    }

    fn load_capcut_preview_textures(&mut self, _ctx: &egui::Context) {
        let Some((cut, before_path, after_path)) = self.capcut.preview_paths.clone() else {
            return;
        };
        if self
            .capcut
            .preview_textures
            .as_ref()
            .is_some_and(|(loaded, _, _)| *loaded == cut)
        {
            return;
        }
        let work_cut = cut;
        self.queue_capcut_io(
            "capcut.preview.textures",
            self.shell.project_id.clone(),
            move || {
                let read_image = |path: &std::path::Path| -> Result<egui::ColorImage, String> {
                    let (bytes, _) = read_capcut_file_bounded(
                        path,
                        CAPCUT_PREVIEW_IMAGE_MAX_BYTES,
                        None,
                        "image d’aperçu CapCut",
                    )?;
                    capcut_preview_image_dimensions(&bytes, "image d’aperçu CapCut")?;
                    let decoded = image::load_from_memory(&bytes)
                        .map_err(|error| format!("Image d’aperçu CapCut illisible : {error}"))?
                        .to_rgba8();
                    let size = [decoded.width() as usize, decoded.height() as usize];
                    Ok(egui::ColorImage::from_rgba_unmultiplied(
                        size,
                        decoded.as_raw(),
                    ))
                };
                let before = read_image(&before_path)?;
                let after = read_image(&after_path)?;
                Ok(Box::new((work_cut, before, after)))
            },
        );
    }

    fn capcut_templates_workspace(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Templates personnalisés de transitions").default_open(true).show(ui, |ui| {
            ui.label("Compose une séquence locale de 1 à 24 transitions. L’application passe toujours par le précontrôle puis une confirmation Desktop séparée.");
            let available = self.capcut.audit_report.as_ref()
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
                    self.capcut.editing_template_id.clear();
                    self.capcut.template_name.clear();
                    self.capcut.template_steps = vec!["fondu-panneau".to_owned()];
                    self.capcut.pending_template_delete.clear();
                }
                if ui.button("Importer JSON…").clicked() {
                    let picker = rfd::AsyncFileDialog::new()
                        .set_title("Importer des templates CapCut")
                        .add_filter("JSON", &["json"])
                        .pick_file();
                    let future = async move {
                        picker
                            .await
                            .map(|file| vec![file.path().to_path_buf()])
                    };
                    self.open_capcut_file_dialog(
                        CapCutDialogIntent::ImportTemplates,
                        future,
                        ui.ctx().clone(),
                    );
                }
                if ui.button("Exporter JSON…").clicked() {
                    match crate::capcut_workspace::serialize_template_file(&self.capcut.templates) {
                        Ok(raw) => {
                            let count = self.capcut.templates.len();
                            let picker = rfd::AsyncFileDialog::new()
                                .set_title("Exporter les templates CapCut")
                                .set_file_name("capcut-transition-templates.json")
                                .save_file();
                            let future = async move {
                                picker
                                    .await
                                    .map(|file| vec![file.path().to_path_buf()])
                            };
                            self.open_capcut_file_dialog(
                                CapCutDialogIntent::ExportTemplates { raw, count },
                                future,
                                ui.ctx().clone(),
                            );
                        }
                        Err(error) => self.capcut.audit_error = Some(error),
                    }
                }
            });

            if self.capcut.templates.is_empty() { ui.small("Aucun template personnalisé enregistré sur cet ordinateur."); }
            let templates = self.capcut.templates.clone();
            for template in templates {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&template.name);
                        ui.label(format!("{} étape(s)", template.steps.len()));
                        if ui.button("Modifier").clicked() { self.edit_capcut_template(&template); }
                        if ui.button("Préparer l’application").clicked() { self.prepare_capcut_template_run(&template); }
                        if self.capcut.pending_template_delete == template.id {
                            if ui.button("Confirmer la suppression").clicked() {
                                self.capcut.templates.retain(|item| item.id != template.id);
                                self.capcut.pending_template_delete.clear();
                                if self.capcut.editing_template_id == template.id {
                                    self.capcut.editing_template_id.clear();
                                    self.capcut.template_name.clear();
                                    self.capcut.template_steps = vec!["fondu-panneau".to_owned()];
                                }
                                self.save_capcut_templates();
                            }
                            if ui.button("Annuler").clicked() { self.capcut.pending_template_delete.clear(); }
                        } else if ui.button("Supprimer…").clicked() { self.capcut.pending_template_delete = template.id.clone(); }
                    });
                    ui.small(template.steps.iter().map(|step| transition_name(step)).collect::<Vec<_>>().join(" -> "));
                });
            }

            ui.separator();
            ui.label(if self.capcut.editing_template_id.is_empty() { "Créer un template" } else { "Modifier un template" });
            ui.horizontal(|ui| {
                ui.label("Nom");
                ui.add(egui::TextEdit::singleline(&mut self.capcut.template_name).desired_width(260.0).hint_text("Ex. Rythme doux"));
                ui.label(format!("{} / 24 transitions", self.capcut.template_steps.len()));
            });
            let mut remove_step = None;
            let current_steps = self.capcut.template_steps.clone();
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
                    if selected != self.capcut.template_steps[index] { self.capcut.template_steps[index] = selected; }
                    if ui.add_enabled(self.capcut.template_steps.len() > 1, egui::Button::new("Retirer")).clicked() { remove_step = Some(index); }
                });
            }
            if let Some(index) = remove_step { self.capcut.template_steps.remove(index); }
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(self.capcut.template_steps.len() < 24, egui::Button::new("Ajouter une étape")).clicked() {
                    let slug = self.scripts.inputs.get("transitionSlug").cloned().unwrap_or_else(|| "fondu-panneau".to_owned());
                    self.capcut.template_steps.push(slug);
                }
                if ui.button(if self.capcut.editing_template_id.is_empty() { "Enregistrer le template" } else { "Enregistrer les modifications" }).clicked() {
                    let name = self.capcut.template_name.trim().to_owned();
                    if name.is_empty() || name.chars().count() > 120 {
                        self.capcut.audit_error = Some("Saisis un nom de template de 1 à 120 caractères.".to_owned());
                    } else {
                        let template = crate::capcut_workspace::CapcutTransitionTemplate {
                            id: if self.capcut.editing_template_id.is_empty() { format!("custom-{}", uuid::Uuid::new_v4()) } else { self.capcut.editing_template_id.clone() },
                            name: name.clone(), steps: self.capcut.template_steps.clone(),
                        };
                        if let Some(existing) = self.capcut.templates.iter_mut().find(|item| item.id == template.id) { *existing = template.clone(); }
                        else { self.capcut.templates.push(template.clone()); }
                        self.capcut.editing_template_id = template.id;
                        self.save_capcut_templates();
                    }
                }
            });
        });
    }

    fn ensure_capcut_workspace_loaded(&mut self) {
        self.activate_capcut_io_project();
        let scope = format!(
            "capcut_cut_notes:{}:{}",
            self.shell.project_id, self.shell.draft_id
        );
        let scope_changed = self.capcut.notes_scope != scope;
        if scope_changed {
            self.capcut.notes_scope = scope.clone();
            self.capcut.cut_notes.clear();
            self.capcut.cut_note.clear();
            self.capcut.cut_selected = 1;
        }
        if self.capcut.templates_loaded && !scope_changed {
            return;
        }
        let load_templates = !self.capcut.templates_loaded;
        let project_id = self.shell.project_id.clone();
        let draft_id = self.shell.draft_id.clone();
        let notes_scope = scope.clone();
        self.queue_capcut_io("capcut.templates.loaded", project_id.clone(), move || {
            let database = Database::open()?;
            let templates_raw = if load_templates {
                read_capcut_setting_text_bounded(
                    &database,
                    "capcut_custom_templates",
                    CAPCUT_TEMPLATE_JSON_MAX_BYTES,
                    "templates CapCut",
                )?
            } else {
                None
            };
            let notes_raw = if project_id.is_empty() || draft_id.is_empty() {
                None
            } else {
                read_capcut_setting_text_bounded(
                    &database,
                    &notes_scope,
                    CAPCUT_CUT_NOTES_JSON_MAX_BYTES,
                    "remarques CapCut",
                )?
            };
            Ok(Box::new(CapCutSettingsLoaded {
                templates_raw,
                notes_scope: notes_scope.clone(),
                notes_raw,
            }))
        });
    }

    fn save_capcut_templates(&mut self) {
        let templates =
            match crate::capcut_workspace::validate_templates(self.capcut.templates.clone()) {
                Ok(templates) => templates,
                Err(error) => {
                    self.capcut.audit_error = Some(error);
                    return;
                }
            };
        let raw = match serde_json::to_string(&templates) {
            Ok(raw) => raw,
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Impossible de préparer les templates CapCut : {error}"
                ));
                return;
            }
        };
        if raw.len() as u64 > CAPCUT_TEMPLATE_JSON_MAX_BYTES {
            self.capcut.audit_error =
                Some("Les templates CapCut dépassent la limite de stockage de 1 Mio.".to_owned());
            return;
        }
        let templates_to_save = templates.clone();
        self.queue_capcut_io(
            "capcut.templates.saved",
            self.shell.project_id.clone(),
            move || {
                Database::open()?.set_setting_text("capcut_custom_templates", &raw)?;
                Ok(Box::new(templates_to_save.clone()))
            },
        );
    }

    fn import_capcut_templates(&mut self, path: PathBuf) {
        let current = self.capcut.templates.clone();
        let project_id = self.shell.project_id.clone();
        self.capcut.audit_error = None;
        self.queue_capcut_io("capcut.templates.imported", project_id, move || {
            let (bytes, _) = read_capcut_file_bounded(
                &path,
                CAPCUT_TEMPLATE_JSON_MAX_BYTES,
                None,
                "fichier de templates CapCut",
            )
            .map_err(|error| format!("Import de template refusé : {error}"))?;
            let raw = String::from_utf8(bytes)
                .map_err(|error| format!("Import de template refusé : UTF-8 invalide : {error}"))?;
            let imported = crate::capcut_workspace::parse_template_file(&raw)?;
            let mut merged = current.clone();
            for item in imported {
                if let Some(existing) = merged.iter_mut().find(|existing| existing.id == item.id) {
                    *existing = item;
                } else {
                    merged.push(item);
                }
            }
            let merged = crate::capcut_workspace::validate_templates(merged)?;
            let serialized = serde_json::to_string(&merged).map_err(|error| {
                format!("Impossible de préparer les templates CapCut : {error}")
            })?;
            if serialized.len() as u64 > CAPCUT_TEMPLATE_JSON_MAX_BYTES {
                return Err(
                    "Les templates CapCut dépassent la limite de stockage de 1 Mio.".to_owned(),
                );
            }
            Database::open()?.set_setting_text("capcut_custom_templates", &serialized)?;
            Ok(Box::new((merged, path.clone())))
        });
    }

    fn export_capcut_templates(&mut self, path: PathBuf, raw: String, count: usize) {
        self.capcut.audit_error = None;
        self.queue_capcut_io(
            "capcut.templates.exported",
            self.shell.project_id.clone(),
            move || {
                write_capcut_export_file(&path, raw.as_bytes()).map_err(|error| {
                    format!("Écriture durable des templates impossible : {error}")
                })?;
                Ok(Box::new((count, path.clone())))
            },
        );
    }

    fn export_capcut_report_copy(&mut self, path: PathBuf, raw: String) {
        self.queue_capcut_io(
            "capcut.audit.exported",
            self.shell.project_id.clone(),
            move || {
                write_capcut_export_file(&path, raw.as_bytes()).map_err(|error| {
                    format!("Écriture durable du rapport CapCut impossible : {error}")
                })?;
                Ok(Box::new(path.clone()))
            },
        );
    }

    fn save_capcut_cut_note(&mut self) {
        let cut = self.capcut.cut_selected;
        let value = self.capcut.cut_note.trim().to_owned();
        let mut notes = self.capcut.cut_notes.clone();
        if value.is_empty() {
            notes.remove(&cut);
        } else {
            notes.insert(cut, value);
        }
        let raw = match serde_json::to_string(&notes) {
            Ok(raw) => raw,
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Impossible de préparer la remarque CapCut : {error}"
                ));
                return;
            }
        };
        if raw.len() as u64 > CAPCUT_CUT_NOTES_JSON_MAX_BYTES {
            self.capcut.audit_error =
                Some("Les remarques CapCut dépassent la limite de stockage de 4 Mio.".to_owned());
            return;
        }
        let scope = self.capcut.notes_scope.clone();
        let result_raw = raw.clone();
        self.queue_capcut_io(
            "capcut.notes.saved",
            self.shell.project_id.clone(),
            move || {
                if raw.len() as u64 > CAPCUT_CUT_NOTES_JSON_MAX_BYTES {
                    return Err(
                        "Les remarques CapCut dépassent la limite de stockage de 4 Mio.".to_owned(),
                    );
                }
                Database::open()?.set_setting_text(&scope, &raw)?;
                Ok(Box::new((scope.clone(), result_raw.clone(), cut.clone())))
            },
        );
    }

    fn edit_capcut_template(
        &mut self,
        template: &crate::capcut_workspace::CapcutTransitionTemplate,
    ) {
        self.capcut.editing_template_id = template.id.clone();
        self.capcut.template_name = template.name.clone();
        self.capcut.template_steps = template.steps.clone();
    }

    fn prepare_capcut_template_run(
        &mut self,
        template: &crate::capcut_workspace::CapcutTransitionTemplate,
    ) {
        self.shell.module_action_id = "capcut.transitions-plan".to_owned();
        self.scripts.selected_id = "capcut.transitions-plan".to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("targetAction".to_owned(), "apply".to_owned());
        self.scripts.inputs.insert(
            "transitionSequence".to_owned(),
            serde_json::to_string(&template.steps).unwrap_or_else(|_| "[]".to_owned()),
        );
        self.scripts.plan = None;
        self.capcut.audit_notice = Some(format!(
            "Template « {} » chargé dans le précontrôle. Vérifie le plan puis confirme l’écriture séparément.",
            template.name
        ));
    }

    pub(super) fn capcut_module_screen(&mut self, ui: &mut egui::Ui) {
        self.activate_capcut_io_project();
        self.poll_capcut_io(ui.ctx());
        self.capcut_io_status_ui(ui);
        self.load_capcut_preview_textures(ui.ctx());
        self.ensure_capcut_workspace_loaded();
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            !self.shell.project_id.is_empty()
                && !self.shell.draft_id.is_empty()
                && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Transitions CapCut");
        ui.label("Audite les raccords et les transitions du brouillon CapCut lié avant de choisir une action de montage.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Projet et brouillon liés").strong());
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
                ui.colored_label(crate::ui_theme::warning(ui), "L’audit exige un draftId lié et des titres Studio/CapCut strictement identiques.");
            }
            ui.horizontal(|ui| {
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
                if ui
                    .add_enabled(
                        link_ready && !self.capcut.audit_loading,
                        egui::Button::new(if self.capcut.audit_loading {
                            "Audit en cours…"
                        } else {
                            "Auditer le brouillon lié"
                        }),
                    )
                    .clicked()
                {
                    self.request_capcut_audit();
                }
            });
        });

        if let Some(error) = &self.capcut.audit_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.capcut.audit_notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if self.capcut.audit_loading {
            ui.spinner();
            ui.label("Lecture des miroirs CapCut et calcul de la couverture des raccords…");
        }

        let report = self.capcut.audit_report.clone();
        let report_matches_active = report.as_ref().is_some_and(|report| {
            active.as_ref().is_some_and(|project| {
                report.get("projectId").and_then(Value::as_str) == Some(project.project_id.as_str())
                    && report.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
                    && report.get("projectTitle").and_then(Value::as_str)
                        == Some(project.title.as_str())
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
                ui.heading(format!(
                    "{} · audit en lecture seule",
                    summary
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Brouillon CapCut")
                ));
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Durée : {:.2} s",
                        summary
                            .get("duration")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    ));
                    ui.label(format!(
                        "Cadence : {:.2} i/s",
                        summary.get("fps").and_then(Value::as_f64).unwrap_or(0.0)
                    ));
                    ui.label(format!(
                        "Pistes vidéo : {}",
                        summary
                            .get("videoTrackCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    ui.label(format!(
                        "Raccords : {}",
                        summary.get("cutCount").and_then(Value::as_u64).unwrap_or(0)
                    ));
                    ui.label(format!(
                        "Références transition : {}",
                        summary
                            .get("transitionRefCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    ui.label(format!(
                        "Miroirs : {}",
                        if summary.get("mirrorsInSync").and_then(Value::as_bool) == Some(true) {
                            "synchronisés"
                        } else {
                            "à vérifier"
                        }
                    ));
                    ui.label(format!(
                        "CapCut : {}",
                        if summary.get("capcutOpen").and_then(Value::as_bool) == Some(true) {
                            "ouvert"
                        } else {
                            "fermé ou non détecté"
                        }
                    ));
                });

                if let Some(guardrails) = audit.get("guardrails").and_then(Value::as_array) {
                    ui.horizontal_wrapped(|ui| {
                        for item in guardrails {
                            let passed = item.get("passed").and_then(Value::as_bool) == Some(true);
                            ui.colored_label(
                                if passed {
                                    crate::ui_theme::success(ui)
                                } else {
                                    crate::ui_theme::warning(ui)
                                },
                                format!(
                                    "{} {}",
                                    if passed { "✓" } else { "!" },
                                    item.get("label")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Contrôle")
                                ),
                            );
                        }
                    });
                }

                egui::CollapsingHeader::new("Couverture par piste vidéo")
                    .default_open(true)
                    .show(ui, |ui| {
                        if let Some(tracks) = audit.get("tracks").and_then(Value::as_array) {
                            egui::Grid::new("native-capcut-audit-tracks")
                                .striped(true)
                                .show(ui, |ui| {
                                    for heading in
                                        ["Piste", "Plans", "Raccords", "Transitions", "Couverture"]
                                    {
                                        ui.strong(heading);
                                    }
                                    ui.end_row();
                                    for track in tracks {
                                        ui.label(
                                            track
                                                .get("name")
                                                .and_then(Value::as_str)
                                                .unwrap_or("Piste vidéo"),
                                        );
                                        ui.label(
                                            track
                                                .get("segmentCount")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                                .to_string(),
                                        );
                                        ui.label(
                                            track
                                                .get("cutCount")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                                .to_string(),
                                        );
                                        ui.label(
                                            track
                                                .get("transitionCount")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                                .to_string(),
                                        );
                                        ui.label(format!(
                                            "{} %",
                                            track
                                                .get("coveragePercent")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                        ));
                                        ui.end_row();
                                    }
                                });
                        }
                    });

                egui::CollapsingHeader::new("Transitions détectées et bibliothèque locale").show(
                    ui,
                    |ui| {
                        if let Some(transitions) =
                            audit.get("transitions").and_then(Value::as_array)
                        {
                            for transition in transitions {
                                ui.label(format!(
                                    "{} · {} occurrence(s) · {} · {}",
                                    transition
                                        .get("name")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Transition sans nom"),
                                    transition
                                        .get("occurrences")
                                        .and_then(Value::as_u64)
                                        .unwrap_or(0),
                                    transition
                                        .get("category")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Autre"),
                                    if transition.get("local").and_then(Value::as_bool)
                                        == Some(true)
                                    {
                                        "fichier local"
                                    } else {
                                        "ressource distante ou non résolue"
                                    }
                                ));
                            }
                        }
                        if let Some(categories) =
                            summary.get("categoryCounts").and_then(Value::as_object)
                        {
                            for (category, count) in categories {
                                ui.small(format!("{category} : {}", count.as_u64().unwrap_or(0)));
                            }
                        }
                    },
                );

                egui::CollapsingHeader::new("Raccords détectés et suggestions").show(ui, |ui| {
                    if let Some(cuts) = audit.get("cuts").and_then(Value::as_array) {
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for cut in cuts {
                                    let number =
                                        cut.get("number").and_then(Value::as_u64).unwrap_or(0);
                                    let at =
                                        cut.get("atSeconds").and_then(Value::as_f64).unwrap_or(0.0);
                                    let names = cut
                                        .get("transitions")
                                        .and_then(Value::as_array)
                                        .into_iter()
                                        .flatten()
                                        .filter_map(|item| item.get("name").and_then(Value::as_str))
                                        .collect::<Vec<_>>();
                                    ui.label(format!(
                                        "Raccord {number} · {at:.3} s · {}",
                                        if names.is_empty() {
                                            "coupe franche".to_owned()
                                        } else {
                                            names.join(" · ")
                                        }
                                    ));
                                }
                            });
                    }
                    if let Some(suggestions) = audit.get("suggestions").and_then(Value::as_array) {
                        ui.separator();
                        for suggestion in suggestions {
                            ui.label(format!(
                                "{} · adéquation {} % · {} raccord(s)",
                                suggestion
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Suggestion"),
                                suggestion.get("fit").and_then(Value::as_u64).unwrap_or(0),
                                suggestion
                                    .get("cutCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0)
                            ));
                            if let Some(description) =
                                suggestion.get("description").and_then(Value::as_str)
                            {
                                ui.small(description);
                            }
                        }
                    }
                });

                let mut report_text = serde_json::to_string_pretty(&report).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copier le rapport JSON").clicked() {
                        ui.ctx().copy_text(report_text.clone());
                    }
                    if ui.button("Enregistrer une copie JSON…").clicked() {
                        let picker = rfd::AsyncFileDialog::new()
                            .set_title("Enregistrer l’audit CapCut")
                            .set_file_name("capcut-control-audit.json")
                            .save_file();
                        let future = async move {
                            picker
                                .await
                                .map(|file| vec![file.path().to_path_buf()])
                        };
                        self.open_capcut_file_dialog(
                            CapCutDialogIntent::ExportAuditReport {
                                raw: report_text.clone(),
                            },
                            future,
                            ui.ctx().clone(),
                        );
                    }
                    if let Some(path) = self.capcut.audit_report_path.clone() {
                        if ui.button("Ouvrir le rapport enregistré").clicked() {
                            self.capcut.audit_error = None;
                            self.capcut.audit_notice = None;
                            self.queue_capcut_io(
                                "capcut.audit.revealed",
                                self.shell.project_id.clone(),
                                move || {
                                    let result = std::process::Command::new("explorer.exe")
                                        .arg("/select,")
                                        .arg(&path)
                                        .spawn()
                                        .map(|_| path.clone())
                                        .map_err(|error| {
                                            format!(
                                                "Impossible de lancer l’Explorateur pour le rapport CapCut : {error}"
                                            )
                                        });
                                    Ok(Box::new(result) as CapCutIoPayload)
                                },
                            );
                        }
                    }
                });
                egui::CollapsingHeader::new("Rapport complet JSON").show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(250.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut report_text)
                                    .interactive(false)
                                    .code_editor()
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });
            }
        }

        ui.add_space(10.0);
        if report_matches_active {
            if let Some(audit) = self
                .capcut
                .audit_report
                .as_ref()
                .and_then(|report| report.get("audit"))
            {
                let cuts = audit
                    .get("cuts")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let cut_count = cuts.len() as u64;
                if cut_count > 0 {
                    self.capcut.cut_selected = self.capcut.cut_selected.clamp(1, cut_count);
                    egui::CollapsingHeader::new("Inspecteur des raccords et remarques")
                        .default_open(true)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Raccord sélectionné");
                                if ui
                                    .add_enabled(
                                        self.capcut.cut_selected > 1,
                                        egui::Button::new("Précédent"),
                                    )
                                    .clicked()
                                {
                                    self.capcut.cut_selected -= 1;
                                    self.capcut.cut_note = self
                                        .capcut
                                        .cut_notes
                                        .get(&self.capcut.cut_selected)
                                        .cloned()
                                        .unwrap_or_default();
                                }
                                egui::ComboBox::from_id_salt("native-capcut-selected-cut")
                                    .selected_text(format!(
                                        "Raccord {} / {}",
                                        self.capcut.cut_selected, cut_count
                                    ))
                                    .show_ui(ui, |ui| {
                                        for number in 1..=cut_count {
                                            if ui
                                                .selectable_value(
                                                    &mut self.capcut.cut_selected,
                                                    number,
                                                    format!("Raccord {number:02}"),
                                                )
                                                .changed()
                                            {
                                                self.capcut.cut_note = self
                                                    .capcut
                                                    .cut_notes
                                                    .get(&number)
                                                    .cloned()
                                                    .unwrap_or_default();
                                            }
                                        }
                                    });
                                if ui
                                    .add_enabled(
                                        self.capcut.cut_selected < cut_count,
                                        egui::Button::new("Suivant >"),
                                    )
                                    .clicked()
                                {
                                    self.capcut.cut_selected += 1;
                                    self.capcut.cut_note = self
                                        .capcut
                                        .cut_notes
                                        .get(&self.capcut.cut_selected)
                                        .cloned()
                                        .unwrap_or_default();
                                }
                            });
                            if let Some(cut) = cuts.iter().find(|cut| {
                                cut.get("number").and_then(Value::as_u64)
                                    == Some(self.capcut.cut_selected)
                            }) {
                                ui.label(format!(
                                    "Position : {:.3} s",
                                    cut.get("atSeconds").and_then(Value::as_f64).unwrap_or(0.0)
                                ));
                                let transition_names = cut
                                    .get("transitions")
                                    .and_then(Value::as_array)
                                    .into_iter()
                                    .flatten()
                                    .filter_map(|transition| {
                                        transition.get("name").and_then(Value::as_str)
                                    })
                                    .collect::<Vec<_>>();
                                ui.label(format!(
                                    "Transitions : {}",
                                    if transition_names.is_empty() {
                                        "Coupe franche".to_owned()
                                    } else {
                                        transition_names.join(" · ")
                                    }
                                ));
                                if let Some(tracks) = cut.get("tracks").and_then(Value::as_array) {
                                    egui::Grid::new((
                                        "native-capcut-cut-tracks",
                                        self.capcut.cut_selected,
                                    ))
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for track in tracks {
                                            ui.label(format!(
                                                "Piste {}",
                                                track
                                                    .get("trackIndex")
                                                    .and_then(Value::as_u64)
                                                    .unwrap_or(0)
                                                    + 1
                                            ));
                                            ui.label(format!(
                                                "Avant {:.3} s · après {:.3} s",
                                                track
                                                    .get("leftDuration")
                                                    .and_then(Value::as_f64)
                                                    .unwrap_or(0.0),
                                                track
                                                    .get("rightDuration")
                                                    .and_then(Value::as_f64)
                                                    .unwrap_or(0.0)
                                            ));
                                            ui.end_row();
                                        }
                                    });
                                }
                                if ui
                                    .add_enabled(
                                        !self.capcut.preview_loading,
                                        egui::Button::new(if self.capcut.preview_loading {
                                            "Création des aperçus…"
                                        } else {
                                            "Créer les aperçus avant / après"
                                        }),
                                    )
                                    .clicked()
                                {
                                    self.request_capcut_cut_previews(self.capcut.cut_selected);
                                }
                                if self.capcut.preview_loading {
                                    ui.spinner();
                                }
                                if let Some((preview_cut, before, after)) =
                                    &self.capcut.preview_textures
                                {
                                    if *preview_cut == self.capcut.cut_selected {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label("Avant");
                                                ui.image((before.id(), egui::vec2(180.0, 110.0)));
                                            });
                                            ui.vertical(|ui| {
                                                ui.label("Après");
                                                ui.image((after.id(), egui::vec2(180.0, 110.0)));
                                            });
                                        });
                                    }
                                }
                                if let Some(error) = &self.capcut.preview_error {
                                    ui.colored_label(crate::ui_theme::error(ui), error);
                                }
                            }
                            ui.label("Remarque locale liée à projectId et draftId");
                            ui.add(
                                egui::TextEdit::multiline(&mut self.capcut.cut_note)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Ajouter une remarque sur ce raccord…"),
                            );
                            ui.horizontal(|ui| {
                                if ui.button("Enregistrer la remarque").clicked() {
                                    self.save_capcut_cut_note();
                                }
                                if ui.button("Copier la remarque").clicked() {
                                    ui.ctx().copy_text(self.capcut.cut_note.clone());
                                }
                            });
                        });
                }
            }
        }

        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                self.capcut_templates_workspace(ui);
            });
            crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
        ui.heading("Historique CapCut du projet");
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.capcut.history_search)
                    .hint_text("action, identifiant, statut ou erreur…")
                    .desired_width(330.0),
            );
            if ui.button("Actualiser").clicked() {
                self.refresh_operations();
            }
            if ui.button("Opérations et résultats >").clicked() {
                self.shell.screen = Screen::History;
                self.shell.operations_search = "capcut".to_owned();
                self.shell.operations_status = "Tous".to_owned();
                self.refresh_operations();
            }
        });
        let history_query = self.capcut.history_search.trim().to_lowercase();
        let capcut_operations: Vec<OperationRecord> = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id
                    && operation.tool_id == "capcut"
                    && (history_query.is_empty()
                        || operation
                            .operation_id
                            .to_lowercase()
                            .contains(&history_query)
                        || operation.status.to_lowercase().contains(&history_query)
                        || operation
                            .error
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&history_query)
                        || serde_json::to_string(&operation.settings)
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&history_query)
                        || serde_json::to_string(&operation.inputs)
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&history_query)
                        || serde_json::to_string(&operation.outputs)
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&history_query))
            })
            .cloned()
            .collect();
        ui.label(format!(
            "{} opération(s) CapCut pour le projet actif",
            capcut_operations.len()
        ));
        if capcut_operations.is_empty() {
            ui.small("Aucune opération CapCut ne correspond à ce filtre. Les échecs d’audit restent visibles ici lorsqu’ils sont enregistrés.");
        }
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for operation in &capcut_operations {
                    let title = format!(
                        "{} · {} · {}",
                        operation.status,
                        operation.operation_id,
                        format_timestamp(operation.created_at_ms)
                    );
                    egui::CollapsingHeader::new(title)
                        .id_salt(("capcut-operation", &operation.operation_id))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!(
                                    "draftId : {}",
                                    operation.draft_id.as_deref().unwrap_or("aucun")
                                ));
                                if let Some(duration) = operation.duration_ms {
                                    ui.label(format!(
                                        "Durée : {}",
                                        format_duration(duration.max(0) as u64)
                                    ));
                                }
                                if ui.button("Copier l’opération JSON").clicked() {
                                    ui.ctx().copy_text(
                                        serde_json::to_string_pretty(operation).unwrap_or_default(),
                                    );
                                }
                                if ui.button("Copier les sorties").clicked() {
                                    ui.ctx().copy_text(
                                        serde_json::to_string_pretty(&operation.outputs)
                                            .unwrap_or_default(),
                                    );
                                }
                            });
                            if let Some(error) = &operation.error {
                                ui.colored_label(crate::ui_theme::error(ui), error);
                            }
                            ui.label("Réglages et entrées");
                            ui.monospace(format!(
                                "{}\n{}",
                                serde_json::to_string_pretty(&operation.settings)
                                    .unwrap_or_default(),
                                serde_json::to_string_pretty(&operation.inputs).unwrap_or_default()
                            ));
                            ui.label("Sorties");
                            ui.monospace(
                                serde_json::to_string_pretty(&operation.outputs)
                                    .unwrap_or_default(),
                            );
                        });
                }
            });
            });
        });
    }
}

fn capcut_io_reply_matches(pending: &PendingCapCutIo, reply: &CapCutIoReply) -> bool {
    reply.id == pending.id
        && reply.project_id == pending.project_id
        && reply.generation == pending.generation
        && reply.operation == pending.operation
}

fn capcut_dialog_reply_matches(pending: &PendingCapCutDialog, reply: &CapCutDialogReply) -> bool {
    pending.id == reply.id
        && pending.project_id == reply.project_id
        && pending.generation == reply.generation
}

fn capcut_dialog_reply_is_current(
    reply: &CapCutDialogReply,
    active_project: &str,
    bound_project: &str,
    generation: u64,
) -> bool {
    reply.project_id == active_project
        && reply.project_id == bound_project
        && reply.generation == generation
}

fn block_on_capcut_dialog<F: Future>(future: F) -> F::Output {
    struct ThreadWaker(std::thread::Thread);

    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::park(),
        }
    }
}

fn capcut_io_reply_is_current(
    reply: &CapCutIoReply,
    active_project: &str,
    bound_project: &str,
    generation: u64,
) -> bool {
    reply.project_id == active_project
        && reply.project_id == bound_project
        && reply.generation == generation
}

fn capcut_operation_is_read_only(operation: &str) -> bool {
    matches!(
        operation,
        "capcut.templates.loaded"
            | "capcut.preview.textures"
            | "motion.draft.loaded"
            | "motion.manifest.read"
    )
}

fn capcut_io_queue_can_accept(has_pending: bool, queued: usize) -> bool {
    if has_pending {
        queued + 1 < CAPCUT_IO_QUEUE_MAX_JOBS
    } else {
        true
    }
}

fn read_capcut_setting_text_bounded(
    database: &Database,
    key: &str,
    max_bytes: u64,
    label: &str,
) -> Result<Option<String>, String> {
    // Measure the decoded JSON string inside SQLite first so an oversized setting never
    // becomes a Rust String before the limit is checked.
    let stored_bytes: i64 = database
        .connection
        .query_row(
            "SELECT COALESCE((SELECT CASE WHEN json_valid(value_json) THEN CASE WHEN json_type(value_json, '$')='text' THEN length(CAST(json_extract(value_json, '$') AS BLOB)) ELSE -1 END ELSE -1 END FROM app_settings WHERE setting_key=?1), -2)",
            [key],
            |row| row.get(0),
        )
        .map_err(|error| format!("Impossible de mesurer {label} dans SQLite : {error}"))?;
    match stored_bytes {
        -2 => Ok(None),
        size if size >= 0 => {
            if size as u64 > max_bytes {
                return Err(format!(
                    "Le contenu {label} dépasse la limite de {} Mio.",
                    max_bytes / (1024 * 1024)
                ));
            }
            database.setting_text(key)
        }
        _ => Err(format!(
            "Le paramètre SQLite de {label} n’est pas un texte JSON valide."
        )),
    }
}

fn read_capcut_file_bounded(
    path: &std::path::Path,
    max_bytes: u64,
    expected_size: Option<u64>,
    label: &str,
) -> Result<(Vec<u8>, String), String> {
    let path_metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de vérifier {label} : {error}"))?;
    if path_metadata.file_type().is_symlink() || !path_metadata.is_file() {
        return Err(format!("Le {label} n’est pas un fichier ordinaire."));
    }
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {label} : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Impossible de vérifier {label} ouvert : {error}"))?;
    let announced_size = metadata.len();
    if !metadata.is_file()
        || announced_size > max_bytes
        || expected_size.is_some_and(|expected| expected != announced_size)
    {
        return Err(format!(
            "La taille de {label} dépasse la limite autorisée ou ne correspond pas au reçu."
        ));
    }

    let capacity = usize::try_from(announced_size)
        .map_err(|_| format!("La taille de {label} ne peut pas être représentée."))?;
    let mut bytes = Vec::with_capacity(capacity);
    let mut hasher = Sha256::new();
    let mut chunk = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut chunk)
            .map_err(|error| format!("Impossible de lire {label} : {error}"))?;
        if read == 0 {
            break;
        }
        let next_len = bytes.len() as u64 + read as u64;
        if next_len > max_bytes || expected_size.is_some_and(|expected| next_len > expected) {
            return Err(format!("{label} a grandi au-delà de sa taille annoncée."));
        }
        hasher.update(&chunk[..read]);
        bytes.extend_from_slice(&chunk[..read]);
    }
    let actual_size = bytes.len() as u64;
    if actual_size != announced_size
        || expected_size.is_some_and(|expected| expected != actual_size)
    {
        return Err(format!("{label} a changé pendant sa lecture."));
    }
    Ok((bytes, format!("{:x}", hasher.finalize())))
}

fn capcut_preview_image_dimensions(bytes: &[u8], label: &str) -> Result<(u32, u32), String> {
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Format de {label} impossible à détecter : {error}"))?
        .into_dimensions()
        .map_err(|error| format!("Dimensions de {label} illisibles : {error}"))?;
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if width == 0 || height == 0 || pixels > CAPCUT_PREVIEW_IMAGE_MAX_PIXELS {
        return Err(format!(
            "Les dimensions de {label} dépassent la limite d’aperçu de 24 mégapixels."
        ));
    }
    Ok((width, height))
}

fn capcut_file_matches_bytes(path: &std::path::Path, expected: &[u8]) -> Result<bool, String> {
    let path_metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de vérifier le rapport CapCut existant : {error}"))?;
    if path_metadata.file_type().is_symlink()
        || !path_metadata.is_file()
        || path_metadata.len() != expected.len() as u64
    {
        return Ok(false);
    }
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible de lire le rapport CapCut existant : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Impossible de vérifier le rapport CapCut ouvert : {error}"))?;
    if !metadata.is_file() || metadata.len() != expected.len() as u64 {
        return Ok(false);
    }
    let mut offset = 0;
    let mut chunk = [0_u8; 64 * 1024];
    while offset < expected.len() {
        let count = (expected.len() - offset).min(chunk.len());
        file.read_exact(&mut chunk[..count])
            .map_err(|error| format!("Impossible de lire le rapport CapCut existant : {error}"))?;
        if chunk[..count] != expected[offset..offset + count] {
            return Ok(false);
        }
        offset += count;
    }
    let mut extra = [0_u8; 1];
    let count = file.read(&mut extra).map_err(|error| {
        format!("Impossible de terminer la lecture du rapport CapCut : {error}")
    })?;
    Ok(count == 0)
}

pub(super) fn write_capcut_file_idempotent(
    path: &std::path::Path,
    bytes: &[u8],
) -> Result<(), String> {
    let directory = path
        .parent()
        .ok_or_else(|| "Le rapport CapCut n’a pas de dossier parent.".to_owned())?;
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("Impossible de créer le dossier du rapport CapCut : {error}"))?;
    let directory_metadata = std::fs::symlink_metadata(directory).map_err(|error| {
        format!("Impossible de vérifier le dossier du rapport CapCut : {error}")
    })?;
    if directory_metadata.file_type().is_symlink() || !directory_metadata.is_dir() {
        return Err(
            "Le dossier du rapport CapCut doit être un dossier local ordinaire.".to_owned(),
        );
    }
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut file) => {
            if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
                drop(file);
                let cleanup = std::fs::remove_file(path);
                return Err(match cleanup {
                    Ok(()) => format!("Écriture du rapport CapCut incomplète : {error}"),
                    Err(cleanup_error) => format!(
                        "Écriture du rapport CapCut incomplète : {error}; le fichier partiel n’a pas pu être supprimé : {cleanup_error}"
                    ),
                });
            }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let metadata = std::fs::symlink_metadata(path).map_err(|error| {
                format!("Impossible de vérifier le rapport CapCut existant : {error}")
            })?;
            if metadata.file_type().is_symlink()
                || !metadata.is_file()
                || metadata.len() != bytes.len() as u64
            {
                return Err(
                    "Un rapport CapCut existant ne correspond pas à la reprise demandée."
                        .to_owned(),
                );
            }
            if capcut_file_matches_bytes(path, bytes)? {
                Ok(())
            } else {
                Err(
                    "Un rapport CapCut existant contient des données différentes; reprise refusée."
                        .to_owned(),
                )
            }
        }
        Err(error) => Err(format!("Impossible d’écrire le rapport CapCut : {error}")),
    }
}

fn write_capcut_export_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    write_capcut_export_file_with(path, bytes, |file, bytes| {
        file.write_all(bytes)?;
        file.sync_all()
    })
}

fn write_capcut_export_file_with(
    path: &std::path::Path,
    bytes: &[u8],
    write_and_sync: impl FnOnce(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| {
        format!(
            "Le dossier parent du fichier d’export CapCut est absent : {}",
            path.display()
        )
    })?;
    let filename = path.file_name().ok_or_else(|| {
        format!(
            "Le nom du fichier d’export CapCut est absent : {}",
            path.display()
        )
    })?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        filename.to_string_lossy(),
        uuid::Uuid::new_v4().simple()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("Impossible de préparer l’export CapCut : {error}"))?;
    if let Err(error) = write_and_sync(&mut file, bytes) {
        drop(file);
        let cleanup = std::fs::remove_file(&temporary);
        return Err(match cleanup {
            Ok(()) => format!("Écriture durable du fichier d’export CapCut échouée : {error}"),
            Err(cleanup_error) => format!(
                "Écriture durable du fichier d’export CapCut échouée : {error}; le fichier temporaire n’a pas pu être supprimé : {cleanup_error}"
            ),
        });
    }
    drop(file);
    replace_capcut_export_file(&temporary, path).map_err(|error| {
        let cleanup = std::fs::remove_file(&temporary);
        match cleanup {
            Ok(()) => format!("Publication atomique de l’export CapCut échouée : {error}"),
            Err(cleanup_error) => format!(
                "Publication atomique de l’export CapCut échouée : {error}; le fichier temporaire n’a pas pu être supprimé : {cleanup_error}"
            ),
        }
    })
}

#[cfg(windows)]
fn replace_capcut_export_file(
    source: &std::path::Path,
    destination: &std::path::Path,
) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }

    fn encode_path(path: &std::path::Path) -> std::io::Result<Vec<u16>> {
        let parent = path.parent().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "Dossier parent absent.")
        })?;
        let filename = path.file_name().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "Nom de fichier absent.")
        })?;
        let resolved = parent.canonicalize()?.join(filename);
        let mut encoded: Vec<u16> = resolved.as_os_str().encode_wide().collect();
        if encoded.contains(&0) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Chemin de fichier contenant un caractère NUL.",
            ));
        }
        encoded.push(0);
        Ok(encoded)
    }

    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    let source = encode_path(source)?;
    let destination = encode_path(destination)?;
    // SAFETY: Both paths are NUL-terminated UTF-16 buffers kept alive for this call.
    if unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn replace_capcut_export_file(
    source: &std::path::Path,
    destination: &std::path::Path,
) -> std::io::Result<()> {
    std::fs::rename(source, destination)
}

#[cfg(test)]
mod capcut_io_tests {
    use super::{
        CAPCUT_IO_QUEUE_MAX_JOBS, CapCutDialogReply, CapCutIoReply, CapCutIoState,
        PendingCapCutDialog, PendingCapCutIo, capcut_dialog_reply_is_current,
        capcut_dialog_reply_matches, capcut_io_queue_can_accept, capcut_io_reply_is_current,
        capcut_io_reply_matches, write_capcut_export_file, write_capcut_export_file_with,
        write_capcut_file_idempotent,
    };
    use std::io::Write;
    use std::sync::Arc;

    fn job(id: u64, generation: u64, operation: &str) -> PendingCapCutIo {
        PendingCapCutIo {
            id,
            project_id: "project-a".to_owned(),
            generation,
            operation: operation.to_owned(),
            work: Arc::new(|| -> Result<super::CapCutIoPayload, String> { Ok(Box::new(())) }),
            receiver: None,
            error: None,
        }
    }

    #[test]
    fn project_binding_advances_generation_only_when_project_changes() {
        let mut state = CapCutIoState::default();
        state.bind_context("project-a", "draft-a");
        let first = state.generation;
        state.bind_context("project-a", "draft-a");
        assert_eq!(state.generation, first);
        state.bind_context("project-a", "draft-b");
        assert_ne!(state.generation, first);
        let second = state.generation;
        state.bind_context("project-b", "draft-b");
        assert_ne!(state.generation, second);
    }

    #[test]
    fn worker_reply_requires_matching_job_project_and_generation() {
        let pending = PendingCapCutIo {
            id: 7,
            project_id: "project-a".to_owned(),
            generation: 3,
            operation: "capcut.audit.saved".to_owned(),
            work: Arc::new(|| -> Result<super::CapCutIoPayload, String> { Ok(Box::new(())) }),
            receiver: None,
            error: None,
        };
        let reply = CapCutIoReply {
            id: 7,
            project_id: "project-a".to_owned(),
            generation: 3,
            operation: "capcut.audit.saved".to_owned(),
            result: Ok(Box::new(())),
        };
        assert!(capcut_io_reply_matches(&pending, &reply));
        assert!(capcut_io_reply_is_current(
            &reply,
            "project-a",
            "project-a",
            3
        ));
        assert!(!capcut_io_reply_is_current(
            &reply,
            "project-b",
            "project-b",
            4
        ));
        let mut wrong_operation = reply;
        wrong_operation.operation = "capcut.audit.failed".to_owned();
        assert!(!capcut_io_reply_matches(&pending, &wrong_operation));
    }

    #[test]
    fn file_dialog_reply_is_bound_to_its_request_and_project_generation() {
        let pending = PendingCapCutDialog {
            id: 14,
            project_id: "project-a".to_owned(),
            generation: 5,
            intent: super::CapCutDialogIntent::ImportTemplates,
            receiver: std::sync::mpsc::sync_channel(1).1,
        };
        let reply = CapCutDialogReply {
            id: 14,
            project_id: "project-a".to_owned(),
            generation: 5,
            intent: super::CapCutDialogIntent::ImportTemplates,
            selected: None,
        };
        assert!(capcut_dialog_reply_matches(&pending, &reply));
        assert!(capcut_dialog_reply_is_current(
            &reply,
            "project-a",
            "project-a",
            5
        ));
        assert!(!capcut_dialog_reply_is_current(
            &reply,
            "project-b",
            "project-b",
            6
        ));
    }

    #[test]
    fn failed_job_keeps_identity_and_work_for_explicit_retry() {
        let mut state = CapCutIoState::default();
        state.pending = Some(PendingCapCutIo {
            id: 11,
            project_id: "project-a".to_owned(),
            generation: 2,
            operation: "motion.draft.saved".to_owned(),
            work: Arc::new(|| -> Result<super::CapCutIoPayload, String> {
                Ok(Box::new("snapshot".to_owned()))
            }),
            receiver: None,
            error: None,
        });
        state.retain_failure(11, "SQLite unavailable".to_owned());
        let pending = state.pending.as_ref().unwrap();
        assert_eq!(pending.id, 11);
        assert_eq!(pending.project_id, "project-a");
        assert_eq!(pending.generation, 2);
        assert_eq!(pending.error.as_deref(), Some("SQLite unavailable"));
        assert!(Arc::strong_count(&pending.work) >= 1);
        let retained_snapshot = (pending.work)().unwrap();
        assert_eq!(
            retained_snapshot.downcast::<String>().unwrap().as_str(),
            "snapshot"
        );
    }

    #[test]
    fn changing_context_releases_queued_reads_and_keeps_mutations() {
        let mut state = CapCutIoState::default();
        state.bind_context("project-a", "draft-a");
        state.pending = Some(job(1, state.generation, "capcut.audit.saved"));
        state
            .queued
            .push_back(job(2, state.generation, "capcut.preview.textures"));
        state
            .queued
            .push_back(job(3, state.generation, "capcut.notes.saved"));

        state.bind_context("project-b", "draft-b");

        assert_eq!(state.queued.len(), 1);
        assert_eq!(state.queued.front().unwrap().id, 3);
    }

    #[test]
    fn switching_projects_releases_stale_read_and_accepts_the_new_read() {
        let mut state = CapCutIoState::default();
        state.bind_context("project-a", "draft-a");
        let old_generation = state.generation;
        state.pending = Some(job(1, old_generation, "capcut.preview.textures"));
        state.bind_context("project-b", "draft-b");

        assert!(state.pending.is_none());
        state.pending = Some(job(2, state.generation, "capcut.preview.textures"));
        let late_error = CapCutIoReply {
            id: 1,
            project_id: "project-a".to_owned(),
            generation: old_generation,
            operation: "capcut.preview.textures".to_owned(),
            result: Err("old read failed".to_owned()),
        };
        assert!(!super::capcut_io_reply_matches(
            state.pending.as_ref().unwrap(),
            &late_error
        ));
        assert!(!state.release_stale_read_failure(99, false, "capcut.preview.textures"));
    }

    #[test]
    fn capcut_io_queue_has_a_fixed_total_capacity() {
        assert!(capcut_io_queue_can_accept(false, 0));
        assert!(capcut_io_queue_can_accept(
            true,
            CAPCUT_IO_QUEUE_MAX_JOBS - 2
        ));
        assert!(!capcut_io_queue_can_accept(
            true,
            CAPCUT_IO_QUEUE_MAX_JOBS - 1
        ));
    }

    #[test]
    fn durable_file_write_accepts_same_bytes_on_retry_and_rejects_conflicts() {
        let directory =
            std::env::temp_dir().join(format!("track-content-capcut-{}", uuid::Uuid::new_v4()));
        let path = directory.join("artifacts").join("report.json");
        let bytes = br#"{"projectId":"project-a"}"#;
        assert!(write_capcut_file_idempotent(&path, bytes).is_ok());
        assert!(write_capcut_file_idempotent(&path, bytes).is_ok());
        assert!(write_capcut_file_idempotent(&path, b"different").is_err());
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn user_selected_export_is_overwritten_and_synced_before_acknowledgement() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-capcut-export-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("report.json");
        std::fs::write(&path, b"previous content").unwrap();
        write_capcut_export_file(&path, b"new report").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new report");
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn failed_export_write_or_sync_preserves_previous_destination() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-capcut-export-failure-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("report.json");
        let previous = b"previous report";
        std::fs::write(&path, previous).unwrap();

        let write_failure = write_capcut_export_file_with(&path, b"replacement", |_, _| {
            Err(std::io::Error::other("injected write failure"))
        });
        assert!(write_failure.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), previous);

        let sync_failure = write_capcut_export_file_with(&path, b"replacement", |file, bytes| {
            file.write_all(bytes)?;
            Err(std::io::Error::other("injected sync failure"))
        });
        assert!(sync_failure.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), previous);
        let _ = std::fs::remove_dir_all(directory);
    }
}
