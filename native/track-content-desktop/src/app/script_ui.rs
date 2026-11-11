//! Shared script request, polling, and tool action form UI.

use super::{
    ArtifactAction, Command, Duration, Instant, Path, PathBuf, ProjectRegistrySyncUiState, Screen,
    TrackContentApp, Value, WorkspaceTab, audacity_audio_comparison_candidates, egui, json,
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
    audacity_validation_generation: u64,
    audacity_validation_rx: Option<Receiver<AudacityFileValidationReply>>,
    audacity_validation_active: Option<AudacityFileValidationContext>,
    audacity_validation_result: Option<(AudacityFileValidationContext, Result<(), String>)>,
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
enum ScriptArtifactIoAction {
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

#[derive(Clone, PartialEq)]
struct AudacityFileValidationContext {
    generation: u64,
    project_id: String,
    project_path: String,
    project_title: String,
    app_version: String,
}

struct AudacityFileValidationReply {
    context: AudacityFileValidationContext,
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
        let previous_script_id = self.scripts.selected_id.clone();
        let previous_inputs = self.scripts.inputs.clone();
        let mut preserved_inputs = std::collections::BTreeMap::new();
        if previous_script_id.starts_with("opentoonz.") {
            for key in ["localProjectId", "manifestPath"] {
                if let Some(value) = previous_inputs.get(key) {
                    preserved_inputs.insert(key.to_owned(), value.clone());
                }
            }
        }
        let preflight_digest = self.scripts.run.as_ref().and_then(|run| {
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
        self.scripts.selected_id = requested_script_id.to_owned();
        self.scripts.inputs = preserved_inputs;
        self.scripts.search.clear();
        self.scripts.family_filter = "Tout".to_owned();
        self.scripts.plan = None;
        self.scripts.plan_pending = false;
        self.scripts.plan_project_id.clear();
        self.scripts.stage = 0;
        self.clear_pending_script_approval();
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
                .is_some_and(|script_id| script_id.starts_with("capcut.visual-variation-"))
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
                self.visual_variation.error = Some("Action bloquée : choisis un projet natif lié au draftId CapCut exact, avec des titres Studio et CapCut identiques.".to_owned());
                return false;
            }
        }
        if matches!(command, "plan" | "approve" | "run")
            && payload
                .get("script_id")
                .and_then(Value::as_str)
                .is_some_and(|script_id| script_id.starts_with("capcut.compilation-"))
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
                self.compilation.error = Some("Action bloquée : sélectionne le projectId natif actif et son draftId lié exact avec les titres Studio/CapCut identiques.".to_owned());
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

    fn start_script_artifact_action(
        &mut self,
        run_id: &str,
        artifact_id: &str,
        storage_ref: &str,
        name: &str,
        sha256: &str,
        action: ScriptArtifactIoAction,
        ctx: &egui::Context,
    ) {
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

    fn retry_script_artifact_io(&mut self, ctx: &egui::Context) {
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

        let audacity_result = self
            .scripts
            .artifact_io
            .audacity_validation_rx
            .as_ref()
            .map(Receiver::try_recv);
        match audacity_result {
            Some(Ok(reply)) => {
                self.scripts.artifact_io.audacity_validation_rx = None;
                let active = self.scripts.artifact_io.audacity_validation_active.take();
                if active.as_ref() == Some(&reply.context)
                    && self.audacity_validation_context_is_current(&reply.context)
                {
                    self.scripts.artifact_io.audacity_validation_result =
                        Some((reply.context, reply.result));
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.scripts.artifact_io.audacity_validation_rx = None;
                if let Some(context) = self.scripts.artifact_io.audacity_validation_active.take() {
                    self.scripts.artifact_io.audacity_validation_result = Some((
                        context,
                        Err(
                            "Le worker de vérification Audacity s’est arrêté sans résultat."
                                .to_owned(),
                        ),
                    ));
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

    fn script_artifact_io_status_ui(&mut self, ui: &mut egui::Ui) {
        if self.scripts.artifact_io.status_project_id == self.shell.project_id
            && self
                .scripts
                .artifact_io
                .status_run_id
                .as_ref()
                .is_none_or(|run_id| {
                    self.shell.module_action_id == "audacity.run-files"
                        && self.current_audacity_artifact_run_id().as_deref()
                            == Some(run_id.as_str())
                })
        {
            if self.scripts.artifact_io.worker_rx.is_some()
                || self.scripts.artifact_io.dialog_rx.is_some()
                || self.scripts.artifact_io.motion_validation_rx.is_some()
                || self.scripts.artifact_io.audacity_validation_rx.is_some()
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Opération de fichier en cours…");
                });
            }
            if let Some(status) = &self.scripts.artifact_io.status {
                match status {
                    Ok(message) => {
                        ui.colored_label(crate::ui_theme::success(ui), message);
                    }
                    Err(error) => {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                }
            }
            if self.scripts.artifact_io.retry_request.is_some()
                || self.scripts.artifact_io.motion_validation_retry.is_some()
            {
                if ui.button("Réessayer l’accès au résultat").clicked() {
                    self.retry_script_artifact_io(ui.ctx());
                }
            }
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

    fn audacity_file_validation_context(&self) -> AudacityFileValidationContext {
        AudacityFileValidationContext {
            generation: self.scripts.artifact_io.audacity_validation_generation,
            project_id: self.shell.project_id.clone(),
            project_path: self.audacity.project_path.clone(),
            project_title: self.audacity_active_project_title(),
            app_version: self.audacity.app_version.clone(),
        }
    }

    fn audacity_validation_context_is_current(
        &self,
        context: &AudacityFileValidationContext,
    ) -> bool {
        context.project_id == self.shell.project_id
            && context.project_path == self.audacity.project_path
            && context.project_title == self.audacity_active_project_title()
            && context.app_version == self.audacity.app_version
    }

    fn start_audacity_file_validation(&mut self, project_id: String, ctx: &egui::Context) {
        self.scripts.artifact_io.audacity_validation_generation = self
            .scripts
            .artifact_io
            .audacity_validation_generation
            .wrapping_add(1)
            .max(1);
        let context = AudacityFileValidationContext {
            generation: self.scripts.artifact_io.audacity_validation_generation,
            project_id,
            project_path: self.audacity.project_path.clone(),
            project_title: self.audacity_active_project_title(),
            app_version: self.audacity.app_version.clone(),
        };
        self.scripts.artifact_io.audacity_validation_active = Some(context.clone());
        self.scripts.artifact_io.audacity_validation_result = None;
        let worker_context = context.clone();
        match super::media_viewer_ui::spawn_ui_worker(
            ctx.clone(),
            "audacity-project-file-validation",
            move || AudacityFileValidationReply {
                result: validate_audacity_project_file(&worker_context),
                context: worker_context,
            },
        ) {
            Ok(receiver) => {
                self.scripts.artifact_io.audacity_validation_rx = Some(receiver);
            }
            Err(error) => {
                self.scripts.artifact_io.audacity_validation_active = None;
                self.scripts.artifact_io.audacity_validation_result = Some((context, Err(error)));
            }
        }
    }

    fn ensure_audacity_file_validation(&mut self, ctx: &egui::Context) {
        let context = self.audacity_file_validation_context();
        let current_result = self
            .scripts
            .artifact_io
            .audacity_validation_result
            .as_ref()
            .is_some_and(|(result_context, _)| {
                result_context.project_id == context.project_id
                    && result_context.project_path == context.project_path
                    && result_context.project_title == context.project_title
                    && result_context.app_version == context.app_version
            });
        if current_result {
            return;
        }
        let current_pending = self
            .scripts
            .artifact_io
            .audacity_validation_active
            .as_ref()
            .is_some_and(|pending| {
                pending.project_id == context.project_id
                    && pending.project_path == context.project_path
                    && pending.project_title == context.project_title
                    && pending.app_version == context.app_version
            });
        if current_pending {
            return;
        }
        self.scripts.artifact_io.audacity_validation_rx = None;
        self.scripts.artifact_io.audacity_validation_active = None;
        self.start_audacity_file_validation(context.project_id, ctx);
    }

    fn audacity_file_validation_is_valid(&self) -> bool {
        let context = self.audacity_file_validation_context();
        self.scripts
            .artifact_io
            .audacity_validation_result
            .as_ref()
            .is_some_and(|(result_context, result)| {
                result_context.project_id == context.project_id
                    && result_context.project_path == context.project_path
                    && result_context.project_title == context.project_title
                    && result_context.app_version == context.app_version
                    && result.is_ok()
            })
    }

    fn audacity_file_validation_status_ui(&mut self, ui: &mut egui::Ui) {
        let context = self.audacity_file_validation_context();
        if self
            .scripts
            .artifact_io
            .audacity_validation_active
            .as_ref()
            .is_some_and(|active| {
                active.project_id == context.project_id
                    && active.project_path == context.project_path
                    && active.project_title == context.project_title
                    && active.app_version == context.app_version
            })
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Vérification du fichier de projet Audacity…");
            });
        }
        if let Some((result_context, result)) =
            self.scripts.artifact_io.audacity_validation_result.clone()
        {
            let same_context = result_context.project_id == context.project_id
                && result_context.project_path == context.project_path
                && result_context.project_title == context.project_title
                && result_context.app_version == context.app_version;
            if same_context {
                if let Err(error) = result {
                    ui.colored_label(crate::ui_theme::error(ui), &error);
                    if ui.button("Réessayer la vérification Audacity").clicked() {
                        self.scripts.artifact_io.audacity_validation_result = None;
                        self.start_audacity_file_validation(context.project_id, ui.ctx());
                    }
                }
            }
        }
    }

    pub(super) fn poll_script_bridge(&mut self) {
        self.sync_capcut_script_context();
        if let Some(ctx) = self.artifacts.io.context.clone() {
            self.scripts.artifact_io.ui_context = Some(ctx.clone());
            self.poll_script_artifact_io(&ctx);
        }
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
                        continue;
                    }
                    self.vectorize.sources_report = Some(result.clone());
                    self.vectorize.error = None;
                    let first_photo = result
                        .get("images")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .find(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
                        .and_then(|image| image.get("mediaId"))
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    self.vectorize.selected_media_id = first_photo.unwrap_or_default();
                    self.vectorize.preview = None;
                    self.vectorize.preflight = None;
                    self.scripts.plan = None;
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
                    }
                    for run in self.scripts.history.clone() {
                        self.process_motion_template_script_result(&run);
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
                    self.scripts.plan = None;
                    self.scripts.plan_pending = false;
                    self.scripts.plan_project_id.clear();
                    self.clear_pending_script_approval();
                    self.shell.error = None;
                    if id == "scripts.run" {
                        self.scripts.stage = 3;
                    }
                    self.scripts.next_status_poll = Instant::now();
                    self.process_motion_template_script_result(result);
                    self.process_motion_sequence_script_result(result);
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
                "scripts.status"
                | "scripts.cancel"
                | "module-action.status"
                | "module-action.cancel" => {
                    if !result.is_null() {
                        self.scripts.run = Some(result.clone());
                    }
                    if matches!(id, "scripts.status" | "module-action.status")
                        && result
                            .get("status")
                            .and_then(Value::as_str)
                            .is_some_and(|status| !matches!(status, "queued" | "running"))
                    {
                        self.process_motion_template_script_result(result);
                        self.process_motion_sequence_script_result(result);
                        self.process_visual_variation_script_result(result);
                        self.process_compilation_script_result(result);
                        self.process_frame_animation_script_result(result);
                        self.process_voice_tts_script_result(result);
                        self.process_hyperframes_script_result(result);
                        self.process_speech_script_result(result);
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
        if let Some((run_id, project_id)) = active_run {
            if Instant::now() >= self.scripts.next_status_poll {
                self.send_script_request(
                    "scripts.status",
                    "status",
                    json!({"run_id": run_id, "project_id": project_id}),
                );
                self.scripts.next_status_poll = Instant::now() + Duration::from_millis(800);
            }
        }
    }

    pub(super) fn script_module_screen(&mut self, ui: &mut egui::Ui) {
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request(
                "scripts.history",
                "runs",
                json!({
                    "project_id": if self.shell.project_id.is_empty() {
                        "desktop-global"
                    } else {
                        self.shell.project_id.as_str()
                    }
                }),
            );
        }

        if !self.scripts.selected_id.is_empty()
            && !self.scripts.catalog.iter().any(|script| {
                script.get("id").and_then(Value::as_str) == Some(self.scripts.selected_id.as_str())
            })
            && !self.scripts.catalog.is_empty()
        {
            self.scripts.selected_id = self.scripts.catalog[0]
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
            self.scripts.plan_pending = false;
            self.scripts.plan_project_id.clear();
            self.clear_pending_script_approval();
            self.scripts.stage = 0;
        }

        if self.scripts.plan.is_some()
            && self.scripts.plan_project_id.as_str() != self.shell.project_id.as_str()
        {
            self.clear_pending_script_approval();
        }

        let active_run = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        if active_run {
            self.scripts.stage = 3;
        }

        ui.heading("Scripts agents");
        ui.label("Parcours les commandes autorisées, contrôle leur plan, puis confirme chaque écriture ou rendu dans Desktop.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("PROJET ACTIF").strong());
                if self.shell.project_id.is_empty() {
                    ui.label("Aucun projet actif · seules les actions compatibles avec cet état pourront passer le précontrôle.");
                } else {
                    ui.label(&self.shell.project_title);
                    ui.small(format!("projectId · {}", self.shell.project_id));
                }
                ui.separator();
                if active_run {
                    ui.colored_label(crate::ui_theme::warning(ui), "Une exécution est active");
                } else {
                    ui.label("Aucune exécution active");
                }
            });
        });

        self.render_script_stepper(ui, active_run);
        ui.add_space(8.0);
        match self.scripts.stage {
            0 => self.render_script_catalog_stage(ui),
            1 => self.render_script_preflight_stage(ui),
            2 => self.render_script_confirmation_stage(ui),
            _ => self.render_script_results_stage(ui),
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }

    fn render_script_stepper(&mut self, ui: &mut egui::Ui, active_run: bool) {
        let labels = ["Catalogue", "Précontrôle", "Confirmation", "Résultats"];
        ui.horizontal(|ui| {
            for (index, label) in labels.iter().enumerate() {
                let enabled = if active_run {
                    index == 3
                } else {
                    index == 0
                        || (index == 1 && self.scripts.plan.is_some())
                        || (index == 2
                            && self.scripts.plan.as_ref().is_some_and(|plan| {
                                plan.get("requires_human_approval")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false)
                            }))
                        || (index == 3
                            && (!self.scripts.history.is_empty() || self.scripts.run.is_some()))
                };
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(format!("0{}  {label}", index + 1))
                            .selected(index == self.scripts.stage)
                            .min_size(egui::vec2(0.0, 38.0)),
                    )
                    .clicked()
                {
                    if self.scripts.pending_approval.is_some() && index != 2 {
                        self.clear_pending_script_approval();
                    }
                    self.scripts.stage = index;
                }
            }
        });
    }

    fn render_script_catalog_stage(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Rechercher une action");
            ui.add(
                egui::TextEdit::singleline(&mut self.scripts.search)
                    .hint_text("Nom, famille, identifiant ou commande…")
                    .desired_width(360.0),
            );
            if ui.button("Actualiser le registre").clicked() {
                self.send_script_request("scripts.catalog", "catalog", json!({}));
            }
        });

        let mut families: Vec<String> = self
            .scripts
            .catalog
            .iter()
            .filter_map(|script| script.get("family").and_then(Value::as_str))
            .map(str::to_owned)
            .collect();
        families.sort();
        families.dedup();
        if self.scripts.family_filter != "Tout" && !families.contains(&self.scripts.family_filter) {
            self.scripts.family_filter = "Tout".to_owned();
        }
        let search = self.scripts.search.trim().to_lowercase();
        let filtered: Vec<Value> = self
            .scripts
            .catalog
            .iter()
            .filter(|script| {
                let family_matches = self.scripts.family_filter == "Tout"
                    || script.get("family").and_then(Value::as_str)
                        == Some(self.scripts.family_filter.as_str());
                let search_matches = search.is_empty()
                    || ["id", "name", "family", "description", "entrypoint"]
                        .iter()
                        .filter_map(|key| script.get(*key).and_then(Value::as_str))
                        .any(|value| value.to_lowercase().contains(&search));
                family_matches && search_matches
            })
            .cloned()
            .collect();

        ui.add_space(8.0);
        ui.label(format!(
            "{} action(s) dans le registre · {} résultat(s)",
            self.scripts.catalog.len(),
            filtered.len()
        ));
        let available = ui.available_size();
        if available.x >= 960.0 {
            let family_width = 190.0;
            let action_width = (available.x * 0.29).clamp(300.0, 370.0);
            let detail_width = (available.x - family_width - action_width - 24.0).max(320.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(family_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.render_script_families(ui, &families, false),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(action_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.render_script_action_list(ui, &filtered),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(detail_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.render_script_action_details(ui),
                );
            });
        } else {
            self.render_script_families(ui, &families, true);
            let available = ui.available_size();
            let action_width = (available.x * 0.40).clamp(190.0, 250.0);
            let detail_width = (available.x - action_width - 12.0).max(260.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(action_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.render_script_action_list(ui, &filtered),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(detail_width, available.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.render_script_action_details(ui),
                );
            });
        }
    }

    fn render_script_families(&mut self, ui: &mut egui::Ui, families: &[String], compact: bool) {
        if compact {
            egui::ComboBox::from_id_salt("agent-script-family-filter")
                .selected_text(format!("Famille · {}", self.scripts.family_filter))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.scripts.family_filter,
                        "Tout".to_owned(),
                        "Tout le catalogue",
                    );
                    for family in families {
                        let count = self
                            .scripts
                            .catalog
                            .iter()
                            .filter(|script| {
                                script.get("family").and_then(Value::as_str) == Some(family)
                            })
                            .count();
                        ui.selectable_value(
                            &mut self.scripts.family_filter,
                            family.clone(),
                            format!("{family} · {count}"),
                        );
                    }
                });
            return;
        }

        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading("Familles");
            ui.small(format!(
                "{} actions disponibles",
                self.scripts.catalog.len()
            ));
            ui.separator();
            if ui
                .selectable_label(
                    self.scripts.family_filter == "Tout",
                    format!("Tout le catalogue · {}", self.scripts.catalog.len()),
                )
                .clicked()
            {
                self.scripts.family_filter = "Tout".to_owned();
            }
            egui::ScrollArea::vertical()
                .id_salt("agent-script-families")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for family in families {
                        let count = self
                            .scripts
                            .catalog
                            .iter()
                            .filter(|script| {
                                script.get("family").and_then(Value::as_str) == Some(family)
                            })
                            .count();
                        if ui
                            .selectable_label(
                                self.scripts.family_filter == *family,
                                format!("{family} · {count}"),
                            )
                            .clicked()
                        {
                            self.scripts.family_filter = family.clone();
                        }
                    }
                });
        });
    }

    fn render_script_action_list(&mut self, ui: &mut egui::Ui, filtered: &[Value]) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading("Actions");
            ui.small(format!("{} résultat(s)", filtered.len()));
            egui::ScrollArea::vertical()
                .id_salt("agent-scripts-catalog")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for script in filtered {
                        let id = script.get("id").and_then(Value::as_str).unwrap_or_default();
                        let name = script.get("name").and_then(Value::as_str).unwrap_or(id);
                        let family = script
                            .get("family")
                            .and_then(Value::as_str)
                            .unwrap_or("Autre");
                        let risk = script
                            .get("risk")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnu");
                        ui.push_id(("agent-script-catalog-row", id), |ui| {
                            if ui
                                .selectable_label(self.scripts.selected_id == id, name)
                                .clicked()
                                && self.scripts.selected_id != id
                            {
                                self.scripts.selected_id = id.to_owned();
                                self.scripts.inputs.clear();
                                self.scripts.plan = None;
                                self.scripts.plan_pending = false;
                                self.scripts.plan_project_id.clear();
                                self.clear_pending_script_approval();
                                self.scripts.stage = 0;
                            }
                            ui.small(format!("{family} · risque {risk}"));
                            ui.small(id);
                            ui.separator();
                        });
                    }
                    if filtered.is_empty() {
                        ui.label("Aucune action ne correspond à ce filtre.");
                    }
                });
        });
    }

    fn render_script_action_details(&mut self, ui: &mut egui::Ui) {
        let selected = self
            .scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str) == Some(self.scripts.selected_id.as_str())
            })
            .cloned();
        let Some(script) = selected else {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Action sélectionnée");
                ui.label(if self.scripts.catalog.is_empty() {
                    "Chargement du registre natif…"
                } else {
                    "Choisis une action dans le catalogue pour afficher sa fiche."
                });
            });
            return;
        };

        let script_id = script
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let name = script
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&script_id)
            .to_owned();
        let risk = script
            .get("risk")
            .and_then(Value::as_str)
            .unwrap_or("inconnu")
            .to_owned();
        let description = script
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("Aucune description fournie par le registre.")
            .to_owned();
        let language = script
            .get("language")
            .and_then(Value::as_str)
            .unwrap_or("runtime")
            .to_owned();
        let duration = script
            .get("estimatedDurationSeconds")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let reversible = script
            .get("reversible")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let family = script
            .get("family")
            .and_then(Value::as_str)
            .unwrap_or("Autre")
            .to_owned();
        let definitions = script
            .get("inputs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut missing = Vec::new();

        crate::ui_theme::workspace_panel(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("agent-script-action-details")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.small(format!("ACTION SÉLECTIONNÉE · {family}"));
                    ui.heading(&name);
                    ui.label(&description);
                    ui.small(format!(
                        "{} · risque {} · durée estimée {} s · {}",
                        language,
                        risk,
                        duration,
                        if reversible { "réversible" } else { "écriture ou rendu" }
                    ));
                    if let Some(resources) = script.get("resources") {
                        ui.small(format!("Ressources demandées : {resources}"));
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Paramètres de l’action").strong());
                    if definitions.is_empty() {
                        ui.small("Aucun paramètre à renseigner.");
                    }

                    for definition in &definitions {
                        let id = definition.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
                        if id.is_empty() { continue; }
                        let label = definition.get("label").and_then(Value::as_str).unwrap_or(&id).to_owned();
                        let required = definition.get("required").and_then(Value::as_bool).unwrap_or(false);
                        let placeholder = definition.get("placeholder").and_then(Value::as_str).unwrap_or("").to_owned();
                        let input_type = definition.get("type").and_then(Value::as_str).unwrap_or("text").to_owned();
                        let hidden = definition.get("hidden").and_then(Value::as_bool).unwrap_or(false);

                        if hidden {
                            let resolved = if id == "projectId" {
                                self.shell.project_id.clone()
                            } else {
                                placeholder.clone()
                            };
                            self.scripts.inputs.insert(id.clone(), resolved.clone());
                            ui.push_id(("agent-script-hidden-input", script_id.as_str(), id.as_str()), |ui| {
                                ui.label(format!("{} · lié par Desktop", label));
                                if id == "projectId" && resolved.is_empty() {
                                    ui.small("Aucun projectId actif. Le précontrôle gardera cette action bloquée.");
                                } else {
                                    ui.monospace(if resolved.is_empty() { "Valeur non définie" } else { &resolved });
                                }
                            });
                            if required && resolved.trim().is_empty() { missing.push(label); }
                            continue;
                        }

                        let locked_input = if id == "draftId" && matches!(
                            script_id.as_str(),
                            "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
                        ) {
                            Some(self.shell.draft_id.clone())
                        } else if id == "requestPath" && matches!(
                            script_id.as_str(),
                            "video.motion-template-preflight" | "video.motion-template-render"
                        ) {
                            self.workspaces.motion_template_workspace.request_path.as_ref()
                                .map(|path| path.display().to_string())
                        } else { None };
                        let initial_value = locked_input.clone().unwrap_or_else(|| {
                            if input_type == "choice" { placeholder.clone() } else { String::new() }
                        });
                        let value = self.scripts.inputs.entry(id.clone()).or_insert(initial_value);
                        let before = value.clone();
                        ui.push_id(("agent-script-input", script_id.as_str(), id.as_str()), |ui| {
                            ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                            if let Some(locked_input) = &locked_input {
                                *value = locked_input.clone();
                                ui.monospace(if id == "draftId" && locked_input.is_empty() {
                                    "Aucune liaison CapCut"
                                } else {
                                    locked_input
                                });
                                ui.small(if id == "draftId" {
                                    "Cible liée au draftId CapCut du projet actif."
                                } else {
                                    "Valeur liée à la demande native active."
                                });
                            } else if let Some(choices) = definition.get("choices").and_then(Value::as_array) {
                                let choices: Vec<String> = choices.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                                egui::ComboBox::from_id_salt(("agent-script-choice", script_id.as_str(), id.as_str()))
                                    .selected_text(if value.is_empty() { "Choisir une valeur…" } else { value.as_str() })
                                    .show_ui(ui, |ui| {
                                        for choice in choices {
                                            ui.selectable_value(value, choice.clone(), choice);
                                        }
                                    });
                            } else if input_type == "textarea" || input_type == "multiline" {
                                ui.add(egui::TextEdit::multiline(value)
                                    .hint_text(&placeholder)
                                    .desired_rows(3)
                                    .desired_width(ui.available_width()));
                            } else {
                                ui.add(egui::TextEdit::singleline(value)
                                    .hint_text(&placeholder)
                                    .desired_width(ui.available_width()));
                            }
                            if let Some(minimum) = definition.get("minimum") { ui.small(format!("Minimum : {minimum}")); }
                            if let Some(maximum) = definition.get("maximum") { ui.small(format!("Maximum : {maximum}")); }
                        });
                        let current = self.scripts.inputs.get(&id).cloned().unwrap_or_default();
                        if required && current.trim().is_empty() { missing.push(label.clone()); }
                        if current != before {
                            self.scripts.plan = None;
                            self.scripts.plan_pending = false;
                            self.scripts.plan_project_id.clear();
                            self.clear_pending_script_approval();
                            self.scripts.stage = 0;
                        }
                        ui.add_space(6.0);
                    }

                    ui.separator();
                    if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
                        ui.label(egui::RichText::new("Résultats prévus").strong());
                        for output in outputs.iter().filter_map(Value::as_str) {
                            ui.label(format!("• {output}"));
                        }
                    }
                    if !missing.is_empty() {
                        ui.colored_label(
                            crate::ui_theme::warning(ui),
                            format!("À renseigner ou à lier : {}", missing.join(" · ")),
                        );
                    }
                    if ui
                        .add_enabled(missing.is_empty(), egui::Button::new("Précontrôler cette action"))
                        .clicked()
                    {
                        let values = self.scripts.inputs.iter()
                            .map(|(key, value)| (key.clone(), json!(value)))
                            .collect::<serde_json::Map<_, _>>();
                        self.scripts.plan = None;
                        self.scripts.plan_pending = self.scripts.bridge.is_some();
                        self.scripts.plan_project_id = self.shell.project_id.clone();
                        self.clear_pending_script_approval();
                        self.scripts.stage = 1;
                        self.send_script_request("scripts.plan", "plan", json!({
                            "script_id": script_id,
                            "inputs": values
                        }));
                    }
                });
        });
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

    fn render_script_preflight_stage(&mut self, ui: &mut egui::Ui) {
        let selected = self
            .scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str) == Some(self.scripts.selected_id.as_str())
            })
            .cloned();
        let current_inputs = json!(self.scripts.inputs);
        let matches = self.script_plan_matches_selection();
        let requires_approval = self.script_requires_approval();
        crate::ui_theme::workspace_panel(ui, |ui| {
            if let Some(script) = selected {
                let name = script
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Action");
                ui.small(format!(
                    "ÉTAPE 02 · PRÉCONTRÔLE · {}",
                    self.scripts.selected_id
                ));
                ui.heading(format!("Vérifier le plan de {name}"));
                ui.label("Le plan vient du registre natif et des paramètres résolus. Il ne démarre pas l’action.");
                ui.add_space(8.0);
                if let Some(plan) = self.scripts.plan.clone() {
                    if matches {
                        ui.colored_label(
                            crate::ui_theme::success(ui),
                            "Paramètres identiques au précontrôle",
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.label(if requires_approval {
                                "Confirmation Desktop requise"
                            } else {
                                "Action en lecture seule"
                            });
                            if let Some(resources) = script.get("resources") {
                                ui.small(format!("Ressources · {resources}"));
                            }
                        });
                        ui.columns(2, |columns| {
                            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                                ui.label(egui::RichText::new("Paramètres exacts").strong());
                                let mut input_text = serde_json::to_string_pretty(&current_inputs)
                                    .unwrap_or_default();
                                ui.add(
                                    egui::TextEdit::multiline(&mut input_text)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_rows(8)
                                        .desired_width(ui.available_width())
                                        .interactive(false),
                                );
                            });
                            crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                                ui.label(
                                    egui::RichText::new("Commande résolue par le registre")
                                        .strong(),
                                );
                                if let Some(commands) = plan.get("resolved_commands") {
                                    let mut command_text = serde_json::to_string_pretty(commands)
                                        .unwrap_or_else(|_| commands.to_string());
                                    ui.horizontal(|ui| {
                                        ui.monospace("Allowlist");
                                        if ui.small_button("Copier").clicked() {
                                            ui.ctx().copy_text(command_text.clone());
                                        }
                                    });
                                    ui.add(
                                        egui::TextEdit::multiline(&mut command_text)
                                            .font(egui::TextStyle::Monospace)
                                            .desired_rows(8)
                                            .desired_width(ui.available_width())
                                            .interactive(false),
                                    );
                                } else {
                                    ui.label("Le registre n’a pas retourné de commande résolue.");
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Retour aux paramètres").clicked() { self.scripts.stage = 0; }
                            if requires_approval {
                                if ui.button("Examiner la confirmation").clicked() {
                                    self.scripts.write_confirmed = false;
                                    self.scripts.stage = 2;
                                }
                            } else if ui.button("Lancer cette action de lecture").clicked() {
                                let values = self.scripts.inputs.iter()
                                    .map(|(key, value)| (key.clone(), json!(value)))
                                    .collect::<serde_json::Map<_, _>>();
                                self.scripts.run = None;
                                self.scripts.stage = 3;
                                self.send_script_request("scripts.run", "run", json!({
                                    "script_id": self.scripts.selected_id,
                                    "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
                                    "inputs": values
                                }));
                            }
                        });
                    } else {
                        ui.colored_label(
                            crate::ui_theme::warning(ui),
                            "Les paramètres ont changé; ce plan ne peut pas démarrer.",
                        );
                        if ui.button("Revenir au catalogue").clicked() {
                            self.scripts.stage = 0;
                        }
                    }
                } else {
                    if self.scripts.plan_pending {
                        ui.spinner();
                        ui.label("En attente du plan du registre natif…");
                    } else {
                        ui.label("Aucun plan n’a été retourné. Vérifie les paramètres et relance le précontrôle.");
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Relancer le précontrôle").clicked() {
                                let values = self
                                    .scripts
                                    .inputs
                                    .iter()
                                    .map(|(key, value)| (key.clone(), json!(value)))
                                    .collect::<serde_json::Map<_, _>>();
                                self.scripts.plan_pending = self.scripts.bridge.is_some();
                                self.scripts.plan_project_id = self.shell.project_id.clone();
                                self.send_script_request(
                                    "scripts.plan",
                                    "plan",
                                    json!({
                                        "script_id": self.scripts.selected_id,
                                        "inputs": values
                                    }),
                                );
                            }
                            if ui.button("Revenir au catalogue").clicked() {
                                self.scripts.stage = 0;
                            }
                        });
                    }
                }
            } else {
                ui.heading("Aucune action sélectionnée");
                ui.label("Choisis une action du catalogue avant de demander un précontrôle.");
                if ui.button("Ouvrir le catalogue").clicked() {
                    self.scripts.stage = 0;
                }
            }
        });
    }

    fn render_script_confirmation_stage(&mut self, ui: &mut egui::Ui) {
        let selected = self
            .scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str) == Some(self.scripts.selected_id.as_str())
            })
            .cloned();
        let matches = self.script_plan_matches_selection();
        crate::ui_theme::workspace_panel(ui, |ui| {
            let Some(script) = selected else {
                ui.label("Aucune action sélectionnée.");
                return;
            };
            let name = script
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Action");
            let plan = self.scripts.plan.clone();
            ui.small(format!(
                "ÉTAPE 03 · CONFIRMATION · {}",
                self.scripts.selected_id
            ));
            ui.heading(format!("Confirmer {name}"));
            ui.label("Vérifie la cible, les paramètres et les ressources une dernière fois avant le démarrage.");
            ui.add_space(8.0);
            if !matches || plan.is_none() {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    "Le plan n’est plus valide pour ces paramètres. Reviens le précontrôler.",
                );
                if ui.button("Retourner au précontrôle").clicked() {
                    self.scripts.stage = 1;
                }
                return;
            }

            ui.columns(2, |columns| {
                crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                    ui.label(egui::RichText::new("Périmètre verrouillé").strong());
                    ui.label("Projet Desktop");
                    ui.label(if self.shell.project_title.is_empty() {
                        "Aucun projet actif"
                    } else {
                        &self.shell.project_title
                    });
                    ui.small(format!(
                        "projectId · {}",
                        if self.shell.project_id.is_empty() {
                            "aucun"
                        } else {
                            self.shell.project_id.as_str()
                        }
                    ));
                    ui.separator();
                    ui.label("Identifiant d’action");
                    ui.monospace(&self.scripts.selected_id);
                    if let Some(resources) = script.get("resources") {
                        ui.separator();
                        ui.label("Ressources réservées");
                        ui.monospace(resources.to_string());
                    }
                });
                crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                    ui.label(egui::RichText::new("Résumé du plan résolu").strong());
                    if let Some(commands) =
                        plan.as_ref().and_then(|plan| plan.get("resolved_commands"))
                    {
                        let mut command_text = serde_json::to_string_pretty(commands)
                            .unwrap_or_else(|_| commands.to_string());
                        ui.add(
                            egui::TextEdit::multiline(&mut command_text)
                                .font(egui::TextStyle::Monospace)
                                .desired_rows(6)
                                .desired_width(ui.available_width())
                                .interactive(false),
                        );
                    }
                    if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
                        ui.separator();
                        ui.label("Sorties déclarées");
                        for output in outputs.iter().filter_map(Value::as_str) {
                            ui.small(format!("• {output}"));
                        }
                    }
                });
            });

            ui.add_space(8.0);
            let waiting = self.scripts.pending_approval.is_some();
            ui.add_enabled_ui(!waiting, |ui| {
                ui.checkbox(
                    &mut self.scripts.write_confirmed,
                    "J’autorise cette écriture ou ce rendu dans Track Content Desktop",
                );
            });
            if waiting {
                ui.spinner();
                ui.label(
                    "Confirmation Desktop en cours; le registre n’a pas encore rendu son reçu.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Revoir le plan").clicked() {
                    self.clear_pending_script_approval();
                    self.scripts.stage = 1;
                }
                if ui
                    .add_enabled(
                        matches && self.scripts.write_confirmed && !waiting,
                        egui::Button::new("Confirmer et démarrer"),
                    )
                    .clicked()
                {
                    let values = self.scripts.inputs.iter()
                        .map(|(key, value)| (key.clone(), json!(value)))
                        .collect::<serde_json::Map<_, _>>();
                    let payload = json!({
                        "script_id": self.scripts.selected_id,
                        "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
                        "inputs": values
                    });
                    self.scripts.pending_approval = Some(payload.clone());
                    self.send_script_request("scripts.approve", "approve", payload);
                }
            });
        });
    }

    fn render_script_results_stage(&mut self, ui: &mut egui::Ui) {
        let run = self.scripts.run.clone();
        let active_run = run.as_ref().is_some_and(|run| {
            run.get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.small("ÉTAPE 04 · RÉSULTATS");
            ui.heading("Suivi des scripts agents");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Actualiser l’historique").clicked() {
                    self.send_script_request("scripts.history", "runs", json!({
                        "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }
                    }));
                }
                if ui
                    .add_enabled(!active_run, egui::Button::new("Retour au catalogue"))
                    .clicked()
                {
                    self.scripts.stage = 0;
                }
            });
            if let Some(run) = run {
                let run_id = run
                    .get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or("identifiant indisponible");
                let script_id = run
                    .get("scriptId")
                    .and_then(Value::as_str)
                    .unwrap_or("action inconnue");
                let status = run
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("inconnu");
                let active = matches!(status, "queued" | "running");
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.heading(
                        run.get("scriptId")
                            .and_then(Value::as_str)
                            .unwrap_or("Exécution sélectionnée"),
                    );
                    ui.label(format!("État · {status}"));
                    ui.small(format!("runId · {run_id}"));
                });
                if let Some(error) = run.get("error").and_then(Value::as_str) {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if let Some(approval) = run.get("humanApproval") {
                    ui.small(format!(
                        "Reçu humain · {} · {}",
                        approval
                            .get("approvedBy")
                            .and_then(Value::as_str)
                            .unwrap_or("utilisateur Desktop"),
                        approval
                            .get("approvedAt")
                            .and_then(Value::as_str)
                            .unwrap_or("heure inconnue")
                    ));
                }
                if active {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(crate::ui_theme::warning(ui), "L’état vient du moteur natif; annulation disponible pendant le nettoyage.");
                        if ui.button("Annuler l’exécution").clicked() {
                            self.send_script_request("scripts.cancel", "cancel", json!({
                                "run_id": run.get("runId"),
                                "project_id": run.get("projectId")
                            }));
                        }
                    });
                }
                ui.columns(2, |columns| {
                    crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                        ui.label(egui::RichText::new("Journal de cette exécution").strong());
                        let logs = run.get("logs").and_then(Value::as_array);
                        if let Some(logs) = logs {
                            egui::ScrollArea::vertical()
                                .id_salt("agent-script-run-logs")
                                .max_height(360.0)
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    for (index, entry) in logs.iter().rev().take(100).rev().enumerate() {
                                        let message = entry.get("message").and_then(Value::as_str).unwrap_or("");
                                        ui.push_id(("agent-script-log-row", index), |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.small(entry.get("timestamp").and_then(Value::as_str).unwrap_or(""));
                                                ui.monospace(message);
                                                if !message.is_empty() && ui.small_button("Copier").clicked() {
                                                    ui.ctx().copy_text(message.to_owned());
                                                }
                                            });
                                            ui.separator();
                                        });
                                    }
                                });
                        } else {
                            ui.label("Le moteur n’a pas fourni de journal pour cette exécution.");
                        }
                    });
                    crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                        ui.label(egui::RichText::new("Sorties enregistrées").strong());
                        if let Some(outputs) = run.get("outputs") {
                            let mut output_text = serde_json::to_string_pretty(outputs).unwrap_or_else(|_| outputs.to_string());
                            ui.add(egui::TextEdit::multiline(&mut output_text)
                                .font(egui::TextStyle::Monospace)
                                .desired_rows(9)
                                .desired_width(ui.available_width())
                                .interactive(false));
                        } else {
                            ui.label("Aucune référence de sortie enregistrée par le moteur.");
                        }
                        if script_id == "hyperframes.render" && status == "completed" {
                            if let Some(artifact) = self.hyperframes_mp4_artifact_for_run(
                                run.get("projectId").and_then(Value::as_str).unwrap_or_default(),
                                run_id,
                            ) {
                                if ui.button("Prévisualiser le MP4 dans le panneau commun").clicked() {
                                    self.start_artifact_job(&artifact, ArtifactAction::Video);
                                }
                            } else {
                                ui.small("Le MP4 de cette exécution n’est pas chargé parmi les résultats Desktop.");
                            }
                        }
                    });
                });
            } else {
                ui.separator();
                ui.label("Aucune exécution sélectionnée. Les scripts apparaissent ici uniquement après une réponse du moteur ou le choix d’une ligne d’historique.");
            }

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Rechercher dans l’historique");
                ui.add(
                    egui::TextEdit::singleline(&mut self.scripts.history_search)
                        .hint_text("Date, état, action ou runId…")
                        .desired_width(280.0),
                );
            });
            let history_query = self.scripts.history_search.trim().to_lowercase();
            let matching_history: Vec<Value> = self
                .scripts
                .history
                .iter()
                .filter(|run| {
                    ["createdAt", "status", "scriptId", "runId"]
                        .iter()
                        .filter_map(|key| run.get(*key).and_then(Value::as_str))
                        .any(|value| {
                            history_query.is_empty()
                                || value.to_lowercase().contains(&history_query)
                        })
                })
                .cloned()
                .collect();
            ui.heading(format!(
                "Historique · {} résultat(s)",
                matching_history.len()
            ));
            if matching_history.is_empty() {
                ui.label("Aucune exécution persistée dans le périmètre actif.");
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("agent-script-history-list")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for item in &matching_history {
                            let run_id = item
                                .get("runId")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            let date = item
                                .get("createdAt")
                                .and_then(Value::as_str)
                                .unwrap_or("date inconnue");
                            let status = item
                                .get("status")
                                .and_then(Value::as_str)
                                .unwrap_or("inconnu");
                            let item_script_id = item
                                .get("scriptId")
                                .and_then(Value::as_str)
                                .unwrap_or("action inconnue");
                            let is_selected = self
                                .scripts
                                .run
                                .as_ref()
                                .and_then(|current| current.get("runId"))
                                .and_then(Value::as_str)
                                == Some(run_id);
                            if ui
                                .selectable_label(
                                    is_selected,
                                    format!("{date} · {status} · {item_script_id}"),
                                )
                                .clicked()
                            {
                                self.scripts.run = Some(item.clone());
                                self.scripts.selected_id = item_script_id.to_owned();
                                self.scripts.stage = 3;
                            }
                        }
                    });
            }
        });
    }

    pub(super) fn render_module_action_form(&mut self, ui: &mut egui::Ui, module_id: &str) {
        self.scripts.artifact_io.ui_context = Some(ui.ctx().clone());
        self.poll_script_artifact_io(ui.ctx());
        self.script_artifact_io_status_ui(ui);
        let mut available = crate::tool_catalog::available_script_ids(module_id).to_vec();
        if available.is_empty() {
            return;
        }
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({
                "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }
            }));
        }
        if self.shell.module_action_id.is_empty() {
            ui.small("Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.");
            return;
        }
        if !available.contains(&self.shell.module_action_id.as_str()) {
            self.shell.module_action_id.clear();
            return;
        }
        let script_id = self.shell.module_action_id.clone();
        let audacity_file_required = module_id == "audio"
            && matches!(
                script_id.as_str(),
                "audacity.project-info" | "audacity.link-preflight" | "audacity.link-save"
            );
        if audacity_file_required {
            self.ensure_audacity_file_validation(ui.ctx());
            self.audacity_file_validation_status_ui(ui);
        }
        let previous_inputs = self.scripts.inputs.clone();
        let Some(script) = self
            .scripts
            .catalog
            .iter()
            .find(|script| script.get("id").and_then(Value::as_str) == Some(script_id.as_str()))
            .cloned()
        else {
            ui.small(if self.scripts.catalog.is_empty() {
                "Chargement du registre natif…"
            } else {
                "Cette commande n’existe plus dans le registre allowlisté. Actualise le module Scripts agents."
            });
            return;
        };

        let name = script
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&script_id);
        let risk = script
            .get("risk")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading(name);
            if let Some(description) = script.get("description").and_then(Value::as_str) {
                ui.label(description);
            }
            ui.small(format!(
                "Commande {} · risque {} · durée estimée {} s · projet {}",
                script_id,
                risk,
                script
                    .get("estimatedDurationSeconds")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                if self.shell.project_id.is_empty() {
                    "desktop-global"
                } else {
                    &self.shell.project_id
                }
            ));
            if let Some(resources) = script.get("resources") {
                ui.small(format!("Bail partagé déclaré : {resources}"));
            }
        });

        let definitions = script
            .get("inputs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        ui.label(egui::RichText::new("Paramètres de cette action").strong());
        for definition in &definitions {
            if definition
                .get("hidden")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                continue;
            }
            let id = definition
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if id.is_empty() {
                continue;
            }
            let label = definition
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned();
            let required = definition
                .get("required")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let placeholder = definition
                .get("placeholder")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let input_type = definition
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("text");
            let linked_draft = (id == "draftId").then(|| self.shell.draft_id.clone());
            let locked_request_path = if id == "requestPath"
                && matches!(
                    script_id.as_str(),
                    "capcut.comparison-append-preflight" | "capcut.comparison-append"
                ) {
                self.workspaces
                    .comparison
                    .artifacts
                    .iter()
                    .find(|artifact| {
                        artifact.name == "manifest.json"
                            && self.workspaces.comparison.loaded_project_id == self.shell.project_id
                            && !self.workspaces.comparison.dirty
                            && artifact
                                .metadata
                                .get("expectedRevision")
                                .and_then(Value::as_i64)
                                == Some(self.workspaces.comparison.loaded_revision)
                    })
                    .map(|artifact| artifact.storage_ref.clone())
            } else {
                None
            };
            let locked_audacity_value = if module_id == "audio" {
                match id.as_str() {
                    "projectPath" => Some(self.audacity.project_path.clone()),
                    "appVersion" => Some(self.audacity.app_version.clone()),
                    "fingerprint" => Some(
                        self.audacity
                            .project_info
                            .as_ref()
                            .and_then(|project| project.get("fingerprint"))
                            .and_then(Value::as_str)
                            .or_else(|| {
                                self.audacity
                                    .link_preflight
                                    .as_ref()
                                    .and_then(|preflight| preflight.get("fingerprint"))
                                    .and_then(Value::as_str)
                            })
                            .unwrap_or_default()
                            .to_owned(),
                    ),
                    "trackId" => Some(self.audacity.selected_track_id.clone()),
                    "trackName" => Some(
                        self.audacity
                            .project_info
                            .as_ref()
                            .and_then(|project| project.get("tracks"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .find(|track| {
                                track.get("trackId").and_then(Value::as_str)
                                    == Some(self.audacity.selected_track_id.as_str())
                            })
                            .and_then(|track| track.get("name"))
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    ),
                    "runId" => Some(self.audacity.selected_run_id.clone()),
                    "variantProfile" => Some(self.audacity.variant_profile.clone()),
                    "audioApproved" => Some(self.audacity.audio_approved.to_string()),
                    "transcriptionApproved" => {
                        Some(self.audacity.transcription_approved.to_string())
                    }
                    "replaceExisting" => Some(self.audacity.replace_existing.to_string()),
                    "expectedCurrentFingerprint" => Some(
                        self.audacity
                            .link_status
                            .as_ref()
                            .and_then(|status| status.pointer("/link/fingerprint"))
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    ),
                    _ => None,
                }
            } else {
                None
            };
            let default = linked_draft.clone().unwrap_or_else(|| {
                if input_type == "choice" {
                    placeholder.clone()
                } else {
                    String::new()
                }
            });
            let value = self.scripts.inputs.entry(id.clone()).or_insert(default);
            if let Some(draft_id) = linked_draft {
                *value = draft_id.clone();
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.monospace(if draft_id.is_empty() {
                        "Aucune liaison CapCut".to_owned()
                    } else {
                        draft_id
                    });
                });
                ui.small("Le brouillon cible est repris du projet actif; il ne peut pas être remplacé par une autre valeur ici.");
            } else if let Some(locked) = locked_audacity_value {
                *value = locked.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.monospace(if locked.is_empty() {
                        "À renseigner dans le parcours guidé ci-dessus".to_owned()
                    } else {
                        locked
                    });
                });
                ui.small("Cette valeur provient du fichier, de la piste, de la prise ou du projet actif; elle n’est pas ressaisie dans ce formulaire.");
            } else if let Some(request_path) = locked_request_path {
                *value = request_path.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.monospace(request_path);
                    if ui.small_button("Copier").clicked() {
                        ui.ctx().copy_text(value.clone());
                    }
                });
                ui.small("La demande provient du brouillon natif et du projet actif; ce chemin est verrouillé dans cette action.");
            } else if id == "requestPath"
                && matches!(
                    script_id.as_str(),
                    "capcut.comparison-append-preflight" | "capcut.comparison-append"
                )
            {
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.label("Exporter d’abord le manifeste Comparaison actuel.");
                });
                ui.small("Le manifeste courant sera rempli ici depuis les résultats de ce projet.");
            } else if let Some(choices) = definition.get("choices").and_then(Value::as_array) {
                let choices: Vec<String> = choices
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    egui::ComboBox::from_id_salt((
                        "module-action-choice",
                        module_id,
                        script_id.as_str(),
                        id.as_str(),
                    ))
                    .selected_text(if value.is_empty() {
                        "Choisir une valeur…"
                    } else {
                        value.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for choice in choices {
                            ui.selectable_value(value, choice.clone(), choice);
                        }
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    if matches!(input_type, "textarea" | "multiline") {
                        ui.add(
                            egui::TextEdit::multiline(value)
                                .hint_text(&placeholder)
                                .desired_rows(3)
                                .desired_width(ui.available_width()),
                        );
                    } else {
                        ui.add(
                            egui::TextEdit::singleline(value)
                                .hint_text(&placeholder)
                                .desired_width(ui.available_width()),
                        );
                    }
                });
            }
            if let Some(minimum) = definition.get("minimum") {
                ui.small(format!("Valeur minimale déclarée : {minimum}"));
            }
            if let Some(maximum) = definition.get("maximum") {
                ui.small(format!("Valeur maximale déclarée : {maximum}"));
            }
        }
        if definitions.is_empty() {
            ui.small("Cette commande n’a aucune entrée à renseigner.");
        }

        if self.scripts.inputs != previous_inputs {
            self.scripts.write_confirmed = false;
        }

        if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
            ui.label(egui::RichText::new("Sorties annoncées").strong());
            for output in outputs.iter().filter_map(Value::as_str) {
                ui.label(format!("• {output}"));
            }
        }

        let current_inputs = json!(self.scripts.inputs);
        let plan_matches_inputs = self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id.as_str())
                && self.scripts.plan_project_id.as_str() == self.shell.project_id.as_str()
                && plan.get("resolved_inputs") == Some(&current_inputs)
        });
        if self.scripts.plan.is_some()
            && self.scripts.plan_project_id.as_str() != self.shell.project_id.as_str()
        {
            self.clear_pending_script_approval();
        }
        let requires_approval = risk != "read"
            || script
                .get("desktopApprovalOnly")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        let active = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some(script_id.as_str())
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let compilation_preflight_valid =
            script_id != "capcut.compilation-run" || self.compilation_preflight_matches_current();
        let speech_preflight_valid =
            script_id != "speech.analyze" || self.speech_analysis_preflight_matches();
        let vectorize_context_valid = if module_id != "vectorize" {
            true
        } else {
            match script_id.as_str() {
                "vectorize.preflight" | "vectorize.run" => {
                    self.vectorize_link_ready() && self.vectorize_selected_photo_available()
                }
                "vectorize.export" => self.vectorize_result_matches_current(),
                _ => true,
            }
        };
        let vectorize_preflight_valid =
            script_id != "vectorize.run" || self.vectorize_preflight_matches_current();
        let audacity_status_poll_busy =
            module_id == "audio" && self.audacity.watch_poll_plan_pending.is_some();
        let audio_active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let audio_capcut_target_valid = module_id != "audio"
            || audio_active_project.is_some_and(|project| {
                !self.shell.draft_id.is_empty()
                    && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            });
        let audacity_file_valid =
            !audacity_file_required || self.audacity_file_validation_is_valid();
        let audacity_linked = self
            .audacity
            .link_status
            .as_ref()
            .and_then(|status| status.get("link"))
            .is_some_and(|link| !link.is_null());
        let audacity_run_selected = !self.audacity.selected_run_id.is_empty()
            && self.audacity.watch_status.as_ref().is_some_and(|status| {
                status
                    .get("runs")
                    .and_then(Value::as_array)
                    .is_some_and(|runs| {
                        runs.iter().any(|run| {
                            run.get("runId").and_then(Value::as_str)
                                == Some(self.audacity.selected_run_id.as_str())
                        })
                    })
            });
        let audacity_context_valid = if module_id != "audio" {
            true
        } else {
            match script_id.as_str() {
                "audacity.health"
                | "audacity.projects"
                | "audacity.link-status"
                | "audacity.watch-status" => !self.shell.project_id.trim().is_empty(),
                "audacity.project-info" | "audacity.link-preflight" => {
                    !self.shell.project_id.trim().is_empty() && audacity_file_valid
                }
                "audacity.link-save" => {
                    !self.shell.project_id.trim().is_empty()
                        && audacity_file_valid
                        && !self.audacity.selected_track_id.is_empty()
                        && self.audacity_link_preflight_matches_current()
                        && (!self.audacity.replace_existing
                            || !self
                                .audacity
                                .link_status
                                .as_ref()
                                .and_then(|status| status.pointer("/link/fingerprint"))
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .is_empty())
                }
                "audacity.watch-start" => audacity_linked,
                "audacity.watch-stop" => !self.shell.project_id.trim().is_empty(),
                "audacity.run-files" => audacity_run_selected,
                "audacity.run-approve" => {
                    audacity_run_selected
                        && self.audacity.audio_approved
                        && self.audacity_selected_variant_ready()
                        && self.audacity_selected_run_awaits_validation()
                }
                "audacity.capcut-preflight" => {
                    audacity_run_selected
                        && audio_capcut_target_valid
                        && self.audacity_audio_approval_matches_current()
                }
                "audacity.capcut-apply" => {
                    audacity_run_selected
                        && audio_capcut_target_valid
                        && self.audacity_audio_approval_matches_current()
                        && self.audacity_capcut_preflight_matches_current()
                }
                _ => true,
            }
        };
        let mut plan_clicked = false;
        let mut run_clicked = false;
        let mut cancel_clicked = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    audacity_context_valid && !audacity_status_poll_busy,
                    egui::Button::new("Précontrôler cette action"),
                )
                .clicked()
            {
                plan_clicked = true;
            }
            if requires_approval {
                ui.checkbox(
                    &mut self.scripts.write_confirmed,
                    "Confirmer le rendu ou l’écriture",
                );
            }
            let can_run = !active
                && plan_matches_inputs
                && compilation_preflight_valid
                && speech_preflight_valid
                && vectorize_context_valid
                && vectorize_preflight_valid
                && audacity_context_valid
                && !audacity_status_poll_busy
                && (!requires_approval || self.scripts.write_confirmed);
            if ui
                .add_enabled(
                    can_run,
                    egui::Button::new(if requires_approval {
                        "Confirmer et démarrer"
                    } else {
                        "Démarrer"
                    }),
                )
                .clicked()
            {
                run_clicked = true;
            }
            if active && ui.button("Annuler").clicked() {
                cancel_clicked = true;
            }
            if ui.button("Historique des opérations >").clicked() {
                self.shell.operations_search = script_id.clone();
                self.shell.screen = Screen::History;
                self.refresh_operations();
            }
        });
        if self.scripts.plan.is_some() && !plan_matches_inputs {
            ui.colored_label(crate::ui_theme::warning(ui), "Les paramètres ont changé depuis le précontrôle. Valide-les à nouveau avant de démarrer.");
        }
        if !compilation_preflight_valid {
            ui.colored_label(crate::ui_theme::warning(ui), "Le contrôle Compilation réel doit être prêt et correspondre aux réglages actuels avant le lancement.");
        }
        if !speech_preflight_valid {
            ui.colored_label(crate::ui_theme::warning(ui), "Le précontrôle moteur/source/espace doit être prêt et correspondre à la vidéo et aux réglages avant le lancement.");
        }
        if !vectorize_context_valid {
            ui.colored_label(crate::ui_theme::warning(ui), if script_id == "vectorize.export" {
                "Un rendu Vectorize terminé, vérifié et lié au projet actif est requis avant l’export."
            } else {
                "Choisis une photo disponible dans le brouillon CapCut lié et vérifie à nouveau le contexte du projet."
            });
        }
        if !vectorize_preflight_valid {
            ui.colored_label(crate::ui_theme::warning(ui), "Le précontrôle Vectorize doit être prêt et correspondre au projet, à la photo, au profil et au prompt actuels.");
        }
        if !audacity_context_valid {
            ui.colored_label(crate::ui_theme::warning(ui), match script_id.as_str() {
                "audacity.project-info" | "audacity.link-preflight" => "Choisis un .aup3 existant dont le nom correspond exactement au projet Desktop, puis confirme la version Audacity.",
                "audacity.link-save" => "Charge les pistes, sélectionne une piste et réussis le précontrôle du fichier avant la liaison.",
                "audacity.watch-start" => "Recharge ou crée d’abord la liaison Audacity exacte du projet actif.",
                "audacity.run-files" | "audacity.run-approve" => "Actualise l’état Audacity puis sélectionne une prise du projet actif.",
                "audacity.capcut-preflight" => "Sélectionne une prise et approuve son audio; le draftId et le titre CapCut exact doivent être liés.",
                "audacity.capcut-apply" => "Précontrôle CapCut réussi, approbation audio et liaison exacte requis avant ajout.",
                _ => "Le contexte projet requis n’est pas disponible.",
            });
        }
        if audacity_status_poll_busy {
            ui.small("Actualisation du watcher en cours; l’action attend que son précontrôle de lecture seule termine.");
        }
        let input_object = self
            .scripts
            .inputs
            .iter()
            .map(|(key, value)| (key.clone(), json!(value)))
            .collect::<serde_json::Map<_, _>>();
        if plan_clicked {
            self.scripts.plan = None;
            self.scripts.plan_project_id = self.shell.project_id.clone();
            self.clear_pending_script_approval();
            self.send_script_request(
                "module-action.plan",
                "plan",
                json!({ "script_id": script_id, "inputs": input_object }),
            );
        }
        if run_clicked {
            let payload = json!({
                "script_id": script_id,
                "project_id": if self.shell.project_id.trim().is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
                "inputs": input_object
            });
            if requires_approval {
                self.scripts.pending_approval = Some(payload.clone());
                self.send_script_request("module-action.approve", "approve", payload);
            } else {
                self.send_script_request("module-action.run", "run", payload);
            }
        }
        if cancel_clicked {
            if let Some(run) = &self.scripts.run {
                self.send_script_request(
                    "module-action.cancel",
                    "cancel",
                    json!({
                        "run_id": run.get("runId"),
                        "project_id": run.get("projectId")
                    }),
                );
            }
        }
        if let Some(plan) = self.scripts.plan.as_ref().filter(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id.as_str())
        }) {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Précontrôle et ressources").strong());
                if let Some(commands) = plan.get("resolved_commands") {
                    ui.monospace(serde_json::to_string_pretty(commands).unwrap_or_default());
                }
                if let Some(resources) = plan
                    .get("script")
                    .and_then(|script| script.get("resources"))
                {
                    ui.small(format!("Réservation demandée : {resources}"));
                }
            });
        }
        let saved_audacity_run = (module_id == "audio" && script_id == "audacity.run-files")
            .then(|| {
                self.audacity.run_files_result.as_ref().map(|output| {
                    json!({
                        "scriptId": "audacity.run-files",
                        "status": "completed",
                        "runId": output.get("runId"),
                        "createdAt": "résultat conservé dans Desktop",
                        "logs": [{
                            "stream": "stdout",
                            "message": serde_json::to_string(output).unwrap_or_default(),
                        }],
                    })
                })
            })
            .flatten();
        let display_run = self
            .scripts
            .run
            .as_ref()
            .filter(|run| {
                run.get("scriptId").and_then(Value::as_str) == Some(script_id.as_str())
                    && (module_id != "audio"
                        || run.get("projectId").and_then(Value::as_str)
                            == Some(self.shell.project_id.as_str()))
            })
            .cloned()
            .or(saved_audacity_run);
        if let Some(run) = display_run.as_ref() {
            let audacity_files = if module_id == "audio" && script_id == "audacity.run-files" {
                script_stdout_json(run)
                    .filter(|result| {
                        result.get("format").and_then(Value::as_str)
                            == Some("track-content-audacity-run-files-v1")
                    })
                    .and_then(|result| result.get("files").and_then(Value::as_array).cloned())
            } else {
                None
            };
            let audacity_run_id = script_stdout_json(run)
                .and_then(|result| {
                    result
                        .get("runId")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .or_else(|| run.get("runId").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            let audacity_audio_candidates = audacity_files
                .as_deref()
                .map(audacity_audio_comparison_candidates)
                .unwrap_or_default();
            let audacity_draft_id = self
                .draft_id_if_project(&self.shell.project_id)
                .unwrap_or_default()
                .to_owned();
            let mut requested_audacity_file_action: Option<(
                String,
                String,
                String,
                String,
                String,
                ScriptArtifactIoAction,
            )> = None;
            let mut requested_audacity_audio_preview: Option<(String, String, String)> = None;
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Exécution");
                    ui.label(run.get("status").and_then(Value::as_str).unwrap_or("—"));
                    if active {
                        ui.spinner();
                    }
                });
                ui.small(format!(
                    "{} · {}",
                    run.get("runId").and_then(Value::as_str).unwrap_or("—"),
                    run.get("createdAt")
                        .and_then(Value::as_str)
                        .unwrap_or("date inconnue")
                ));
                if let Some(error) = run.get("error").and_then(Value::as_str) {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if let Some(outputs) = run.get("outputs") {
                    ui.label("Sorties enregistrées par le moteur");
                    ui.monospace(serde_json::to_string_pretty(outputs).unwrap_or_default());
                }
                if let Some(files) = &audacity_files {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Fichiers du run Audacity").strong());
                    ui.small("Chaque accès revalide le chemin sous les données Desktop. Les fichiers audio s’ouvrent avec l’application Windows associée.");
                    for item in files {
                        let name = item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("fichier sans nom");
                        if item.get("available").and_then(Value::as_bool) != Some(true) {
                            ui.colored_label(
                                crate::ui_theme::warning(ui),
                                format!(
                                    "{name} · {}",
                                    item.get("error")
                                        .and_then(Value::as_str)
                                        .unwrap_or("indisponible")
                                ),
                            );
                            continue;
                        }
                        let storage_ref = item
                            .get("storageRef")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let artifact_id = item
                            .get("artifactId")
                            .and_then(Value::as_str)
                            .filter(|artifact_id| !artifact_id.is_empty())
                            .unwrap_or(storage_ref)
                            .to_owned();
                        let sha256 = item
                            .get("sha256")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        let access_enabled = !storage_ref.is_empty()
                            && sha256.len() == 64
                            && sha256.bytes().all(|byte| byte.is_ascii_hexdigit());
                        let is_text_content = Path::new(storage_ref)
                            .extension()
                            .and_then(|extension| extension.to_str())
                            .is_some_and(|extension| {
                                extension.eq_ignore_ascii_case("json")
                                    || extension.eq_ignore_ascii_case("srt")
                            });
                        let cached_text = self
                            .scripts
                            .artifact_io
                            .text_cache
                            .as_ref()
                            .filter(|cache| {
                                cache.project_id == self.shell.project_id
                                    && cache.draft_id == audacity_draft_id
                                    && cache.run_id == audacity_run_id
                                    && cache.artifact_id == artifact_id
                                    && cache.sha256.eq_ignore_ascii_case(&sha256)
                            })
                            .map(|cache| cache.contents.clone());
                        crate::ui_theme::workspace_panel(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(name);
                                ui.label(format!(
                                    "{} octets",
                                    item.get("sizeBytes").and_then(Value::as_u64).unwrap_or(0)
                                ));
                                if ui.small_button("Copier le chemin").clicked() {
                                    ui.ctx().copy_text(storage_ref.to_owned());
                                }
                                if ui
                                    .add_enabled(access_enabled, egui::Button::new("Ouvrir"))
                                    .clicked()
                                {
                                    requested_audacity_file_action = Some((
                                        audacity_run_id.clone(),
                                        artifact_id.clone(),
                                        storage_ref.to_owned(),
                                        name.to_owned(),
                                        sha256.clone(),
                                        ScriptArtifactIoAction::Open,
                                    ));
                                }
                                if ui
                                    .add_enabled(
                                        access_enabled,
                                        egui::Button::new("Enregistrer une copie"),
                                    )
                                    .clicked()
                                {
                                    requested_audacity_file_action = Some((
                                        audacity_run_id.clone(),
                                        artifact_id.clone(),
                                        storage_ref.to_owned(),
                                        name.to_owned(),
                                        sha256.clone(),
                                        ScriptArtifactIoAction::Export(None),
                                    ));
                                }
                                if item
                                    .get("mimeType")
                                    .and_then(Value::as_str)
                                    .is_some_and(|mime| mime.starts_with("audio/"))
                                {
                                    if ui
                                        .add_enabled(
                                            access_enabled,
                                            egui::Button::new("Écouter dans Desktop"),
                                        )
                                        .clicked()
                                    {
                                        requested_audacity_audio_preview = Some((
                                            name.to_owned(),
                                            storage_ref.to_owned(),
                                            sha256.clone(),
                                        ));
                                    }
                                }
                                if is_text_content {
                                    if ui
                                        .add_enabled(
                                            access_enabled,
                                            egui::Button::new("Copier le contenu"),
                                        )
                                        .clicked()
                                    {
                                        if let Some(contents) = &cached_text {
                                            ui.ctx().copy_text(contents.clone());
                                        } else {
                                            requested_audacity_file_action = Some((
                                                audacity_run_id.clone(),
                                                artifact_id.clone(),
                                                storage_ref.to_owned(),
                                                name.to_owned(),
                                                sha256.clone(),
                                                ScriptArtifactIoAction::CopyText,
                                            ));
                                        }
                                    }
                                }
                            });
                            ui.small(format!(
                                "SHA-256 {}",
                                item.get("sha256")
                                    .and_then(Value::as_str)
                                    .unwrap_or("absent")
                            ));
                        });
                    }
                }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    let text = logs
                        .iter()
                        .map(|entry| {
                            format!(
                                "{} [{}] {}",
                                entry.get("timestamp").and_then(Value::as_str).unwrap_or(""),
                                entry.get("stream").and_then(Value::as_str).unwrap_or(""),
                                entry.get("message").and_then(Value::as_str).unwrap_or("")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    if ui.button("Copier les journaux").clicked() {
                        ui.ctx().copy_text(text);
                    }
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for entry in logs.iter().rev().take(80).rev() {
                                ui.monospace(
                                    entry.get("message").and_then(Value::as_str).unwrap_or(""),
                                );
                            }
                        });
                }
            });
            if module_id == "audio" && script_id == "audacity.run-files" {
                self.audacity_comparison_screen(ui, &audacity_run_id, &audacity_audio_candidates);
            }
            if let Some((name, storage_ref, expected_sha256)) = requested_audacity_audio_preview {
                self.start_artifact_audio_preview(name, storage_ref, expected_sha256);
            }
            if module_id == "audio" {
                self.artifact_audio_preview_screen(ui);
            }
            if let Some((run_id, artifact_id, storage_ref, name, sha256, action)) =
                requested_audacity_file_action
            {
                self.start_script_artifact_action(
                    &run_id,
                    &artifact_id,
                    &storage_ref,
                    &name,
                    &sha256,
                    action,
                    ui.ctx(),
                );
            }
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }

    pub(super) fn draft_id_if_project(&self, project_id: &str) -> Option<&str> {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .and_then(|project| project.draft_id.as_deref())
    }

    pub(super) fn render_module_action_shortcuts(&mut self, ui: &mut egui::Ui, module_id: &str) {
        self.render_module_action_shortcuts_layout(ui, module_id, None, 34.0, true);
    }

    pub(super) fn render_module_action_shortcuts_contents(
        &mut self,
        ui: &mut egui::Ui,
        module_id: &str,
        column_count_override: Option<usize>,
        button_height: f32,
    ) {
        self.render_module_action_shortcuts_layout(
            ui,
            module_id,
            column_count_override,
            button_height,
            false,
        );
    }

    fn render_module_action_shortcuts_layout(
        &mut self,
        ui: &mut egui::Ui,
        module_id: &str,
        column_count_override: Option<usize>,
        button_height: f32,
        framed: bool,
    ) {
        let related_scripts = crate::tool_catalog::available_script_ids(module_id);
        if related_scripts.is_empty() {
            return;
        }
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({
                "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }
            }));
        }
        let inline_scripts: Vec<&str> = related_scripts
            .iter()
            .copied()
            .filter(|script_id| !(module_id == "speech" && *script_id == "speech.separate-copy"))
            .collect();
        let shortcut_actions: Vec<(String, String)> = inline_scripts
            .iter()
            .map(|script_id| {
                let title = self
                    .scripts
                    .catalog
                    .iter()
                    .find(|script| script.get("id").and_then(Value::as_str) == Some(script_id))
                    .and_then(|script| script.get("name").and_then(Value::as_str))
                    .unwrap_or(script_id);
                ((*script_id).to_owned(), title.to_owned())
            })
            .collect();
        let mut render_contents = |ui: &mut egui::Ui| {
            ui.label(
                egui::RichText::new(if module_id == "hyperframes" {
                    "Actions HyperFrames"
                } else {
                    "Actions natives déjà raccordées"
                })
                .strong(),
            );
            ui.small(if module_id == "hyperframes" {
                "Choisir une action ouvre son formulaire dans Scripts agents. Rien ne démarre depuis ces boutons. Le rendu demande ensuite un précontrôle et une confirmation Desktop."
            } else {
                "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop."
            });
            let max_columns = column_count_override.unwrap_or_else(|| {
                if ui.available_width() >= 1100.0 {
                    4
                } else if ui.available_width() >= 620.0 {
                    2
                } else {
                    1
                }
            });
            let column_count = max_columns.min(shortcut_actions.len()).max(1);
            let column_width = ((ui.available_width() - 8.0 * (column_count - 1) as f32)
                / column_count as f32)
                .max(140.0);
            egui::Grid::new(("module-action-shortcuts", module_id))
                .num_columns(column_count)
                .spacing(egui::vec2(8.0, 8.0))
                .show(ui, |ui| {
                    for (index, (script_id, title)) in shortcut_actions.iter().enumerate() {
                        let selected =
                            module_id != "hyperframes" && self.shell.module_action_id == *script_id;
                        let tile_fill = if selected {
                            ui.visuals().selection.bg_fill
                        } else {
                            ui.visuals().widgets.inactive.bg_fill
                        };
                        let clicked = ui
                            .add_sized(
                                [column_width, button_height],
                                egui::Button::new(title)
                                    .selected(selected)
                                    .fill(tile_fill)
                                    .stroke(ui.visuals().widgets.inactive.bg_stroke)
                                    .wrap(),
                            )
                            .clicked();
                        if clicked {
                            if self.shell.module_action_id != *script_id {
                                self.scripts.inputs.clear();
                                self.scripts.plan = None;
                                self.scripts.plan_project_id.clear();
                                self.clear_pending_script_approval();
                            }
                            self.shell.module_action_id = script_id.clone();
                            self.scripts.selected_id = script_id.clone();
                            if module_id == "hyperframes" {
                                self.open_or_focus_tab(WorkspaceTab::module("scripts"));
                            }
                        }
                        if index % column_count == column_count - 1
                            || index + 1 == shortcut_actions.len()
                        {
                            ui.end_row();
                        }
                    }
                });
        };
        if framed {
            crate::ui_theme::workspace_panel(ui, render_contents);
        } else {
            render_contents(ui);
        }
        if module_id == "quiz-video" {
            self.sync_quiz_video_render_inputs();
        }
        if module_id == "visual-variation" {
            self.sync_visual_variation_inputs();
        }
        if module_id == "speech" {
            self.sync_speech_script_inputs();
        }
        if module_id == "vectorize" {
            self.sync_vectorize_script_inputs();
        }
        if module_id == "audio" {
            let title = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id)
                .map(|project| project.title.clone())
                .unwrap_or_default();
            self.scripts
                .inputs
                .insert("projectId".to_owned(), self.shell.project_id.clone());
            self.scripts.inputs.insert("projectTitle".to_owned(), title);
        }
        if module_id == "comparison"
            && matches!(
                self.shell.module_action_id.as_str(),
                "capcut.comparison-append-preflight" | "capcut.comparison-append"
            )
        {
            let project =
                self.project_catalog.projects.iter().find(|project| {
                    project.project_id == self.workspaces.comparison.loaded_project_id
                });
            self.scripts.inputs.insert(
                "projectId".to_owned(),
                self.workspaces.comparison.loaded_project_id.clone(),
            );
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
            let request_path = self
                .workspaces
                .comparison
                .artifacts
                .iter()
                .find(|artifact| {
                    artifact.name == "manifest.json"
                        && self.workspaces.comparison.loaded_project_id == self.shell.project_id
                        && !self.workspaces.comparison.dirty
                        && artifact
                            .metadata
                            .get("expectedRevision")
                            .and_then(Value::as_i64)
                            == Some(self.workspaces.comparison.loaded_revision)
                })
                .map(|artifact| artifact.storage_ref.clone())
                .unwrap_or_default();
            self.scripts
                .inputs
                .insert("requestPath".to_owned(), request_path);
            self.scripts
                .inputs
                .insert("trackTitle".to_owned(), "COMPARAISON".to_owned());
        }
        if module_id == "capcut"
            && self
                .shell
                .module_action_id
                .starts_with("capcut.transitions-")
        {
            let project = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id);
            let values = [
                ("projectId", self.shell.project_id.clone()),
                (
                    "draftId",
                    project
                        .and_then(|item| item.draft_id.clone())
                        .unwrap_or_default(),
                ),
                (
                    "projectTitle",
                    project.map(|item| item.title.clone()).unwrap_or_default(),
                ),
                (
                    "expectedFingerprint",
                    self.capcut
                        .audit_report
                        .as_ref()
                        .and_then(|report| report.pointer("/audit/timelineHashes"))
                        .and_then(Value::as_array)
                        .map(|hashes| {
                            hashes
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(":")
                        })
                        .unwrap_or_default(),
                ),
            ];
            for (key, value) in values {
                self.scripts.inputs.insert(key.to_owned(), value);
            }
            self.scripts
                .inputs
                .entry("targetAction".to_owned())
                .or_insert_with(|| "apply".to_owned());
        }
        if module_id == "hyperframes" && self.shell.module_action_id.starts_with("hyperframes.") {
            let project_changed = self
                .scripts
                .inputs
                .get("projectId")
                .is_some_and(|value| value != &self.shell.project_id);
            self.scripts
                .inputs
                .insert("projectId".to_owned(), self.shell.project_id.clone());
            self.scripts
                .inputs
                .entry("quality".to_owned())
                .or_insert_with(|| "preview".to_owned());
            if project_changed {
                self.scripts.plan = None;
            }
        }
        if module_id == "capcut" && self.shell.module_action_id == "capcut.transitions-restore" {
            let backups = self
                .shell
                .operations
                .iter()
                .filter(|operation| {
                    operation.project_id == self.shell.project_id
                        && operation.tool_id == "capcut"
                        && operation.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                })
                .filter_map(|operation| {
                    operation
                        .outputs
                        .get("backup")
                        .and_then(Value::as_str)
                        .map(|backup| (backup.to_owned(), operation.operation_id.clone()))
                })
                .collect::<Vec<_>>();
            if !backups.is_empty() {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Sauvegardes enregistrées pour ce brouillon").strong(),
                    );
                    for (backup, operation_id) in backups.iter().take(12) {
                        let selected = self
                            .scripts
                            .inputs
                            .get("backup")
                            .is_some_and(|current| current == backup);
                        if ui
                            .selectable_label(selected, format!("{} · {}", operation_id, backup))
                            .clicked()
                        {
                            self.scripts
                                .inputs
                                .insert("backup".to_owned(), backup.clone());
                            self.scripts.plan = None;
                        }
                    }
                });
            }
        }
        self.render_module_action_form(ui, module_id);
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

fn validate_audacity_project_file(context: &AudacityFileValidationContext) -> Result<(), String> {
    let path = Path::new(&context.project_path);
    if !path.is_file() {
        return Err("Le fichier .aup3 sélectionné est absent ou inaccessible.".to_owned());
    }
    if !path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("aup3"))
    {
        return Err("Le fichier sélectionné doit avoir l’extension .aup3.".to_owned());
    }
    let file_title = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    if file_title != context.project_title {
        return Err(
            "Le nom du fichier Audacity doit correspondre exactement au titre du projet actif."
                .to_owned(),
        );
    }
    if !matches!(context.app_version.as_str(), "3.7.x" | "4.x") {
        return Err("La version Audacity doit être 3.7.x ou 4.x.".to_owned());
    }
    Ok(())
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
