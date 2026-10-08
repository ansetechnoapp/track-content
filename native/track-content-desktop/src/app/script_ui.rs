//! Shared script request, polling, and tool action form UI.

use super::{
    ArtifactAction, Command, Duration, Instant, Path, PathBuf, ProjectRegistrySyncUiState, Screen,
    TrackContentApp, Value, WorkspaceTab, audacity_audio_comparison_candidates, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, script_stdout_json,
};

impl TrackContentApp {
    pub(super) fn send_script_request(&mut self, id: &str, command: &str, mut payload: Value) {
        let Some(bridge) = &self.scripts.bridge else {
            self.shell.error = Some(
                "Le moteur des scripts agents n’est pas disponible dans cette installation."
                    .to_owned(),
            );
            return;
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
                self.shell.error = Some("Action bloquée : le draftId doit être celui de la liaison CapCut exacte du projet actif, avec des titres Studio et CapCut identiques.".to_owned());
                return;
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
                self.visual_variation.error = Some("Action bloquée : choisis un projet natif lié au draftId CapCut exact, avec des titres Studio et CapCut identiques.".to_owned());
                return;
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
                self.compilation.error = Some("Action bloquée : sélectionne le projectId natif actif et son draftId lié exact avec les titres Studio/CapCut identiques.".to_owned());
                return;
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
            self.dynamic_text.error = Some("Choisis un projet natif existant avant de précontrôler ou rendre un texte dynamique.".to_owned());
            return;
        }
        if matches!(command, "plan" | "approve" | "run")
            && matches!(
                payload.get("script_id").and_then(Value::as_str),
                Some("video.motion-sequence-preflight" | "video.motion-sequence-render")
            )
        {
            let script_id = payload
                .get("script_id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let requested_project = payload
                .get("project_id")
                .and_then(Value::as_str)
                .unwrap_or(self.shell.project_id.as_str());
            let requested_path = payload
                .pointer("/inputs/requestPath")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let active_path = self
                .workspaces
                .motion_workspace
                .request_path
                .as_ref()
                .map(|path| path.to_string_lossy().to_string());
            let request_matches = crate::motion::read_sequence_render_request(requested_path)
                .ok()
                .is_some_and(|(request, request_sha256)| {
                    let current_snapshot = self
                        .workspaces
                        .motion_workspace
                        .snapshot
                        .as_ref()
                        .and_then(|snapshot| serde_json::to_value(snapshot).ok());
                    let request_snapshot = serde_json::to_value(&request.snapshot).ok();
                    request.project_id == requested_project
                        && request.project_id == self.shell.project_id
                        && request.request_id == self.workspaces.motion_workspace.request_id
                        && request_sha256 == self.workspaces.motion_workspace.request_sha256
                        && request.expected_revision
                            == self.workspaces.motion_workspace.expected_revision
                        && Some(requested_path.to_owned()) == active_path
                        && current_snapshot == request_snapshot
                });
            let preflight_matches = script_id == "video.motion-sequence-preflight"
                || self
                    .workspaces
                    .motion_workspace
                    .preflight
                    .as_ref()
                    .is_some_and(|preflight| {
                        crate::motion::read_sequence_render_request(requested_path)
                            .ok()
                            .is_some_and(|(request, request_sha256)| {
                                crate::motion::validate_sequence_preflight(
                                    &request,
                                    &request_sha256,
                                    preflight,
                                )
                                .is_ok()
                            })
                    });
            if !request_matches || !preflight_matches {
                self.workspaces.motion_workspace.error = Some("Action bloquée : la demande Motion, le projet actif ou le précontrôle ne correspond plus au brouillon soumis. Préparez une nouvelle demande.".to_owned());
                return;
            }
        }
        let project_registry_sync =
            payload.get("script_id").and_then(Value::as_str) == Some("project.registry-sync");
        let object = payload.as_object_mut().expect("objet JSON créé ci-dessus");
        object.insert("id".to_owned(), json!(id));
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
        if let Err(error) = bridge.send(payload) {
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
        }
    }

    pub(super) fn poll_script_bridge(&mut self) {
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
            let id = response
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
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
                if id == "captures.sources" {
                    self.capture.sources_loading = false;
                    self.capture.result_error = Some(error.to_owned());
                    continue;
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
                            self.refresh_projects();
                            let projected_count = self.project_catalog.registry_projects.len()
                                + self.project_catalog.archived_registry_projects.len();
                            let expected_count = receipt
                                .get("project_count")
                                .and_then(Value::as_u64)
                                .unwrap_or_default()
                                as usize;
                            if projected_count != expected_count {
                                self.project_catalog.registry_sync_state =
                                    ProjectRegistrySyncUiState::Failed;
                                self.project_catalog.registry_sync_status = format!(
                                    "Échec de la relecture : {projected_count}/{expected_count} projets visibles; nouvelle tentative automatique dans 30 s."
                                );
                                self.project_catalog.next_registry_sync =
                                    Instant::now() + Duration::from_secs(30);
                            } else {
                                self.project_catalog.registry_sync_state =
                                    ProjectRegistrySyncUiState::Succeeded;
                                self.project_catalog.registry_sync_status = format!(
                                    "Synchronisé : {expected_count} projets · {} actifs · {} archivés · {} liaisons à vérifier.",
                                    receipt
                                        .get("active_projects")
                                        .and_then(Value::as_u64)
                                        .unwrap_or_default(),
                                    receipt
                                        .get("archived_projects")
                                        .and_then(Value::as_u64)
                                        .unwrap_or_default(),
                                    receipt
                                        .get("blocked_links")
                                        .and_then(Value::as_u64)
                                        .unwrap_or_default(),
                                );
                                self.project_catalog.next_registry_sync =
                                    Instant::now() + Duration::from_secs(60);
                            }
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
                "captures.sources" => {
                    self.capture.sources_loading = false;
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
                        self.capture.result_error = Some("Résultat ignoré : le projet ou sa liaison CapCut a changé pendant l’inspection.".to_owned());
                        continue;
                    }
                    self.capture.sources_loaded_project_id = format!(
                        "{}\u{1f}{}\u{1f}{}",
                        self.shell.project_id,
                        result
                            .get("draftId")
                            .and_then(Value::as_str)
                            .unwrap_or_default(),
                        result
                            .get("projectTitle")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                    );
                    self.capture.sources_report = Some(result.clone());
                    let first_available = result
                        .get("media")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .find(|item| item.get("available").and_then(Value::as_bool) == Some(true))
                        .and_then(|item| item.get("mediaId"))
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    self.capture.sources_selected_media_id = first_available.unwrap_or_default();
                    self.scripts
                        .inputs
                        .insert("projectId".to_owned(), self.shell.project_id.clone());
                    self.scripts.inputs.insert(
                        "mediaId".to_owned(),
                        self.capture.sources_selected_media_id.clone(),
                    );
                    self.capture.preview = None;
                    self.capture.result_error = None;
                    self.capture.result_notice = Some(format!(
                        "{} vidéo(s) CapCut trouvée(s), dont {} exploitable(s).",
                        result
                            .get("media")
                            .and_then(Value::as_array)
                            .map_or(0, Vec::len),
                        result
                            .get("media")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter(
                                |item| item.get("available").and_then(Value::as_bool) == Some(true)
                            )
                            .count()
                    ));
                }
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
                    self.shell.error = None;
                    if id == "module-action.plan" {
                        self.finish_audacity_watch_poll_plan(result);
                    }
                }
                "scripts.approve" | "module-action.approve" => {
                    if let Some(mut payload) = self.scripts.pending_approval.take() {
                        if let Some(approval_id) = result.get("approval_id").cloned() {
                            payload
                                .as_object_mut()
                                .expect("la charge utile en attente est un objet")
                                .insert("approval_id".to_owned(), approval_id);
                            self.send_script_request("scripts.run", "run", payload);
                        } else {
                            self.shell.error = Some(
                                "Le moteur n’a pas produit de reçu de confirmation.".to_owned(),
                            );
                        }
                    }
                }
                "scripts.run" | "module-action.run" => {
                    self.scripts.run = Some(result.clone());
                    self.scripts.plan = None;
                    self.shell.error = None;
                    self.scripts.next_status_poll = Instant::now();
                    self.process_motion_template_script_result(result);
                    self.process_motion_sequence_script_result(result);
                    self.process_dynamic_text_script_result(result);
                    self.process_visual_variation_script_result(result);
                    self.process_compilation_script_result(result);
                    self.process_frame_animation_script_result(result);
                    self.process_voice_tts_script_result(result);
                    self.process_voice_sync_script_result(result);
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
                        self.process_dynamic_text_script_result(result);
                        self.process_visual_variation_script_result(result);
                        self.process_compilation_script_result(result);
                        self.process_frame_animation_script_result(result);
                        self.process_voice_tts_script_result(result);
                        self.process_voice_sync_script_result(result);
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
        ui.heading("Scripts agents");
        ui.label("Choisis une action à gauche, vérifie ses paramètres à droite, puis précontrôle-la avant tout démarrage.");
        ui.small(format!(
            "projectId actif : {} · aucun shell libre",
            if self.shell.project_id.is_empty() {
                "desktop-global"
            } else {
                self.shell.project_id.as_str()
            }
        ));
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.scripts.search)
                    .hint_text("nom, famille, commande…")
                    .desired_width(360.0),
            );
            if ui.button("Actualiser le registre").clicked() {
                self.send_script_request("scripts.catalog", "catalog", json!({}));
            }
        });
        let search = self.scripts.search.trim().to_lowercase();
        let filtered: Vec<Value> = self
            .scripts
            .catalog
            .iter()
            .filter(|script| {
                search.is_empty()
                    || ["id", "name", "family", "description", "entrypoint"]
                        .iter()
                        .filter_map(|key| script.get(*key).and_then(Value::as_str))
                        .any(|value| value.to_lowercase().contains(&search))
            })
            .take(100)
            .cloned()
            .collect();
        ui.add_space(8.0);
        let available_size = ui.available_size();
        let separator_width = ui.spacing().item_spacing.x;
        let catalog_width = (available_size.x * 0.36)
            .clamp(280.0, 420.0)
            .min(available_size.x * 0.45);
        let details_width = (available_size.x - catalog_width - separator_width).max(0.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(catalog_width, available_size.y),
                egui::Layout::top_down(egui::Align::Min),
                |catalog_ui| {
            catalog_ui.heading(format!("Catalogue · {} résultat(s)", filtered.len()));
            egui::ScrollArea::vertical()
                .id_salt("agent-scripts-catalog")
                .auto_shrink([false, false])
                .show(catalog_ui, |ui| {
                    for script in &filtered {
                        let id = script.get("id").and_then(Value::as_str).unwrap_or_default();
                        let name = script.get("name").and_then(Value::as_str).unwrap_or(id);
                        let family = script.get("family").and_then(Value::as_str).unwrap_or("Autre");
                        let risk = script.get("risk").and_then(Value::as_str).unwrap_or("inconnu");
                        ui.push_id(("agent-script-catalog-row", id), |ui| {
                            let selected = ui.selectable_label(self.scripts.selected_id == id, name);
                            if selected.clicked() && self.scripts.selected_id != id {
                                self.scripts.selected_id = id.to_owned();
                                self.scripts.inputs.clear();
                                self.scripts.plan = None;
                            }
                            ui.small(format!("{family} · risque {risk}"));
                            ui.small(id);
                            ui.separator();
                        });
                    }
                    if filtered.is_empty() {
                        ui.label("Aucune action ne correspond à cette recherche.");
                    }
                });
                },
            );
            ui.separator();
            ui.allocate_ui_with_layout(
                egui::vec2(details_width, available_size.y),
                egui::Layout::top_down(egui::Align::Min),
                |details_ui| {

            details_ui.heading("Détails et validation");
            egui::ScrollArea::vertical()
                .id_salt("agent-scripts-details")
                .auto_shrink([false, false])
                .show(details_ui, |ui| {
                    let selected = self.scripts.catalog.iter().find(|script| {
                        script.get("id").and_then(Value::as_str)
                            == Some(self.scripts.selected_id.as_str())
                    }).cloned();

                    if let Some(script) = selected {
                        let script_id = self.scripts.selected_id.clone();
                        let name = script.get("name").and_then(Value::as_str)
                            .unwrap_or(&script_id).to_owned();
                        let risk = script.get("risk").and_then(Value::as_str)
                            .unwrap_or("inconnu").to_owned();
                        ui.heading(name);
                        ui.label(script.get("description").and_then(Value::as_str)
                            .unwrap_or("Aucune description fournie par le registre."));
                        ui.small(format!(
                            "{} · risque {} · durée estimée {} s · réversible : {}",
                            script.get("language").and_then(Value::as_str).unwrap_or("runtime"),
                            risk,
                            script.get("estimatedDurationSeconds").and_then(Value::as_u64).unwrap_or(0),
                            script.get("reversible").and_then(Value::as_bool).unwrap_or(false)
                        ));
                        if let Some(resources) = script.get("resources") {
                            ui.small(format!("Ressources demandées : {resources}"));
                        }
                        ui.separator();

                        if let Some(inputs) = script.get("inputs").and_then(Value::as_array) {
                            ui.label(egui::RichText::new("Paramètres").strong());
                            for definition in inputs {
                                let id = definition.get("id").and_then(Value::as_str)
                                    .unwrap_or_default().to_owned();
                                if id.is_empty() { continue; }
                                let label = definition.get("label").and_then(Value::as_str)
                                    .unwrap_or(&id).to_owned();
                                let required = definition.get("required").and_then(Value::as_bool)
                                    .unwrap_or(false);
                                let placeholder = definition.get("placeholder").and_then(Value::as_str)
                                    .unwrap_or("").to_owned();
                                let input_type = definition.get("type").and_then(Value::as_str)
                                    .unwrap_or("text").to_owned();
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
                                ui.push_id(("agent-script-input", script_id.as_str(), id.as_str()), |ui| {
                                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                                    if let Some(locked_input) = locked_input {
                                        *value = locked_input.clone();
                                        ui.monospace(if id == "draftId" && locked_input.is_empty() {
                                            "Aucune liaison CapCut".to_owned()
                                        } else { locked_input });
                                        ui.small(if id == "draftId" {
                                            "Cible verrouillée sur le draftId CapCut lié au projet actif."
                                        } else {
                                            "Demande verrouillée sur le brouillon Motion actif."
                                        });
                                    } else if let Some(choices) = definition.get("choices").and_then(Value::as_array) {
                                        let choices: Vec<String> = choices.iter().filter_map(Value::as_str)
                                            .map(str::to_owned).collect();
                                        egui::ComboBox::from_id_salt(("agent-script-choice", id.as_str()))
                                            .selected_text(if value.is_empty() { "Choisir une valeur…" } else { value.as_str() })
                                            .show_ui(ui, |ui| {
                                                for choice in choices {
                                                    ui.selectable_value(value, choice.clone(), choice);
                                                }
                                            });
                                    } else if input_type == "textarea" || input_type == "multiline" {
                                        ui.add(egui::TextEdit::multiline(value)
                                            .hint_text(&placeholder).desired_rows(3)
                                            .desired_width(ui.available_width()));
                                    } else {
                                        ui.add(egui::TextEdit::singleline(value)
                                            .hint_text(&placeholder)
                                            .desired_width(ui.available_width()));
                                    }
                                    if let Some(minimum) = definition.get("minimum") {
                                        ui.small(format!("Minimum : {minimum}"));
                                    }
                                    if let Some(maximum) = definition.get("maximum") {
                                        ui.small(format!("Maximum : {maximum}"));
                                    }
                                    ui.add_space(5.0);
                                });
                            }
                            if inputs.is_empty() { ui.small("Aucun paramètre à renseigner."); }
                        }
                        if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
                            ui.label(egui::RichText::new("Résultats prévus").strong());
                            for output in outputs.iter().filter_map(Value::as_str) {
                                ui.label(format!("• {output}"));
                            }
                        }

                        let current_inputs = json!(self.scripts.inputs);
                        let plan_matches_inputs = self.scripts.plan.as_ref()
                            .is_some_and(|plan| plan.get("resolved_inputs") == Some(&current_inputs));
                        let requires_approval = self.scripts.plan.as_ref()
                            .and_then(|plan| plan.get("requires_human_approval"))
                            .and_then(Value::as_bool).unwrap_or(risk != "read");

                        ui.separator();
                        if ui.button("1 · Précontrôler et afficher le plan").clicked() {
                            let values = self.scripts.inputs.iter()
                                .map(|(key, value)| (key.clone(), json!(value)))
                                .collect::<serde_json::Map<_, _>>();
                            self.send_script_request("scripts.plan", "plan", json!({
                                "script_id": script_id, "inputs": values
                            }));
                        }
                        if let Some(plan) = &self.scripts.plan {
                            crate::ui_theme::workspace_panel(ui, |ui| {
                                ui.label(egui::RichText::new("Résultat du précontrôle").strong());
                                if !plan_matches_inputs {
                                    ui.colored_label(crate::ui_theme::warning(ui),
                                        "Les paramètres ont changé. Recommence le précontrôle.");
                                } else {
                                    ui.label("Paramètres identiques à ceux précontrôlés.");
                                }
                                if let Some(commands) = plan.get("resolved_commands") {
                                    let mut command_text = serde_json::to_string_pretty(commands)
                                        .unwrap_or_else(|_| commands.to_string());
                                    ui.horizontal(|ui| {
                                        ui.label("Commande autorisée");
                                        if ui.small_button("Copier").clicked() {
                                            ui.ctx().copy_text(command_text.clone());
                                        }
                                    });
                                    ui.add(egui::TextEdit::multiline(&mut command_text)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_rows(5)
                                        .desired_width(ui.available_width())
                                        .interactive(false));
                                }
                            });
                        }
                        if requires_approval {
                            ui.checkbox(&mut self.scripts.write_confirmed,
                                "J’autorise cette écriture ou ce rendu dans Track Content Desktop");
                        }
                        let active = self.scripts.run.as_ref()
                            .and_then(|run| run.get("status")).and_then(Value::as_str)
                            .is_some_and(|status| matches!(status, "queued" | "running"));
                        let can_run = !active && plan_matches_inputs
                            && (!requires_approval || self.scripts.write_confirmed);
                        if ui.add_enabled(can_run, egui::Button::new("2 · Confirmer et démarrer"))
                            .clicked()
                        {
                            let values = self.scripts.inputs.iter()
                                .map(|(key, value)| (key.clone(), json!(value)))
                                .collect::<serde_json::Map<_, _>>();
                            let payload = json!({
                                "script_id": script_id,
                                "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
                                "inputs": values
                            });
                            if requires_approval {
                                self.scripts.pending_approval = Some(payload.clone());
                                self.send_script_request("scripts.approve", "approve", payload);
                            } else {
                                self.send_script_request("scripts.run", "run", payload);
                            }
                        }
                        if active && ui.button("Annuler l’exécution").clicked() {
                            if let Some(run) = &self.scripts.run {
                                self.send_script_request("scripts.cancel", "cancel", json!({
                                    "run_id": run.get("runId"), "project_id": run.get("projectId")
                                }));
                            }
                        }
                    } else {
                        ui.label("Sélectionne une action dans le catalogue à gauche.");
                    }

                    if let Some(run) = self.scripts.run.clone() {
                        ui.separator();
                        ui.label(egui::RichText::new("Exécution sélectionnée").strong());
                        ui.label(format!("État : {} · action : {}",
                            run.get("status").and_then(Value::as_str).unwrap_or("inconnu"),
                            run.get("scriptId").and_then(Value::as_str).unwrap_or("inconnue")
                        ));
                        if let Some(approval) = run.get("humanApproval") {
                            let approval_label = if approval
                                .get("approvalSource")
                                .and_then(Value::as_str)
                                == Some("conversation")
                            {
                                "Approbation conversationnelle"
                            } else {
                                "Confirmation Desktop"
                            };
                            ui.small(format!("{approval_label} : {} · {}",
                                approval.get("approvedBy").and_then(Value::as_str)
                                    .unwrap_or("utilisateur Desktop"),
                                approval.get("approvedAt").and_then(Value::as_str)
                                    .unwrap_or("heure inconnue")
                            ));
                        }
                        if let Some(error) = run.get("error").and_then(Value::as_str) {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
                        let run_project_id = run
                            .get("projectId")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let can_preview_hyperframes = run.get("status").and_then(Value::as_str)
                            == Some("completed")
                            && run.get("scriptId").and_then(Value::as_str)
                                == Some("hyperframes.render");
                        if can_preview_hyperframes {
                            if let Some(artifact) = self
                                .hyperframes_mp4_artifact_for_run(run_project_id, run_id)
                            {
                                if ui
                                    .button("Prévisualiser le MP4 dans le panneau de droite")
                                    .clicked()
                                {
                                    self.start_artifact_job(&artifact, ArtifactAction::Video);
                                }
                            } else {
                                ui.small("Le MP4 de cette exécution n’est pas encore chargé dans les résultats Desktop.");
                            }
                        }
                        if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                            ui.label("Journal de cette exécution");
                            egui::ScrollArea::vertical()
                                .id_salt("agent-script-run-logs")
                                .max_height(190.0)
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    for (index, entry) in logs.iter().rev().take(80).rev().enumerate() {
                                        let message = entry.get("message")
                                            .and_then(Value::as_str).unwrap_or("");
                                        ui.push_id(("agent-script-log-row", index), |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(egui::RichText::new(message).monospace());
                                                if !message.is_empty() && ui.small_button("Copier le message").clicked() {
                                                    ui.ctx().copy_text(message.to_owned());
                                                }
                                            });
                                            ui.separator();
                                        });
                                    }
                                });
                        }
                    }

                    if !self.scripts.history.is_empty() {
                        let history_query = self.scripts.search.trim().to_lowercase();
                        let matching_history: Vec<Value> = self.scripts.history.iter()
                            .filter(|run| ["createdAt", "status", "scriptId", "runId"]
                                .iter().filter_map(|key| run.get(*key).and_then(Value::as_str))
                                .any(|value| history_query.is_empty()
                                    || value.to_lowercase().contains(&history_query)))
                            .cloned().collect();
                        egui::CollapsingHeader::new(format!(
                            "Historique · {} exécution(s)", matching_history.len()
                        )).id_salt("agent-script-history-header").default_open(false).show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("agent-script-history-list")
                                .max_height(180.0)
                                .show(ui, |ui| {
                                    for run in &matching_history {
                                        let run_id = run.get("runId").and_then(Value::as_str)
                                            .unwrap_or_default();
                                        let date = run.get("createdAt").and_then(Value::as_str)
                                            .unwrap_or("date inconnue");
                                        let status = run.get("status").and_then(Value::as_str)
                                            .unwrap_or("inconnu");
                                        let script_id = run.get("scriptId").and_then(Value::as_str)
                                            .unwrap_or("action inconnue");
                                        ui.push_id(("agent-script-history-row", run_id), |ui| {
                                            if ui.selectable_label(
                                                self.scripts.run.as_ref()
                                                    .and_then(|current| current.get("runId"))
                                                    .and_then(Value::as_str) == Some(run_id),
                                                format!("{date} · {status} · {script_id}"),
                                            ).clicked() {
                                                self.scripts.run = Some(run.clone());
                                            }
                                        });
                                    }
                                });
                            if ui.button("Actualiser l’historique").clicked() {
                                self.send_script_request("scripts.history", "runs", json!({
                                    "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }
                                }));
                            }
                        });
                    }
                    if let Some(error) = &self.shell.error {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                    if let Some(notice) = &self.shell.notice {
                        ui.colored_label(crate::ui_theme::success(ui), notice);
                    }
                });
                },
            );
        });
    }

    pub(super) fn render_module_action_form(&mut self, ui: &mut egui::Ui, module_id: &str) {
        let mut available = crate::tool_catalog::available_script_ids(module_id).to_vec();
        if module_id == "voice" && !self.voice_tts_generation_allowed() {
            available.retain(|script_id| *script_id != "audio.tts-generate");
        }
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
        let voice_tts_request_ready =
            self.voice.tts_request_path.is_some() && !self.voice.tts_request_stale;
        if module_id == "voice" && !voice_tts_request_ready && script_id != "audio.voice-polish" {
            ui.small("Les actions TTS attendent une demande native versionnée. Le nettoyage d’un fichier importé reste disponible ci-dessus.");
            return;
        }
        if matches!(
            script_id.as_str(),
            "audio.tts-preflight" | "audio.tts-generate"
        ) && !self.voice.tts_request_sha256.is_empty()
        {
            self.scripts.inputs.insert(
                "requestSha256".to_owned(),
                self.voice.tts_request_sha256.clone(),
            );
        }
        if matches!(
            script_id.as_str(),
            "audio.capcut-sync-preflight" | "audio.capcut-sync-apply"
        ) {
            self.scripts.inputs.insert(
                "requestSha256".to_owned(),
                self.voice.sync_request_sha256.clone(),
            );
            if script_id == "audio.capcut-sync-apply" {
                if let Some(fingerprint) = self
                    .voice
                    .sync_preflight
                    .as_ref()
                    .and_then(|plan| plan.get("fingerprint"))
                    .and_then(Value::as_str)
                {
                    self.scripts
                        .inputs
                        .insert("preflightFingerprint".to_owned(), fingerprint.to_owned());
                }
            }
        }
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
            let locked_request_path = if id == "requestPath" {
                if matches!(
                    script_id.as_str(),
                    "video.dynamic-text-preflight" | "video.dynamic-text-render"
                ) {
                    self.dynamic_text
                        .request_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                } else if matches!(
                    script_id.as_str(),
                    "audio.tts-preflight" | "audio.tts-generate"
                ) {
                    self.voice
                        .tts_request_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                } else if matches!(
                    script_id.as_str(),
                    "audio.capcut-sync-preflight" | "audio.capcut-sync-apply"
                ) {
                    self.voice
                        .sync_request_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                } else if matches!(
                    script_id.as_str(),
                    "capcut.comparison-append-preflight" | "capcut.comparison-append"
                ) {
                    self.workspaces
                        .comparison
                        .artifacts
                        .iter()
                        .find(|artifact| {
                            artifact.name == "manifest.json"
                                && self.workspaces.comparison.loaded_project_id
                                    == self.shell.project_id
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
                }
            } else {
                None
            };
            let locked_voice_polish_path = if script_id == "audio.voice-polish" {
                match id.as_str() {
                    "inputAudio" => Some(self.voice.polish_input_path.clone()),
                    "outputAudio" => Some(self.voice.polish_output_path.clone()),
                    "reportPath" => Some(self.voice.polish_report_path.clone()),
                    _ => None,
                }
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
            } else if let Some(path) = locked_voice_polish_path {
                *value = path.clone();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    ui.monospace(if path.is_empty() {
                        "Choisis d’abord un fichier et une destination dans le panneau Voix."
                            .to_owned()
                    } else {
                        path
                    });
                    if !value.is_empty() && ui.small_button("Copier").clicked() {
                        ui.ctx().copy_text(value.clone());
                    }
                });
                ui.small("Le fichier source, le WAV et le rapport viennent du panneau de nettoyage; les destinations sont protégées contre le remplacement.");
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

        if let Some(outputs) = script.get("outputs").and_then(Value::as_array) {
            ui.label(egui::RichText::new("Sorties annoncées").strong());
            for output in outputs.iter().filter_map(Value::as_str) {
                ui.label(format!("• {output}"));
            }
        }

        let current_inputs = json!(self.scripts.inputs);
        let plan_matches_inputs = self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id.as_str())
                && plan.get("resolved_inputs") == Some(&current_inputs)
        });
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
        let voice_polish_paths_valid =
            script_id != "audio.voice-polish" || self.voice_polish_paths_ready();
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
        let audacity_file_valid = module_id != "audio"
            || (Path::new(&self.audacity.project_path).is_file()
                && Path::new(&self.audacity.project_path)
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("aup3"))
                && Self::audacity_file_title(&self.audacity.project_path)
                    == self.audacity_active_project_title()
                && matches!(self.audacity.app_version.as_str(), "3.7.x" | "4.x"));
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
                    voice_polish_paths_valid
                        && audacity_context_valid
                        && !audacity_status_poll_busy,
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
                && voice_polish_paths_valid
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
        if !voice_polish_paths_valid {
            ui.colored_label(crate::ui_theme::warning(ui), "Choisis une source audio existante et vérifie que le WAV et le rapport proposés sont encore libres avant le précontrôle.");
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
            let mut open_audacity_path: Option<PathBuf> = None;
            let mut save_audacity_file: Option<(PathBuf, String)> = None;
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
                    ui.small("Les chemins sont validés sous les données Desktop. Les fichiers audio s’ouvrent avec l’application Windows associée.");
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
                        let artifact_path = match local_desktop_artifact_path(storage_ref) {
                            Ok(path) => path,
                            Err(error) => {
                                ui.colored_label(
                                    crate::ui_theme::error(ui),
                                    format!("{name} · {error}"),
                                );
                                continue;
                            }
                        };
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
                                if ui.small_button("Ouvrir").clicked() {
                                    open_audacity_path = Some(artifact_path.clone());
                                }
                                if ui.small_button("Enregistrer une copie").clicked() {
                                    save_audacity_file =
                                        Some((artifact_path.clone(), name.to_owned()));
                                }
                                if item
                                    .get("mimeType")
                                    .and_then(Value::as_str)
                                    .is_some_and(|mime| mime.starts_with("audio/"))
                                {
                                    let sha256 = item
                                        .get("sha256")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default();
                                    if ui
                                        .add_enabled(
                                            sha256.len() == 64,
                                            egui::Button::new("Écouter dans Desktop"),
                                        )
                                        .clicked()
                                    {
                                        requested_audacity_audio_preview = Some((
                                            name.to_owned(),
                                            storage_ref.to_owned(),
                                            sha256.to_owned(),
                                        ));
                                    }
                                }
                                if matches!(
                                    artifact_path
                                        .extension()
                                        .and_then(|extension| extension.to_str()),
                                    Some("json" | "srt")
                                ) {
                                    if let Ok(contents) = std::fs::read_to_string(&artifact_path) {
                                        if ui.small_button("Copier le contenu").clicked() {
                                            ui.ctx().copy_text(contents);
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
            if let Some(path) = open_audacity_path {
                match Command::new("explorer.exe").arg(path).spawn() {
                    Ok(_) => self.shell.error = None,
                    Err(error) => {
                        self.shell.error = Some(format!(
                            "Impossible d’ouvrir le résultat Audacity : {error}"
                        ))
                    }
                }
            }
            if let Some((source, name)) = save_audacity_file {
                if let Some(destination) = rfd::FileDialog::new()
                    .set_title("Enregistrer une copie du résultat Audacity")
                    .set_file_name(name)
                    .save_file()
                {
                    match std::fs::copy(source, &destination) {
                        Ok(_) => {
                            self.shell.notice =
                                Some(format!("Copie enregistrée : {}", destination.display()));
                            self.shell.error = None;
                        }
                        Err(error) => {
                            self.shell.error = Some(format!(
                                "Impossible d’enregistrer le résultat Audacity : {error}"
                            ))
                        }
                    }
                }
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
        let voice_tts_request_ready =
            self.voice.tts_request_path.is_some() && !self.voice.tts_request_stale;
        let inline_scripts: Vec<&str> = related_scripts
            .iter()
            .copied()
            .filter(|script_id| !(module_id == "captures" && *script_id == "video.contact-sheets"))
            .filter(|script_id| !(module_id == "speech" && *script_id == "speech.separate-copy"))
            .filter(|script_id| {
                !(module_id == "voice"
                    && !voice_tts_request_ready
                    && *script_id != "audio.voice-polish")
            })
            .filter(|script_id| {
                !(module_id == "voice"
                    && *script_id == "audio.tts-generate"
                    && !self.voice_tts_generation_allowed())
            })
            .filter(|script_id| {
                !(module_id == "voice"
                    && *script_id == "audio.capcut-sync-apply"
                    && self.voice.sync_preflight.is_none())
            })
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
        crate::ui_theme::workspace_panel(ui, |ui| {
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
            let max_columns = if ui.available_width() >= 1100.0 {
                4
            } else if ui.available_width() >= 620.0 {
                2
            } else {
                1
            };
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
                                [column_width, 34.0],
                                egui::Button::new(title)
                                    .selected(selected)
                                    .fill(tile_fill)
                                    .stroke(ui.visuals().widgets.inactive.bg_stroke)
                                    .wrap(),
                            )
                            .clicked();
                        if clicked {
                            if self.shell.module_action_id != *script_id {
                                let saved_voice_sync_inputs = if module_id == "voice"
                                    && script_id.starts_with("audio.capcut-sync-")
                                {
                                    ["requestPath", "requestSha256", "preflightFingerprint"]
                                        .into_iter()
                                        .filter_map(|key| {
                                            self.scripts
                                                .inputs
                                                .get(key)
                                                .cloned()
                                                .map(|value| (key.to_owned(), value))
                                        })
                                        .collect::<Vec<_>>()
                                } else {
                                    Vec::new()
                                };
                                self.scripts.inputs.clear();
                                for (key, value) in saved_voice_sync_inputs {
                                    self.scripts.inputs.insert(key, value);
                                }
                                self.scripts.plan = None;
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
        });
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
        if module_id == "voice" && self.shell.module_action_id == "audio.voice-polish" {
            self.scripts.inputs.insert(
                "inputAudio".to_owned(),
                self.voice.polish_input_path.clone(),
            );
            self.scripts.inputs.insert(
                "outputAudio".to_owned(),
                self.voice.polish_output_path.clone(),
            );
            self.scripts.inputs.insert(
                "reportPath".to_owned(),
                self.voice.polish_report_path.clone(),
            );
            self.scripts
                .inputs
                .entry("voiceSource".to_owned())
                .or_insert_with(|| "recorded".to_owned());
            self.scripts
                .inputs
                .entry("voicePace".to_owned())
                .or_insert_with(|| "normal".to_owned());
            self.scripts
                .inputs
                .entry("hum".to_owned())
                .or_insert_with(|| "auto".to_owned());
            self.scripts
                .inputs
                .entry("declip".to_owned())
                .or_insert_with(|| "off".to_owned());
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
