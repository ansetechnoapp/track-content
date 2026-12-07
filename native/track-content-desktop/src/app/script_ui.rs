//! Shared script request, polling, and tool action form UI.

use super::{
    Command, Duration, Instant, PathBuf, ProjectRegistrySyncUiState,
    TrackContentApp, Value, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, script_stdout_json,
};
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct ScriptArtifactIoState {
    ui_context: Option<egui::Context>,
    generation: u64,
    dialog_rx: Option<Receiver<Option<PathBuf>>>,
    dialog_request: Option<ScriptArtifactIoRequest>,
    worker_rx: Option<Receiver<ScriptArtifactIoReply>>,
    active_request: Option<ScriptArtifactIoRequest>,
    retry_request: Option<ScriptArtifactIoRequest>,
    status: Option<Result<String, String>>,
    status_project_id: String,
    status_run_id: Option<String>,
    text_cache: Option<ScriptArtifactTextCache>,
    motion_validation_generation: u64,
    motion_validation_rx: Option<Receiver<MotionValidationReply>>,
    motion_validation_active: Option<MotionValidationContext>,
    motion_validation_retry: Option<MotionValidationContext>,
    capcut_context: Option<CapCutScriptContext>,
    capcut_context_generation: u64,
    capcut_audit_request: Option<PendingCapCutScriptRequest>,
    capcut_preview_request: Option<PendingCapCutScriptRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CapCutScriptContext {
    project_id: String,
    draft_id: String,
    project_title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingCapCutScriptRequest {
    response_id: String,
    context: CapCutScriptContext,
    generation: u64,
    cut: Option<u64>,
}

#[derive(Clone, Copy)]
enum CapCutScriptRequestKind {
    Audit,
    Preview,
}

impl CapCutScriptRequestKind {
    fn request_id(self) -> &'static str {
        match self {
            Self::Audit => "capcut.audit",
            Self::Preview => "capcut.cut.preview",
        }
    }
}

fn capcut_script_response_is_current(
    request: &PendingCapCutScriptRequest,
    response_id: &str,
    active_context: Option<&CapCutScriptContext>,
    active_generation: u64,
) -> bool {
    request.response_id == response_id
        && Some(&request.context) == active_context
        && request.generation == active_generation
}

#[derive(Clone)]
struct ScriptArtifactIoRequest {
    generation: u64,
    project_id: String,
    draft_id: String,
    run_id: String,
    artifact_id: String,
    storage_ref: String,
    name: String,
    sha256: String,
    action: ScriptArtifactIoAction,
}

#[derive(Clone)]
pub(super) enum ScriptArtifactIoAction {
    Open,
    CopyText,
    Export(Option<PathBuf>),
}

struct ScriptArtifactIoReply {
    request: ScriptArtifactIoRequest,
    result: Result<ScriptArtifactIoOutput, String>,
}

enum ScriptArtifactIoOutput {
    Opened,
    Text(String),
    Exported(PathBuf),
}

#[derive(Clone)]
struct ScriptArtifactTextCache {
    project_id: String,
    draft_id: String,
    run_id: String,
    artifact_id: String,
    sha256: String,
    contents: String,
}

#[derive(Clone, PartialEq)]
struct MotionValidationContext {
    generation: u64,
    id: String,
    command: String,
    payload: Value,
    script_id: String,
    project_id: String,
    requested_project: String,
    request_path: String,
    request_id: String,
    request_sha256: String,
    expected_revision: i64,
    snapshot: Option<Value>,
    preflight: Option<Value>,
}

struct MotionValidationReply {
    context: MotionValidationContext,
    result: Result<(), String>,
}

impl TrackContentApp {
    fn active_capcut_script_context(&self) -> Option<CapCutScriptContext> {
        let project_id = self.shell.project_id.trim();
        let draft_id = self.shell.draft_id.trim();
        if project_id.is_empty() || draft_id.is_empty() {
            return None;
        }
        let project = self.project_catalog.projects.iter().find(|project| {
            project.project_id == project_id
                && project.draft_id.as_deref() == Some(draft_id)
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        })?;
        Some(CapCutScriptContext {
            project_id: project.project_id.clone(),
            draft_id: draft_id.to_owned(),
            project_title: project.title.clone(),
        })
    }

    fn sync_capcut_script_context(&mut self) {
        let active = self.active_capcut_script_context();
        let changed = self.scripts.artifact_io.capcut_context != active;
        if !changed {
            return;
        }
        let had_context = self.scripts.artifact_io.capcut_context.is_some();
        {
            let state = &mut self.scripts.artifact_io;
            state.capcut_context_generation =
                state.capcut_context_generation.wrapping_add(1).max(1);
            state.capcut_context = active.clone();
            state.capcut_audit_request = None;
            state.capcut_preview_request = None;
        }
        if !had_context {
            return;
        }

        let audit_matches_active = active.as_ref().is_some_and(|active| {
            self.capcut.audit_requested_context.as_ref().is_some_and(
                |(project_id, draft_id, project_title)| {
                    project_id == &active.project_id
                        && draft_id == &active.draft_id
                        && project_title == &active.project_title
                },
            )
        });
        if !audit_matches_active {
            self.capcut.audit_loading = false;
            self.capcut.audit_started_at = None;
            self.capcut.audit_requested_context = None;
        }
        let preview_matches_active = active.as_ref().is_some_and(|active| {
            self.capcut.preview_context.as_ref().is_some_and(
                |(project_id, draft_id, project_title, _)| {
                    project_id == &active.project_id
                        && draft_id == &active.draft_id
                        && project_title == &active.project_title
                },
            )
        });
        if !preview_matches_active {
            self.capcut.preview_loading = false;
            self.capcut.preview_started_at = None;
            self.capcut.preview_context = None;
        }

        self.capcut.audit_report = None;
        self.capcut.audit_report_path = None;
        self.capcut.audit_error = None;
        self.capcut.audit_notice = None;
        self.capcut.preview_paths = None;
        self.capcut.preview_textures = None;
        self.capcut.preview_error = None;
    }

    fn start_capcut_script_request(
        &mut self,
        kind: CapCutScriptRequestKind,
        payload: &Value,
    ) -> Result<String, String> {
        self.sync_capcut_script_context();
        let context = self
            .scripts
            .artifact_io
            .capcut_context
            .clone()
            .ok_or_else(|| {
                "La demande CapCut n’est plus liée au projet et au brouillon actifs.".to_owned()
            })?;
        let payload_matches = payload.get("project_id").and_then(Value::as_str)
            == Some(context.project_id.as_str())
            && payload.get("draft_id").and_then(Value::as_str) == Some(context.draft_id.as_str())
            && payload.get("project_title").and_then(Value::as_str)
                == Some(context.project_title.as_str());
        if !payload_matches {
            return Err(
                "La demande CapCut ne correspond pas au projectId, draftId et titre actifs."
                    .to_owned(),
            );
        }
        let cut = match kind {
            CapCutScriptRequestKind::Audit => None,
            CapCutScriptRequestKind::Preview => Some(
                payload
                    .get("cut")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| "Le raccord demandé pour l’aperçu est invalide.".to_owned())?,
            ),
        };
        let response_id = format!("{}:{}", kind.request_id(), uuid::Uuid::new_v4().simple());
        let request = PendingCapCutScriptRequest {
            response_id: response_id.clone(),
            context,
            generation: self.scripts.artifact_io.capcut_context_generation,
            cut,
        };
        match kind {
            CapCutScriptRequestKind::Audit => {
                self.scripts.artifact_io.capcut_audit_request = Some(request);
            }
            CapCutScriptRequestKind::Preview => {
                self.scripts.artifact_io.capcut_preview_request = Some(request);
            }
        }
        Ok(response_id)
    }

    fn consume_capcut_script_response(
        &mut self,
        kind: CapCutScriptRequestKind,
        response_id: &str,
    ) -> bool {
        let request = match kind {
            CapCutScriptRequestKind::Audit => {
                self.scripts.artifact_io.capcut_audit_request.as_ref()
            }
            CapCutScriptRequestKind::Preview => {
                self.scripts.artifact_io.capcut_preview_request.as_ref()
            }
        };
        let Some(request) = request.filter(|request| request.response_id == response_id) else {
            return false;
        };
        let ui_context_matches = match kind {
            CapCutScriptRequestKind::Audit => {
                self.capcut.audit_loading
                    && self.capcut.audit_requested_context.as_ref().is_some_and(
                        |(project_id, draft_id, project_title)| {
                            project_id == &request.context.project_id
                                && draft_id == &request.context.draft_id
                                && project_title == &request.context.project_title
                        },
                    )
            }
            CapCutScriptRequestKind::Preview => {
                self.capcut.preview_loading
                    && self.capcut.preview_context.as_ref().is_some_and(
                        |(project_id, draft_id, project_title, cut)| {
                            project_id == &request.context.project_id
                                && draft_id == &request.context.draft_id
                                && project_title == &request.context.project_title
                                && Some(*cut) == request.cut
                        },
                    )
            }
        };
        let current = ui_context_matches
            && capcut_script_response_is_current(
                request,
                response_id,
                self.scripts.artifact_io.capcut_context.as_ref(),
                self.scripts.artifact_io.capcut_context_generation,
            );
        match kind {
            CapCutScriptRequestKind::Audit => {
                self.scripts.artifact_io.capcut_audit_request = None;
                if !current {
                    self.capcut.audit_loading = false;
                    self.capcut.audit_started_at = None;
                    self.capcut.audit_requested_context = None;
                }
            }
            CapCutScriptRequestKind::Preview => {
                self.scripts.artifact_io.capcut_preview_request = None;
                if !current {
                    self.capcut.preview_loading = false;
                    self.capcut.preview_started_at = None;
                    self.capcut.preview_context = None;
                }
            }
        }
        current
    }

    pub(super) fn opentoonz_script_action_busy(&self) -> bool {
        self.scripts.pending_approval.is_some()
            || self.scripts.plan_pending
            || self.scripts.run.as_ref().is_some_and(|run| {
                run.get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            })
            || self.agent_scripts.approval_pending
            || self.agent_scripts.plan_pending
            || self.agent_scripts.run_pending
            || self.agent_scripts.run.as_ref().is_some_and(|run| {
                run.get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            })
    }

    pub(super) fn prepare_opentoonz_script_action_from_studio(
        &mut self,
        requested_script_id: &str,
    ) -> bool {
        if !matches!(
            requested_script_id,
            "opentoonz.preflight" | "opentoonz.render"
        ) {
            return false;
        }
        let previous_script_id = self.agent_scripts.selected_script_id.clone();
        let previous_inputs = self.agent_scripts.inputs.clone();
        let mut preserved_inputs = std::collections::BTreeMap::new();
        if previous_script_id.starts_with("opentoonz.") {
            for key in ["localProjectId", "manifestPath"] {
                if let Some(value) = previous_inputs.get(key) {
                    preserved_inputs.insert(key.to_owned(), value.clone());
                }
            }
        }
        let preflight_digest = self.agent_scripts.run.as_ref().and_then(|run| {
            let project_matches = run.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str());
            let completed_preflight = run.get("scriptId").and_then(Value::as_str)
                == Some("opentoonz.preflight")
                && run.get("status").and_then(Value::as_str) == Some("completed");
            if !project_matches || !completed_preflight {
                return None;
            }
            let output = script_stdout_json(run)?;
            let local_project_id = previous_inputs.get("localProjectId").map(String::as_str)?;
            let input_manifest = previous_inputs
                .get("manifestPath")
                .map(String::as_str)?
                .replace('\\', "/");
            let manifest_prefix = format!("{local_project_id}/");
            let input_manifest = input_manifest.strip_prefix(&manifest_prefix)?;
            let output_local_project_id = output
                .pointer("/project/localProjectId")
                .and_then(Value::as_str)?;
            let output_manifest = output.pointer("/manifest/path").and_then(Value::as_str)?;
            if output_local_project_id != local_project_id
                || !output_manifest.eq_ignore_ascii_case(input_manifest)
            {
                return None;
            }
            output
                .get("preflightDigest")
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
        if requested_script_id == "opentoonz.render" {
            let Some(preflight_digest) = preflight_digest else {
                return false;
            };
            preserved_inputs.insert("preflightDigest".to_owned(), preflight_digest);
        }
        self.agent_scripts.selected_script_id = requested_script_id.to_owned();
        self.agent_scripts.inputs = preserved_inputs;
        self.agent_scripts.origin = super::agent_scripts::AgentScriptsOrigin::OpenToonz;
        self.agent_scripts.clear_plan();
        self.agent_scripts.run = None;
        self.agent_scripts.selected_run_id.clear();
        self.agent_scripts.run_pending = false;
        self.agent_scripts.notice = None;
        true
    }

    pub(super) fn send_script_request(&mut self, id: &str, command: &str, payload: Value) -> bool {
        if matches!(command, "plan" | "approve" | "run")
            && matches!(
                payload.get("script_id").and_then(Value::as_str),
                Some("video.motion-sequence-preflight" | "video.motion-sequence-render")
            )
        {
            self.start_motion_request_validation(id, command, payload);
            return true;
        }
        self.send_script_request_inner(id, command, payload)
    }

    fn send_script_request_inner(&mut self, id: &str, command: &str, mut payload: Value) -> bool {
        self.sync_capcut_script_context();
        let capcut_kind = match (id, command) {
            ("capcut.audit", "capcut.audit") => Some(CapCutScriptRequestKind::Audit),
            ("capcut.cut.preview", "capcut.cut.preview") => Some(CapCutScriptRequestKind::Preview),
            _ => None,
        };
        if self.scripts.bridge.is_none() {
            if command == "approve" {
                self.clear_pending_script_approval();
            }
            if let Some(kind) = capcut_kind {
                match kind {
                    CapCutScriptRequestKind::Audit => {
                        self.capcut.audit_loading = false;
                        self.capcut.audit_started_at = None;
                        self.capcut.audit_requested_context = None;
                        self.capcut.audit_error = Some(
                            "Le moteur des scripts agents n’est pas disponible dans cette installation."
                                .to_owned(),
                        );
                    }
                    CapCutScriptRequestKind::Preview => {
                        self.capcut.preview_loading = false;
                        self.capcut.preview_started_at = None;
                        self.capcut.preview_context = None;
                        self.capcut.preview_error = Some(
                            "Le moteur des scripts agents n’est pas disponible dans cette installation."
                                .to_owned(),
                        );
                    }
                }
            }
            self.shell.error = Some(
                "Le moteur des scripts agents n’est pas disponible dans cette installation."
                    .to_owned(),
            );
            return false;
        };
        if !payload.is_object() {
            payload = json!({});
        }
        if matches!(command, "plan" | "approve" | "run")
            && matches!(
                payload.get("script_id").and_then(Value::as_str),
                Some("capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply")
            )
        {
            let requested_draft = payload
                .pointer("/inputs/draftId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let linked_project = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id);
            let valid = linked_project.is_some_and(|project| {
                project.capcut_title.as_deref() == Some(project.title.as_str())
                    && project.draft_id.as_deref() == Some(requested_draft)
                    && !requested_draft.is_empty()
            });
            if !valid {
                if command == "approve" {
                    self.clear_pending_script_approval();
                }
                self.shell.error = Some("Action bloquée : le draftId doit être celui de la liaison CapCut exacte du projet actif, avec des titres Studio et CapCut identiques.".to_owned());
                return false;
            }
        }
        if matches!(command, "plan" | "approve" | "run")
            && payload
                .get("script_id")
                .and_then(Value::as_str)
                .is_some_and(|script_id| script_id == "capcut.draft-inspect")
        {
            let requested_project = payload
                .pointer("/inputs/projectId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let requested_draft = payload
                .pointer("/inputs/draftId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let requested_title = payload
                .pointer("/inputs/projectTitle")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let linked_project = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id);
            let valid = requested_project == self.shell.project_id
                && linked_project.is_some_and(|project| {
                    project.capcut_title.as_deref() == Some(project.title.as_str())
                        && project.title == requested_title
                        && project.draft_id.as_deref() == Some(requested_draft)
                        && !requested_draft.is_empty()
                });
            if !valid {
                if command == "approve" {
                    self.clear_pending_script_approval();
                }
                self.shell.error = Some("Action bloquée : choisis un projet natif lié au draftId CapCut exact, avec des titres Studio et CapCut identiques.".to_owned());
                return false;
            }
        }
        if matches!(command, "plan" | "approve" | "run")
            && matches!(
                payload.get("script_id").and_then(Value::as_str),
                Some("video.dynamic-text-preflight" | "video.dynamic-text-render")
            )
            && self
                .project_catalog
                .projects
                .iter()
                .all(|project| project.project_id != self.shell.project_id)
        {
            if command == "approve" {
                self.clear_pending_script_approval();
            }
            self.shell.error = Some("Choisis un projet natif existant avant de précontrôler ou rendre un texte dynamique.".to_owned());
            return false;
        }
        let project_registry_sync =
            payload.get("script_id").and_then(Value::as_str) == Some("project.registry-sync");
        let capcut_request_id = if let Some(kind) = capcut_kind {
            match self.start_capcut_script_request(kind, &payload) {
                Ok(response_id) => Some(response_id),
                Err(error) => {
                    match kind {
                        CapCutScriptRequestKind::Audit => {
                            self.capcut.audit_loading = false;
                            self.capcut.audit_started_at = None;
                            self.capcut.audit_requested_context = None;
                            self.capcut.audit_error = Some(error);
                        }
                        CapCutScriptRequestKind::Preview => {
                            self.capcut.preview_loading = false;
                            self.capcut.preview_started_at = None;
                            self.capcut.preview_context = None;
                            self.capcut.preview_error = Some(error);
                        }
                    }
                    return false;
                }
            }
        } else {
            None
        };
        let request_id = if command == "approve" {
            self.scripts.approval_sequence = self.scripts.approval_sequence.wrapping_add(1);
            let request_id = format!("{id}:{}", self.scripts.approval_sequence);
            self.scripts.pending_approval_request_id = Some(request_id.clone());
            request_id
        } else if let Some(request_id) = capcut_request_id.as_ref() {
            request_id.clone()
        } else {
            id.to_owned()
        };
        let object = payload.as_object_mut().expect("objet JSON créé ci-dessus");
        object.insert("id".to_owned(), json!(request_id));
        object.insert("command".to_owned(), json!(command));
        if matches!(command, "plan" | "approve" | "run") {
            object.insert(
                "project_id".to_owned(),
                json!(if project_registry_sync {
                    "desktop-global"
                } else if self.shell.project_id.trim().is_empty() {
                    "desktop-global"
                } else {
                    self.shell.project_id.as_str()
                }),
            );
        }
        if matches!(command, "status" | "cancel") && !object.contains_key("project_id") {
            object.insert(
                "project_id".to_owned(),
                json!(if self.shell.project_id.trim().is_empty() {
                    "desktop-global"
                } else {
                    self.shell.project_id.as_str()
                }),
            );
        }
        let send_result = self
            .scripts
            .bridge
            .as_ref()
            .expect("pont vérifié avant la préparation de la requête")
            .send(payload);
        if let Err(error) = send_result {
            if command == "approve" {
                self.clear_pending_script_approval();
            }
            if let (Some(kind), Some(request_id)) = (capcut_kind, capcut_request_id.as_deref()) {
                match kind {
                    CapCutScriptRequestKind::Audit => {
                        if self
                            .scripts
                            .artifact_io
                            .capcut_audit_request
                            .as_ref()
                            .is_some_and(|request| request.response_id == request_id)
                        {
                            self.scripts.artifact_io.capcut_audit_request = None;
                        }
                        self.capcut.audit_loading = false;
                        self.capcut.audit_started_at = None;
                        self.capcut.audit_requested_context = None;
                        self.capcut.audit_error = Some(error.clone());
                    }
                    CapCutScriptRequestKind::Preview => {
                        if self
                            .scripts
                            .artifact_io
                            .capcut_preview_request
                            .as_ref()
                            .is_some_and(|request| request.response_id == request_id)
                        {
                            self.scripts.artifact_io.capcut_preview_request = None;
                        }
                        self.capcut.preview_loading = false;
                        self.capcut.preview_started_at = None;
                        self.capcut.preview_context = None;
                        self.capcut.preview_error = Some(error.clone());
                    }
                }
            }
            if id == "project.registry-sync.run" {
                self.project_catalog.registry_sync_starting = false;
                self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
                self.project_catalog.registry_sync_status =
                    format!("Synchronisation indisponible : {error}");
                self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(30);
            }
            if id == "project.registry-sync.status" {
                self.project_catalog.registry_sync_run_id = None;
                self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
                self.project_catalog.registry_sync_status = format!(
                    "Pont de synchronisation fermé : {error}. Nouvelle tentative automatique dans 30 s."
                );
                self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(30);
            }
            self.shell.error = Some(error);
            false
        } else {
            true
        }
    }

    pub(super) fn clear_pending_script_approval(&mut self) {
        self.scripts.pending_approval = None;
        self.scripts.pending_approval_request_id = None;
        self.scripts.write_confirmed = false;
    }

    fn start_motion_request_validation(&mut self, id: &str, command: &str, payload: Value) {
        if self.scripts.artifact_io.motion_validation_rx.is_some() {
            self.scripts.artifact_io.status = Some(Err(
                "Une validation du fichier Motion est déjà en cours.".to_owned(),
            ));
            self.scripts.artifact_io.status_project_id = self.shell.project_id.clone();
            self.scripts.artifact_io.status_run_id = None;
            return;
        }
        self.scripts.artifact_io.motion_validation_generation = self
            .scripts
            .artifact_io
            .motion_validation_generation
            .wrapping_add(1)
            .max(1);
        let script_id = payload
            .get("script_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let workspace = &self.workspaces.motion_workspace;
        let context = MotionValidationContext {
            generation: self.scripts.artifact_io.motion_validation_generation,
            id: id.to_owned(),
            command: command.to_owned(),
            payload: payload.clone(),
            script_id,
            project_id: self.shell.project_id.clone(),
            requested_project: payload
                .get("project_id")
                .and_then(Value::as_str)
                .unwrap_or(self.shell.project_id.as_str())
                .to_owned(),
            request_path: payload
                .pointer("/inputs/requestPath")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            request_id: workspace.request_id.clone(),
            request_sha256: workspace.request_sha256.clone(),
            expected_revision: workspace.expected_revision,
            snapshot: workspace
                .snapshot
                .as_ref()
                .and_then(|snapshot| serde_json::to_value(snapshot).ok()),
            preflight: workspace.preflight.clone(),
        };
        self.scripts.artifact_io.status_project_id = context.project_id.clone();
        self.scripts.artifact_io.status_run_id = None;
        self.workspaces.motion_workspace.error = None;
        self.scripts.artifact_io.status =
            Some(Ok("Vérification de la demande Motion en cours…".to_owned()));
        self.workspaces.motion_workspace.notice =
            Some("Vérification asynchrone de la demande Motion en cours…".to_owned());
        self.scripts.artifact_io.motion_validation_retry = None;
        let worker_context = context.clone();
        let Some(ui_context) = self
            .scripts
            .artifact_io
            .ui_context
            .clone()
            .or_else(|| self.artifacts.io.context.clone())
        else {
            let error =
                "Le contexte de l’interface n’est pas disponible pour lancer la validation."
                    .to_owned();
            if context.command == "approve" {
                self.clear_pending_script_approval();
            }
            self.scripts.artifact_io.status = Some(Err(error.clone()));
            self.scripts.artifact_io.motion_validation_retry = Some(context);
            self.workspaces.motion_workspace.error = Some(error);
            return;
        };
        match super::media_viewer_ui::spawn_ui_worker(
            ui_context,
            "motion-request-validation",
            move || MotionValidationReply {
                result: validate_motion_request_file(&worker_context),
                context: worker_context,
            },
        ) {
            Ok(receiver) => {
                self.scripts.artifact_io.motion_validation_active = Some(context);
                self.scripts.artifact_io.motion_validation_rx = Some(receiver);
            }
            Err(error) => {
                if command == "approve" {
                    self.clear_pending_script_approval();
                }
                self.workspaces.motion_workspace.error = Some(error.clone());
                self.scripts.artifact_io.status = Some(Err(error));
                self.scripts.artifact_io.motion_validation_retry = Some(context);
            }
        }
    }

    fn motion_validation_context_is_current(&self, context: &MotionValidationContext) -> bool {
        let workspace = &self.workspaces.motion_workspace;
        let active_path = workspace
            .request_path
            .as_ref()
            .map(|path| path.to_string_lossy().to_string());
        let snapshot = workspace
            .snapshot
            .as_ref()
            .and_then(|snapshot| serde_json::to_value(snapshot).ok());
        context.project_id == self.shell.project_id
            && context.requested_project == self.shell.project_id
            && context.request_path
                == context
                    .payload
                    .pointer("/inputs/requestPath")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            && Some(context.request_path.clone()) == active_path
            && context.request_id == workspace.request_id
            && context.request_sha256 == workspace.request_sha256
            && context.expected_revision == workspace.expected_revision
            && context.snapshot == snapshot
            && context.preflight == workspace.preflight
    }

    fn retry_motion_request_validation(&mut self, context: MotionValidationContext) {
        if !self.motion_validation_context_is_current(&context) {
            self.scripts.artifact_io.status = Some(Err(
                "La reprise attend le même projet et la même demande Motion.".to_owned(),
            ));
            self.scripts.artifact_io.motion_validation_retry = None;
            if context.command == "approve" {
                self.clear_pending_script_approval();
            }
            return;
        }
        self.start_motion_request_validation(&context.id, &context.command, context.payload);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_script_artifact_action(
        &mut self,
        run_id: &str,
        artifact_id: &str,
        storage_ref: &str,
        name: &str,
        sha256: &str,
        action: ScriptArtifactIoAction,
        ctx: &egui::Context,
    ) {
        self.scripts.artifact_io.ui_context = Some(ctx.clone());
        self.scripts.artifact_io.status_project_id = self.shell.project_id.clone();
        self.scripts.artifact_io.status_run_id = Some(run_id.to_owned());
        if self.scripts.artifact_io.worker_rx.is_some()
            || self.scripts.artifact_io.dialog_rx.is_some()
        {
            self.scripts.artifact_io.status =
                Some(Err("Une opération de fichier est déjà en cours.".to_owned()));
            self.scripts.artifact_io.status_project_id = self.shell.project_id.clone();
            return;
        }
        if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            self.scripts.artifact_io.status = Some(Err(
                "L’empreinte SHA-256 de ce résultat est absente ou invalide.".to_owned(),
            ));
            self.scripts.artifact_io.status_project_id = self.shell.project_id.clone();
            return;
        }
        self.scripts.artifact_io.generation =
            self.scripts.artifact_io.generation.wrapping_add(1).max(1);
        let request = ScriptArtifactIoRequest {
            generation: self.scripts.artifact_io.generation,
            project_id: self.shell.project_id.clone(),
            draft_id: self
                .draft_id_if_project(&self.shell.project_id)
                .unwrap_or_default()
                .to_owned(),
            run_id: run_id.to_owned(),
            artifact_id: artifact_id.to_owned(),
            storage_ref: storage_ref.to_owned(),
            name: name.to_owned(),
            sha256: sha256.to_owned(),
            action,
        };
        if matches!(&request.action, ScriptArtifactIoAction::CopyText)
            && let Some(cache) = self
                .scripts
                .artifact_io
                .text_cache
                .as_ref()
                .filter(|cache| {
                    cache.project_id == request.project_id
                        && cache.draft_id == request.draft_id
                        && cache.run_id == request.run_id
                        && cache.artifact_id == request.artifact_id
                        && cache.sha256 == request.sha256
                })
            && self.script_artifact_request_is_current(&request)
        {
            ctx.copy_text(cache.contents.clone());
            self.scripts.artifact_io.status_project_id = request.project_id;
            self.scripts.artifact_io.status_run_id = Some(request.run_id);
            self.scripts.artifact_io.status = Some(Ok("Contenu chargé et copié.".to_owned()));
            return;
        }
        self.scripts.artifact_io.status_project_id = request.project_id.clone();
        self.scripts.artifact_io.retry_request = None;
        if matches!(&request.action, ScriptArtifactIoAction::Export(None)) {
            self.start_script_artifact_export_dialog(request, ctx)
        } else {
            self.start_script_artifact_worker(request, ctx)
        }
    }

    fn start_script_artifact_export_dialog(
        &mut self,
        request: ScriptArtifactIoRequest,
        ctx: &egui::Context,
    ) {
        let title = format!("Enregistrer une copie de {}", request.name);
        let picker = rfd::AsyncFileDialog::new()
            .set_title(title)
            .set_file_name(&request.name);
        let future = async move {
            picker
                .save_file()
                .await
                .map(|file| file.path().to_path_buf())
        };
        match super::media_viewer_ui::spawn_ui_future(
            ctx.clone(),
            "script-artifact-export-dialog",
            future,
        ) {
            Ok(receiver) => {
                self.scripts.artifact_io.dialog_request = Some(request);
                self.scripts.artifact_io.dialog_rx = Some(receiver);
                self.scripts.artifact_io.status =
                    Some(Ok("Choix de destination en cours…".to_owned()));
            }
            Err(error) => {
                self.scripts.artifact_io.status = Some(Err(error));
                self.scripts.artifact_io.retry_request = None;
            }
        }
    }

    fn start_script_artifact_worker(
        &mut self,
        request: ScriptArtifactIoRequest,
        ctx: &egui::Context,
    ) {
        if self.scripts.artifact_io.worker_rx.is_some()
            || self.scripts.artifact_io.dialog_rx.is_some()
        {
            return;
        }
        let worker_request = request.clone();
        match super::media_viewer_ui::spawn_ui_worker(
            ctx.clone(),
            "script-artifact-file-operation",
            move || ScriptArtifactIoReply {
                result: execute_script_artifact_io(&worker_request),
                request: worker_request,
            },
        ) {
            Ok(receiver) => {
                self.scripts.artifact_io.active_request = Some(request);
                self.scripts.artifact_io.worker_rx = Some(receiver);
                self.scripts.artifact_io.status = Some(Ok("Opération en cours…".to_owned()));
            }
            Err(error) => {
                self.scripts.artifact_io.retry_request = Some(request);
                self.scripts.artifact_io.status = Some(Err(error));
            }
        }
    }

    pub(super) fn retry_script_artifact_io(&mut self, ctx: &egui::Context) {
        if let Some(context) = self.scripts.artifact_io.motion_validation_retry.clone() {
            self.retry_motion_request_validation(context);
            return;
        }
        let Some(request) = self.scripts.artifact_io.retry_request.clone() else {
            return;
        };
        let current_draft = self
            .draft_id_if_project(&self.shell.project_id)
            .unwrap_or_default()
            .to_owned();
        if request.project_id != self.shell.project_id
            || request.draft_id != current_draft
            || !self.script_artifact_request_is_current(&request)
        {
            self.scripts.artifact_io.status = Some(Err(
                "La reprise attend le même projet, brouillon, run et résultat.".to_owned(),
            ));
            return;
        }
        self.start_script_artifact_worker(request, ctx);
    }

    fn poll_script_artifact_io(&mut self, ctx: &egui::Context) {
        let motion_result = self
            .scripts
            .artifact_io
            .motion_validation_rx
            .as_ref()
            .map(Receiver::try_recv);
        match motion_result {
            Some(Ok(reply)) => {
                self.scripts.artifact_io.motion_validation_rx = None;
                let active = self.scripts.artifact_io.motion_validation_active.take();
                if active.as_ref() != Some(&reply.context) {
                    return;
                }
                let validation_result = if self.motion_validation_context_is_current(&reply.context)
                {
                    reply.result
                } else {
                    Err("La demande Motion a changé pendant sa vérification.".to_owned())
                };
                match validation_result {
                    Ok(()) => {
                        self.scripts.artifact_io.status_project_id =
                            reply.context.project_id.clone();
                        self.scripts.artifact_io.status =
                            Some(Ok("Demande Motion vérifiée; envoi au moteur…".to_owned()));
                        self.scripts.artifact_io.motion_validation_retry = None;
                        self.workspaces.motion_workspace.error = None;
                        self.workspaces.motion_workspace.notice =
                            Some("Demande Motion vérifiée; envoi au moteur…".to_owned());
                        self.send_script_request_inner(
                            &reply.context.id,
                            &reply.context.command,
                            reply.context.payload,
                        );
                    }
                    Err(error) => {
                        if reply.context.command == "approve" {
                            self.clear_pending_script_approval();
                        }
                        self.workspaces.motion_workspace.error = Some(format!(
                            "Action bloquée : la demande Motion, le projet actif ou le précontrôle ne correspond plus au brouillon soumis. {error}"
                        ));
                        self.scripts.artifact_io.status = Some(Err(error));
                        self.scripts.artifact_io.status_project_id =
                            reply.context.project_id.clone();
                        if self.motion_validation_context_is_current(&reply.context) {
                            self.scripts.artifact_io.motion_validation_retry = Some(reply.context);
                        }
                    }
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scripts.artifact_io.motion_validation_rx = None;
                if let Some(context) = self.scripts.artifact_io.motion_validation_active.take() {
                    let error =
                        "Le worker de validation Motion s’est arrêté sans résultat.".to_owned();
                    if context.command == "approve" {
                        self.clear_pending_script_approval();
                    }
                    self.workspaces.motion_workspace.error = Some(error.clone());
                    self.scripts.artifact_io.status = Some(Err(error));
                    self.scripts.artifact_io.motion_validation_retry = Some(context);
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let dialog_result = self
            .scripts
            .artifact_io
            .dialog_rx
            .as_ref()
            .map(Receiver::try_recv);
        match dialog_result {
            Some(Ok(destination)) => {
                self.scripts.artifact_io.dialog_rx = None;
                let Some(mut request) = self.scripts.artifact_io.dialog_request.take() else {
                    return;
                };
                self.scripts.artifact_io.status_project_id = request.project_id.clone();
                self.scripts.artifact_io.status_run_id = Some(request.run_id.clone());
                if request.project_id != self.shell.project_id
                    || request.draft_id
                        != self
                            .draft_id_if_project(&self.shell.project_id)
                            .unwrap_or_default()
                    || request.generation != self.scripts.artifact_io.generation
                    || !self.script_artifact_request_is_current(&request)
                {
                    self.scripts.artifact_io.status = Some(Err(
                        "Le projet a changé pendant le choix du fichier; l’export a été écarté."
                            .to_owned(),
                    ));
                    return;
                }
                if let Some(destination) = destination {
                    request.action = ScriptArtifactIoAction::Export(Some(destination));
                    self.start_script_artifact_worker(request, ctx);
                } else {
                    self.scripts.artifact_io.status = None;
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scripts.artifact_io.dialog_rx = None;
                if let Some(request) = self.scripts.artifact_io.dialog_request.take() {
                    self.scripts.artifact_io.status_project_id = request.project_id;
                    self.scripts.artifact_io.status_run_id = Some(request.run_id);
                }
                self.scripts.artifact_io.status = Some(Err(
                    "La boîte de dialogue d’export s’est arrêtée sans résultat.".to_owned(),
                ));
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let worker_result = self
            .scripts
            .artifact_io
            .worker_rx
            .as_ref()
            .map(Receiver::try_recv);
        match worker_result {
            Some(Ok(reply)) => {
                self.scripts.artifact_io.worker_rx = None;
                let request_project_id = reply.request.project_id.clone();
                self.scripts.artifact_io.status_run_id = Some(reply.request.run_id.clone());
                let active = self.scripts.artifact_io.active_request.take();
                if active.as_ref().is_none_or(|active| {
                    active.generation != reply.request.generation
                        || active.project_id != reply.request.project_id
                        || active.artifact_id != reply.request.artifact_id
                }) {
                    return;
                }
                let current_draft = self
                    .draft_id_if_project(&self.shell.project_id)
                    .unwrap_or_default()
                    .to_owned();
                let current_context = reply.request.project_id == self.shell.project_id
                    && reply.request.draft_id == current_draft
                    && self.script_artifact_request_is_current(&reply.request);
                match reply.result {
                    Err(error) => {
                        self.scripts.artifact_io.status = Some(Err(error));
                        self.scripts.artifact_io.retry_request = Some(reply.request);
                    }
                    Ok(ScriptArtifactIoOutput::Opened) => {
                        self.scripts.artifact_io.status =
                            Some(Ok(format!("Ouverture demandée : {}", reply.request.name)));
                        self.scripts.artifact_io.retry_request = None;
                    }
                    Ok(ScriptArtifactIoOutput::Exported(path)) => {
                        self.scripts.artifact_io.status =
                            Some(Ok(format!("Copie enregistrée : {}", path.display())));
                        self.scripts.artifact_io.retry_request = None;
                    }
                    Ok(ScriptArtifactIoOutput::Text(contents)) => {
                        if current_context {
                            self.scripts.artifact_io.text_cache = Some(ScriptArtifactTextCache {
                                project_id: reply.request.project_id.clone(),
                                draft_id: reply.request.draft_id.clone(),
                                run_id: reply.request.run_id.clone(),
                                artifact_id: reply.request.artifact_id.clone(),
                                sha256: reply.request.sha256.clone(),
                                contents: contents.clone(),
                            });
                            ctx.copy_text(contents);
                            self.scripts.artifact_io.status =
                                Some(Ok("Contenu chargé et copié.".to_owned()));
                        } else {
                            self.scripts.artifact_io.status = Some(Err(
                                "Le contenu lu a été écarté après le changement de projet ou brouillon."
                                    .to_owned(),
                            ));
                        }
                        self.scripts.artifact_io.retry_request = None;
                    }
                }
                self.scripts.artifact_io.status_project_id = request_project_id;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scripts.artifact_io.worker_rx = None;
                if let Some(request) = self.scripts.artifact_io.active_request.take() {
                    self.scripts.artifact_io.status_project_id = request.project_id.clone();
                    self.scripts.artifact_io.status_run_id = Some(request.run_id.clone());
                    self.scripts.artifact_io.status = Some(Err(
                        "Le worker de fichier du script s’est arrêté sans résultat.".to_owned(),
                    ));
                    self.scripts.artifact_io.retry_request = Some(request);
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn current_audacity_artifact_run_id(&self) -> Option<String> {
        let selected_run = self.scripts.run.as_ref().filter(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("audacity.run-files")
                && run.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
        });
        selected_run
            .and_then(|run| {
                script_stdout_json(run)
                    .and_then(|result| {
                        result
                            .get("runId")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .or_else(|| run.get("runId").and_then(Value::as_str).map(str::to_owned))
            })
            .or_else(|| {
                self.audacity
                    .run_files_result
                    .as_ref()
                    .and_then(|result| result.get("runId"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
    }

    fn script_artifact_request_is_current(&self, request: &ScriptArtifactIoRequest) -> bool {
        if self.current_audacity_artifact_run_id().as_deref() != Some(request.run_id.as_str()) {
            return false;
        }
        let result = self
            .scripts
            .run
            .as_ref()
            .filter(|run| {
                run.get("scriptId").and_then(Value::as_str) == Some("audacity.run-files")
                    && run.get("projectId").and_then(Value::as_str)
                        == Some(self.shell.project_id.as_str())
            })
            .and_then(script_stdout_json)
            .filter(|result| {
                result.get("format").and_then(Value::as_str)
                    == Some("track-content-audacity-run-files-v1")
                    && result.get("runId").and_then(Value::as_str) == Some(request.run_id.as_str())
            })
            .or_else(|| {
                self.audacity
                    .run_files_result
                    .as_ref()
                    .filter(|result| {
                        result.get("format").and_then(Value::as_str)
                            == Some("track-content-audacity-run-files-v1")
                            && result.get("runId").and_then(Value::as_str)
                                == Some(request.run_id.as_str())
                    })
                    .cloned()
            });
        result
            .as_ref()
            .and_then(|result| result.get("files"))
            .and_then(Value::as_array)
            .is_some_and(|files| {
                files.iter().any(|item| {
                    let storage_ref = item
                        .get("storageRef")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let artifact_id = item
                        .get("artifactId")
                        .and_then(Value::as_str)
                        .filter(|artifact_id| !artifact_id.is_empty())
                        .unwrap_or(storage_ref);
                    item.get("available").and_then(Value::as_bool) == Some(true)
                        && artifact_id == request.artifact_id
                        && storage_ref == request.storage_ref
                        && item.get("sha256").and_then(Value::as_str)
                            == Some(request.sha256.as_str())
                })
            })
    }

    pub(super) fn poll_script_bridge(&mut self, ctx: &egui::Context) {
        self.sync_capcut_script_context();
        self.scripts.artifact_io.ui_context = Some(ctx.clone());
        self.poll_script_artifact_io(ctx);
        let mut responses = Vec::new();
        if let Some(bridge) = &self.scripts.bridge {
            loop {
                match bridge.try_recv() {
                    Ok(Some(response)) => responses.push(response),
                    Ok(None) => break,
                    Err(error) => {
                        if self.project_catalog.registry_sync_starting
                            || self.project_catalog.registry_sync_run_id.is_some()
                        {
                            self.project_catalog.registry_sync_starting = false;
                            self.project_catalog.registry_sync_run_id = None;
                            self.project_catalog.registry_sync_state =
                                ProjectRegistrySyncUiState::Failed;
                            self.project_catalog.registry_sync_status = format!(
                                "Pont de synchronisation fermé : {error}. Nouvelle tentative automatique dans 30 s."
                            );
                            self.project_catalog.next_registry_sync =
                                Instant::now() + Duration::from_secs(30);
                        }
                        self.shell.error = Some(error);
                        break;
                    }
                }
            }
        }
        for response in responses {
            if self.handle_agent_scripts_bridge_response(&response) {
                continue;
            }
            let response_id = response
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let id = if response_id.starts_with("capcut.audit:") {
                if !self.consume_capcut_script_response(CapCutScriptRequestKind::Audit, response_id)
                {
                    continue;
                }
                "capcut.audit"
            } else if response_id.starts_with("capcut.cut.preview:") {
                if !self
                    .consume_capcut_script_response(CapCutScriptRequestKind::Preview, response_id)
                {
                    continue;
                }
                "capcut.cut.preview"
            } else if matches!(response_id, "capcut.audit" | "capcut.cut.preview") {
                // CapCut requests carry a per-request token; legacy constant IDs cannot
                // distinguish an old response from a newer request for another project.
                continue;
            } else if response_id.starts_with("scripts.approve:") {
                if self.scripts.pending_approval_request_id.as_deref() != Some(response_id) {
                    continue;
                }
                "scripts.approve"
            } else if response_id.starts_with("module-action.approve:") {
                if self.scripts.pending_approval_request_id.as_deref() != Some(response_id) {
                    continue;
                }
                "module-action.approve"
            } else {
                response_id
            };
            if let Some(error) = response.get("error").and_then(Value::as_str) {
                if id == "project.registry-sync.run" {
                    self.project_catalog.registry_sync_starting = false;
                    self.project_catalog.registry_sync_run_id = None;
                    self.refresh_projects();
                    self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
                    self.project_catalog.registry_sync_status = format!(
                        "Synchronisation indisponible : {error}. Nouvelle tentative automatique dans 30 s."
                    );
                    self.project_catalog.next_registry_sync =
                        Instant::now() + Duration::from_secs(30);
                    continue;
                }
                if id == "project.registry-sync.status" {
                    self.project_catalog.registry_sync_run_id = None;
                    self.refresh_projects();
                    self.project_catalog.registry_sync_status =
                        format!("État de synchronisation indisponible : {error}");
                    self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
                    self.project_catalog.next_registry_sync =
                        Instant::now() + Duration::from_secs(30);
                    continue;
                }
                if id == "capcut.audit" {
                    self.capcut.audit_loading = false;
                    let duration_ms = self
                        .capcut
                        .audit_started_at
                        .take()
                        .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                        .unwrap_or_default();
                    let context = self.capcut.audit_requested_context.take();
                    self.capcut.audit_error = Some(error.to_owned());
                    if let Some(context) = context {
                        self.record_capcut_audit_failure(&context, error, duration_ms);
                    }
                    continue;
                }
                if id == "capcut.cut.preview" {
                    self.capcut.preview_loading = false;
                    let context = self.capcut.preview_context.take();
                    let started = self.capcut.preview_started_at.take();
                    self.capcut.preview_error = Some(error.to_owned());
                    if let (Some(context), Some((_, started_at_ms))) = (context, started) {
                        self.record_capcut_preview_failure(&context, error, started_at_ms);
                    }
                    continue;
                }
                if id == "vectorize.sources" {
                    self.vectorize.loading = false;
                    self.vectorize.request_started_at = None;
                    self.vectorize.error = Some(error.to_owned());
                    self.vectorize.pending_studio_target = None;
                    self.shell.error = Some(error.to_owned());
                    continue;
                }
                if matches!(
                    id,
                    "scripts.approve"
                        | "module-action.approve"
                        | "scripts.run"
                        | "module-action.run"
                ) {
                    self.clear_pending_script_approval();
                }
                if id == "scripts.plan" {
                    self.scripts.plan_pending = false;
                }
                if matches!(id, "scripts.plan" | "module-action.plan") {
                    self.scripts.plan_project_id.clear();
                }
                self.shell.error = Some(error.to_owned());
                continue;
            }
            let Some(result) = response.get("result") else {
                continue;
            };
            if id == "project.registry-sync.run" {
                self.project_catalog.registry_sync_starting = false;
                self.project_catalog.registry_sync_run_id = result
                    .get("runId")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if self.project_catalog.registry_sync_run_id.is_some() {
                    self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Running;
                    self.project_catalog.registry_sync_status =
                        "Synchronisation des projets en cours…".to_owned();
                    self.project_catalog.next_registry_sync = Instant::now();
                } else {
                    self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
                    self.project_catalog.registry_sync_status = "Le moteur n’a pas retourné l’identifiant du run; nouvelle tentative automatique dans 30 s.".to_owned();
                    self.project_catalog.next_registry_sync =
                        Instant::now() + Duration::from_secs(30);
                }
                continue;
            }
            if id == "project.registry-sync.status" {
                match result
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                {
                    "completed" => {
                        let receipt = result
                            .get("logs")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .rev()
                            .find(|entry| {
                                entry.get("stream").and_then(Value::as_str) == Some("stdout")
                            })
                            .and_then(|entry| entry.get("message"))
                            .and_then(Value::as_str)
                            .and_then(|message| serde_json::from_str::<Value>(message.trim()).ok());
                        self.project_catalog.registry_sync_run_id = None;
                        if let Some(receipt) = receipt {
                            self.project_catalog.registry_sync_receipt = Some(receipt);
                            self.project_catalog.registry_sync_state =
                                ProjectRegistrySyncUiState::Running;
                            self.project_catalog.registry_sync_status =
                                "Synchronisation terminée; relecture du registre local en cours…"
                                    .to_owned();
                            self.project_catalog.next_registry_sync =
                                Instant::now() + Duration::from_secs(5);
                            self.refresh_projects();
                        } else {
                            self.project_catalog.registry_sync_state =
                                ProjectRegistrySyncUiState::Failed;
                            self.project_catalog.registry_sync_status = "Synchronisation terminée sans reçu; nouvelle tentative automatique dans 30 s.".to_owned();
                            self.project_catalog.next_registry_sync =
                                Instant::now() + Duration::from_secs(30);
                        }
                    }
                    "failed" | "cancelled" => {
                        self.refresh_projects();
                        let diagnostic = result
                            .get("logs")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .rev()
                            .find(|entry| {
                                entry.get("stream").and_then(Value::as_str) == Some("stderr")
                            })
                            .and_then(|entry| entry.get("message"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|message| !message.is_empty());
                        let reason = diagnostic
                            .or_else(|| result.get("error").and_then(Value::as_str))
                            .unwrap_or("erreur inconnue");
                        self.project_catalog.registry_sync_state =
                            ProjectRegistrySyncUiState::Failed;
                        self.project_catalog.registry_sync_status = format!(
                            "Synchronisation suspendue : {reason}. Nouvelle tentative automatique dans 30 s."
                        );
                        self.project_catalog.registry_sync_run_id = None;
                        self.project_catalog.next_registry_sync =
                            Instant::now() + Duration::from_secs(30);
                    }
                    "queued" | "running" => {
                        self.project_catalog.registry_sync_state =
                            ProjectRegistrySyncUiState::Running;
                        self.project_catalog.registry_sync_status =
                            "Synchronisation des projets en cours…".to_owned();
                        self.project_catalog.next_registry_sync =
                            Instant::now() + Duration::from_secs(2);
                    }
                    other => {
                        self.project_catalog.registry_sync_state =
                            ProjectRegistrySyncUiState::Failed;
                        self.project_catalog.registry_sync_status = format!(
                            "État de synchronisation invalide ({other}); nouvelle tentative automatique dans 30 s."
                        );
                        self.project_catalog.registry_sync_run_id = None;
                        self.project_catalog.next_registry_sync =
                            Instant::now() + Duration::from_secs(30);
                    }
                }
                continue;
            }
            match id {
                "capcut.audit" => {
                    self.capcut.audit_loading = false;
                    let duration_ms = self
                        .capcut
                        .audit_started_at
                        .take()
                        .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                        .unwrap_or_default();
                    let context = self.capcut.audit_requested_context.take();
                    let matches_request =
                        context
                            .as_ref()
                            .is_some_and(|(project_id, draft_id, title)| {
                                result.get("format").and_then(Value::as_str)
                                    == Some("track-content-capcut-control-audit-v1")
                                    && result.get("projectId").and_then(Value::as_str)
                                        == Some(project_id.as_str())
                                    && result.get("draftId").and_then(Value::as_str)
                                        == Some(draft_id.as_str())
                                    && result.get("projectTitle").and_then(Value::as_str)
                                        == Some(title.as_str())
                            });
                    if !matches_request {
                        let error = "Le reçu d’audit ne correspond pas au contexte CapCut demandé.";
                        self.capcut.audit_error = Some(error.to_owned());
                        if let Some(context) = context {
                            self.record_capcut_audit_failure(&context, error, duration_ms);
                        }
                        continue;
                    }
                    self.capcut.audit_report = Some(result.clone());
                    self.capcut.audit_error = None;
                    self.record_capcut_audit_operation(result, duration_ms);
                }
                "capcut.cut.preview" => self.record_capcut_preview_result(result),
                "vectorize.sources" => {
                    self.vectorize.loading = false;
                    let request_started = self.vectorize.request_started_at.take();
                    let active = self
                        .project_catalog
                        .projects
                        .iter()
                        .find(|project| project.project_id == self.shell.project_id);
                    let result_matches_active = active.is_some_and(|project| {
                        project.capcut_title.as_deref() == Some(project.title.as_str())
                            && project.draft_id.as_deref()
                                == result.get("draftId").and_then(Value::as_str)
                            && project.title
                                == result
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                            && project.project_id
                                == result
                                    .get("projectId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                            && self.shell.draft_id
                                == project.draft_id.as_deref().unwrap_or_default()
                    });
                    if !result_matches_active {
                        self.vectorize.error = Some("Résultat ignoré : la liaison CapCut ou le projet actif a changé pendant l’inspection.".to_owned());
                        self.vectorize.pending_studio_target = None;
                        continue;
                    }
                    self.vectorize.sources_report = Some(result.clone());
                    self.vectorize.error = None;
                    let target = self.vectorize.pending_studio_target.clone();
                    let selected_media_id = if let Some(target) = target.as_ref() {
                        if target.project_id != self.shell.project_id {
                            self.vectorize.error = Some(
                                "Le projet a changé avant la sélection de la source Vectorize."
                                    .to_owned(),
                            );
                            self.vectorize.pending_studio_target = None;
                            None
                        } else {
                            result
                                .get("images")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .find(|image| {
                                    image.get("kind").and_then(Value::as_str) == Some("photo")
                                        && image.get("available").and_then(Value::as_bool)
                                            == Some(true)
                                        && image.get("path").and_then(Value::as_str).is_some_and(
                                            |path| {
                                                super::vectorize_support::vectorize_paths_match(
                                                    &target.source_path,
                                                    path,
                                                )
                                            },
                                        )
                                })
                                .and_then(|image| image.get("mediaId"))
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                                .or_else(|| {
                                    self.vectorize.error = Some(
                                        "Cette image du montage ne figure pas parmi les photos disponibles du brouillon CapCut lié."
                                            .to_owned(),
                                    );
                                    self.vectorize.pending_studio_target = None;
                                    None
                                })
                        }
                    } else {
                        result
                        .get("images")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .find(|image| {
                            image.get("kind").and_then(Value::as_str) == Some("photo")
                                && image.get("available").and_then(Value::as_bool) == Some(true)
                        })
                        .and_then(|image| image.get("mediaId"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                    };
                    self.vectorize.selected_media_id = selected_media_id.unwrap_or_default();
                    self.shell.error = self.vectorize.error.clone();
                    self.vectorize.preflight = None;
                    self.agent_scripts.clear_plan();
                    self.vectorize.notice = Some(format!(
                        "{} image(s) recensée(s) dans le brouillon CapCut lié.",
                        result
                            .get("images")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter(
                                |image| image.get("kind").and_then(Value::as_str) == Some("photo")
                            )
                            .count()
                    ));
                    if target.is_some() && !self.vectorize.selected_media_id.is_empty() {
                        self.shell.module_action_id = "vectorize.preflight".to_owned();
                        self.agent_scripts.selected_script_id = "vectorize.preflight".to_owned();
                        self.agent_scripts.run = None;
                        self.agent_scripts.selected_run_id.clear();
                        self.agent_scripts.run_pending = false;
                        self.agent_scripts.origin = super::agent_scripts::AgentScriptsOrigin::Vectorize;
                        self.agent_scripts.clear_plan();
                        self.sync_vectorize_script_inputs();
                        self.vectorize.notice = Some(
                            "Source du montage retrouvée dans le brouillon lié. Lance le précontrôle dans Scripts agents; le rendu demandera ensuite une confirmation Desktop."
                                .to_owned(),
                        );
                        self.open_agent_scripts_for_vectorize();
                    }
                    if let Some(started) = request_started {
                        self.record_vectorize_sources_operation(
                            result,
                            started.elapsed().as_millis().min(i64::MAX as u128) as i64,
                        );
                    }
                }
                "scripts.catalog" => {
                    self.scripts.catalog = result
                        .get("scripts")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    if self.scripts.selected_id.is_empty() {
                        self.scripts.selected_id = self
                            .scripts
                            .catalog
                            .first()
                            .and_then(|script| script.get("id"))
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                    }
                }
                "scripts.history" => {
                    self.scripts.history = result.as_array().cloned().unwrap_or_default();
                    let mut motion_sequence_runs = self.scripts.history.clone();
                    motion_sequence_runs.sort_by_key(|run| {
                        run.get("createdAt")
                            .and_then(parse_run_timestamp_ms)
                            .unwrap_or_default()
                    });
                    for run in motion_sequence_runs {
                        self.process_motion_sequence_script_result(&run);
                        self.process_motion_template_script_result(&run);
                    }
                    for run in self.scripts.history.clone() {
                        self.process_audacity_script_result(&run);
                        self.process_capcut_transition_script_result(&run);
                    }
                }
                "scripts.plan" | "module-action.plan" => {
                    self.scripts.plan = Some(result.clone());
                    if id == "scripts.plan" {
                        self.scripts.plan_pending = false;
                    }
                    self.shell.error = None;
                    if id == "module-action.plan" {
                        self.finish_audacity_watch_poll_plan(result);
                    } else {
                        self.scripts.stage = 1;
                    }
                }
                "scripts.approve" | "module-action.approve" => {
                    if let Some(mut payload) = self.scripts.pending_approval.clone() {
                        let payload_script_id = payload
                            .get("script_id")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let expected_project_id = if self.shell.project_id.is_empty() {
                            "desktop-global"
                        } else {
                            self.shell.project_id.as_str()
                        };
                        let payload_project_matches =
                            payload.get("project_id").and_then(Value::as_str)
                                == Some(expected_project_id);
                        let plan_still_matches = if id == "module-action.approve" {
                            let current_inputs = json!(self.scripts.inputs);
                            payload_script_id == self.shell.module_action_id
                                && self.scripts.plan_project_id.as_str()
                                    == self.shell.project_id.as_str()
                                && self.scripts.plan.as_ref().is_some_and(|plan| {
                                    plan.pointer("/script/id").and_then(Value::as_str)
                                        == Some(payload_script_id)
                                        && plan.get("resolved_inputs") == Some(&current_inputs)
                                })
                        } else {
                            payload_script_id == self.scripts.selected_id
                                && self.script_plan_matches_selection()
                        };
                        if !payload_project_matches || !plan_still_matches {
                            self.clear_pending_script_approval();
                            self.shell.notice = Some(
                                "Le contexte a changé pendant la confirmation; le reçu n’a pas démarré l’action. Précontrôle à refaire.".to_owned(),
                            );
                            continue;
                        }
                        if let Some(approval_id) = result.get("approval_id").cloned() {
                            self.scripts.pending_approval_request_id = None;
                            payload
                                .as_object_mut()
                                .expect("la charge utile en attente est un objet")
                                .insert("approval_id".to_owned(), approval_id);
                            self.scripts.pending_approval = Some(payload.clone());
                            self.shell.notice = Some(
                                "Le reçu de confirmation est prêt; démarrage transmis au moteur natif.".to_owned(),
                            );
                            self.send_script_request("scripts.run", "run", payload);
                        } else {
                            self.clear_pending_script_approval();
                            self.shell.error = Some(
                                "Le moteur n’a pas produit de reçu de confirmation.".to_owned(),
                            );
                        }
                    }
                }
                "scripts.run" | "module-action.run" => {
                    self.scripts.run = Some(result.clone());
                    if id == "scripts.run" {
                        self.record_external_agent_script_run(result);
                    }
                    self.scripts.plan = None;
                    self.scripts.plan_pending = false;
                    self.scripts.plan_project_id.clear();
                    self.clear_pending_script_approval();
                    self.shell.error = None;
                    if id == "scripts.run" {
                        self.scripts.stage = 3;
                    }
                    self.scripts.next_status_poll = Instant::now();
                    self.process_motion_sequence_script_result(result);
                    self.process_motion_template_script_result(result);
                    self.process_voice_tts_script_result(result);
                    self.process_hyperframes_script_result(result);
                    self.process_vectorize_script_result(result);
                    self.process_audacity_script_result(result);
                    self.process_capcut_transition_script_result(result);
                }
                "scripts.status"
                | "scripts.cancel"
                | "module-action.status"
                | "module-action.cancel" => {
                    if !result.is_null() {
                        self.scripts.run = Some(result.clone());
                        if matches!(id, "scripts.status" | "scripts.cancel") {
                            self.record_external_agent_script_run(result);
                        }
                    }
                    if matches!(id, "scripts.status" | "module-action.status")
                        && result
                            .get("status")
                            .and_then(Value::as_str)
                            .is_some_and(|status| !matches!(status, "queued" | "running"))
                    {
                        self.process_motion_sequence_script_result(result);
                        self.process_motion_template_script_result(result);
                        self.process_voice_tts_script_result(result);
                        self.process_hyperframes_script_result(result);
                        self.process_vectorize_script_result(result);
                        self.process_audacity_script_result(result);
                        self.process_capcut_transition_script_result(result);
                        let project_id = result
                            .get("projectId")
                            .and_then(Value::as_str)
                            .unwrap_or("desktop-global");
                        self.send_script_request(
                            "scripts.history",
                            "runs",
                            json!({"project_id": project_id}),
                        );
                    }
                    if matches!(id, "scripts.cancel" | "module-action.cancel") {
                        self.shell.notice = Some(
                            "Annulation demandée au moteur. Le processus termine son nettoyage."
                                .to_owned(),
                        );
                    }
                }
                _ => {}
            }
        }

        let active_run = self.scripts.run.as_ref().and_then(|run| {
            let status = run.get("status")?.as_str()?;
            if matches!(status, "queued" | "running") {
                Some((
                    run.get("runId")?.as_str()?.to_owned(),
                    run.get("projectId")?.as_str()?.to_owned(),
                ))
            } else {
                None
            }
        });
        if let Some((run_id, project_id)) = active_run
            && Instant::now() >= self.scripts.next_status_poll {
                self.send_script_request(
                    "scripts.status",
                    "status",
                    json!({"run_id": run_id, "project_id": project_id}),
                );
                self.scripts.next_status_poll = Instant::now() + Duration::from_millis(800);
            }
        self.poll_agent_scripts_run(ctx);
    }


    pub(super) fn script_plan_matches_selection(&self) -> bool {
        let current_inputs = json!(self.scripts.inputs);
        let Some(plan) = self.scripts.plan.as_ref() else {
            return false;
        };
        let plan_script_id = plan.pointer("/script/id").and_then(Value::as_str);
        let context_matches = self
            .scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str) == Some(self.scripts.selected_id.as_str())
            })
            .is_some_and(|script| {
                let inputs = script
                    .get("inputs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                inputs.iter().all(|definition| {
                    let id = definition
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let current = self.scripts.inputs.get(id).map(String::as_str);
                    match id {
                        "projectId" => current == Some(self.shell.project_id.as_str()),
                        "draftId"
                            if matches!(
                                self.scripts.selected_id.as_str(),
                                "capcut.caption-conversion-preflight"
                                    | "capcut.caption-conversion-apply"
                            ) =>
                        {
                            current == Some(self.shell.draft_id.as_str())
                        }
                        "requestPath"
                            if matches!(
                                self.scripts.selected_id.as_str(),
                                "video.motion-template-preflight" | "video.motion-template-render"
                            ) =>
                        {
                            self.workspaces
                                .motion_template_workspace
                                .request_path
                                .as_ref()
                                .map(|path| path.display().to_string())
                                .as_deref()
                                == current
                        }
                        _ => true,
                    }
                })
            });
        context_matches
            && self.scripts.plan_project_id.as_str() == self.shell.project_id.as_str()
            && (self.scripts.selected_id != "vectorize.run"
                || self.vectorize_preflight_matches_current())
            && (plan_script_id.is_none()
                || plan_script_id == Some(self.scripts.selected_id.as_str()))
            && plan.get("resolved_inputs") == Some(&current_inputs)
    }

    pub(super) fn script_requires_approval(&self) -> bool {
        self.scripts
            .plan
            .as_ref()
            .and_then(|plan| plan.get("requires_human_approval"))
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                self.scripts
                    .catalog
                    .iter()
                    .find(|script| {
                        script.get("id").and_then(Value::as_str)
                            == Some(self.scripts.selected_id.as_str())
                    })
                    .and_then(|script| script.get("risk"))
                    .and_then(Value::as_str)
                    .is_some_and(|risk| risk != "read")
            })
    }

    pub(super) fn draft_id_if_project(&self, project_id: &str) -> Option<&str> {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .and_then(|project| project.draft_id.as_deref())
    }



}

fn validate_motion_request_file(context: &MotionValidationContext) -> Result<(), String> {
    let (request, request_sha256) =
        crate::motion::read_sequence_render_request(&context.request_path)?;
    let request_matches = request.project_id == context.requested_project
        && request.project_id == context.project_id
        && request.request_id == context.request_id
        && request_sha256 == context.request_sha256
        && request.expected_revision == context.expected_revision
        && serde_json::to_value(&request.snapshot).ok() == context.snapshot;
    if !request_matches {
        return Err(
            "La demande ne correspond plus au projet, à la révision ou au brouillon Motion actif."
                .to_owned(),
        );
    }
    let preflight_matches = context.script_id == "video.motion-sequence-preflight"
        || context.preflight.as_ref().is_some_and(|preflight| {
            crate::motion::validate_sequence_preflight(&request, &request_sha256, preflight).is_ok()
        });
    if !preflight_matches {
        return Err("Le précontrôle Motion ne correspond plus à la demande active.".to_owned());
    }
    Ok(())
}

pub(super) fn script_artifact_io_status_ui(
    ui: &mut egui::Ui,
    state: &mut ScriptArtifactIoState,
    project_id: &str,
    selected_run_id: &str,
) -> bool {
    let status_is_current = state.status_project_id == project_id
        && state
            .status_run_id
            .as_ref()
            .is_none_or(|run_id| run_id == selected_run_id);
    if !status_is_current {
        return false;
    }

    if state.worker_rx.is_some()
        || state.dialog_rx.is_some()
        || state.motion_validation_rx.is_some()
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Opération de fichier en cours…");
        });
    }
    if let Some(status) = &state.status {
        match status {
            Ok(message) => {
                ui.colored_label(crate::ui_theme::success(ui), message);
            }
            Err(error) => {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        }
    }
    (state.retry_request.is_some() || state.motion_validation_retry.is_some())
        && ui.button("Réessayer l’accès au résultat").clicked()
}

fn execute_script_artifact_io(
    request: &ScriptArtifactIoRequest,
) -> Result<ScriptArtifactIoOutput, String> {
    let path = local_desktop_artifact_path(&request.storage_ref)?;
    match &request.action {
        ScriptArtifactIoAction::Open => {
            crate::artifact_access::verify_controlled(&path, &request.sha256, || Ok(()))?;
            Command::new("explorer.exe")
                .arg(&path)
                .spawn()
                .map_err(|error| format!("Impossible d’ouvrir le résultat : {error}"))?;
            Ok(ScriptArtifactIoOutput::Opened)
        }
        ScriptArtifactIoAction::CopyText => {
            crate::artifact_access::text(&path, &request.sha256).map(ScriptArtifactIoOutput::Text)
        }
        ScriptArtifactIoAction::Export(Some(destination)) => {
            crate::artifact_access::export_controlled(&path, &request.sha256, destination, || {
                Ok(())
            })?;
            Ok(ScriptArtifactIoOutput::Exported(destination.clone()))
        }
        ScriptArtifactIoAction::Export(None) => {
            Err("La destination de copie n’a pas été sélectionnée.".to_owned())
        }
    }
}

#[cfg(test)]
mod capcut_script_request_tests {
    use super::{
        CapCutScriptContext, PendingCapCutScriptRequest, capcut_script_response_is_current,
    };

    fn request(
        response_id: &str,
        project_id: &str,
        draft_id: &str,
        generation: u64,
    ) -> PendingCapCutScriptRequest {
        PendingCapCutScriptRequest {
            response_id: response_id.to_owned(),
            context: CapCutScriptContext {
                project_id: project_id.to_owned(),
                draft_id: draft_id.to_owned(),
                project_title: format!("title-{project_id}"),
            },
            generation,
            cut: None,
        }
    }

    #[test]
    fn late_audit_success_and_error_from_a_are_rejected_after_switch_to_b() {
        let request = request("capcut.audit:request-a", "project-a", "draft-a", 4);
        let active_b = CapCutScriptContext {
            project_id: "project-b".to_owned(),
            draft_id: "draft-b".to_owned(),
            project_title: "title-project-b".to_owned(),
        };

        // Success and error replies use this gate before changing UI state or writing
        // an operation record, so neither outcome can leak from A into B.
        for reply_kind in ["success", "error"] {
            assert!(
                !capcut_script_response_is_current(
                    &request,
                    "capcut.audit:request-a",
                    Some(&active_b),
                    5,
                ),
                "late {reply_kind} for A must be dropped while B is active"
            );
        }
    }

    #[test]
    fn capcut_response_requires_exact_request_id_and_generation() {
        let request = request("capcut.cut.preview:request-a", "project-a", "draft-a", 8);
        let active_a = request.context.clone();
        assert!(!capcut_script_response_is_current(
            &request,
            "capcut.cut.preview:request-b",
            Some(&active_a),
            8,
        ));
        assert!(!capcut_script_response_is_current(
            &request,
            "capcut.cut.preview:request-a",
            Some(&active_a),
            9,
        ));
    }
}
