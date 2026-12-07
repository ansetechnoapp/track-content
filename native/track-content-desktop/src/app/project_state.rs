use super::{
    Database, Duration, Instant, PathBuf, ProjectRegistrySyncUiState, Screen, TrackContentApp,
    TryRecvError, app_state::ProjectCatalogSnapshot, egui,
};
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct ActiveProjectSaveState {
    generation: u64,
    #[allow(clippy::type_complexity)]
    pub(super) active: Option<(u64, String, std::sync::mpsc::Receiver<Result<(), String>>)>,
    pub(super) pending_project_id: Option<String>,
}

#[derive(Default)]
pub(super) struct ProjectImportIoState {
    generation: u64,
    #[allow(clippy::type_complexity)]
    pub(super) active: Option<(
        u64,
        ProjectImportAction,
        std::sync::mpsc::Receiver<Result<ProjectImportOutcome, String>>,
    )>,
}

pub(super) enum ProjectImportAction {
    D1Preview {
        source_path: String,
    },
    D1Apply {
        source_path: String,
        fingerprint: String,
    },
    BrowserPreview {
        source_path: String,
    },
    BrowserApply {
        source_path: String,
        fingerprint: String,
    },
}

pub(super) enum ProjectImportOutcome {
    D1Preview(crate::migration::D1ImportPreview),
    D1Applied(crate::migration::D1ImportReport),
    BrowserPreview(crate::migration::BrowserImportPreview),
    BrowserApplied(crate::migration::BrowserImportReport),
}

fn read_project_catalog() -> Result<ProjectCatalogSnapshot, String> {
    let database = Database::open()?;
    let projects = database.list_projects()?;
    let archived_projects = database.list_archived_projects()?;
    let registry_projects = database.list_project_registry(false)?;
    let archived_registry_projects = database.list_project_registry(true)?;
    let cached = registry_projects
        .iter()
        .chain(archived_registry_projects.iter())
        .cloned()
        .collect::<Vec<_>>();
    let (rows, registry_refresh_error) =
        match crate::project_registry_sync::read_canonical_projects_for_display(&cached) {
            Ok((canonical, None)) => (canonical, None),
            Ok((canonical, Some(error))) => {
                let mut rows = cached.clone();
                for project in canonical {
                    if let Some(existing) = rows
                        .iter_mut()
                        .find(|row| row.folder_id == project.folder_id)
                    {
                        *existing = project;
                    } else if rows
                        .iter()
                        .all(|row| row.project_id != project.project_id)
                    {
                        rows.push(project);
                    }
                }
                (rows, Some(error))
            }
            Err(error) => (cached, Some(error)),
        };
    let (archived_registry_projects, registry_projects) =
        rows.into_iter().partition(|row| row.archived);
    Ok(ProjectCatalogSnapshot {
        projects,
        archived_projects,
        registry_projects,
        archived_registry_projects,
        registry_refresh_error,
    })
}

fn project_catalog_result_is_current(result_generation: u64, current_generation: u64) -> bool {
    result_generation == current_generation
}

fn project_catalog_retry_due(
    retry_at: Option<Instant>,
    now: Instant,
    refresh_active: bool,
) -> bool {
    !refresh_active && retry_at.is_some_and(|retry_at| now >= retry_at)
}

fn capcut_link_notice_label(link_status: Option<&str>, draft_id: &str) -> &'static str {
    match link_status {
        Some("verified") => "vérifiée",
        Some("blocked") => "bloquée",
        Some("missing") => "absente",
        Some("archived_unavailable") => "indisponible",
        Some("unverified") | None if !draft_id.is_empty() => "non vérifiée",
        Some("unverified") | None => "absente",
        Some(_) => "bloquée",
    }
}

impl TrackContentApp {
    pub(super) fn refresh_projects(&mut self) {
        self.project_catalog.registry_generation =
            self.project_catalog.registry_generation.wrapping_add(1);
        self.project_catalog.registry_refresh_error = None;
        self.project_catalog.registry_refresh_retry_at = None;
        if self.project_catalog.registry_refresh_rx.is_some() {
            self.project_catalog.registry_refresh_requested = true;
        } else {
            self.start_project_catalog_refresh();
        }
    }

    fn apply_project_catalog_snapshot(&mut self, snapshot: ProjectCatalogSnapshot) {
        self.project_catalog.projects = snapshot.projects;
        self.project_catalog.archived_projects = snapshot.archived_projects;
        self.project_catalog.registry_projects = snapshot.registry_projects;
        self.project_catalog.archived_registry_projects = snapshot.archived_registry_projects;
        if let Some(error) = snapshot.registry_refresh_error {
            self.fail_project_catalog_refresh(error);
            return;
        }
        self.project_catalog.registry_refresh_error = None;
        self.project_catalog.registry_refresh_retry_at = None;
        if !self.shell.project_id.is_empty()
            && let Some(project) = self
                .project_catalog
                .registry_projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id && !project.archived)
        {
            self.shell.project_title = project.title.clone();
            self.shell.draft_id = project.draft_id.clone().unwrap_or_default();
        }
        self.finish_registry_sync_receipt();
    }

    fn finish_registry_sync_receipt(&mut self) {
        let Some(receipt) = self.project_catalog.registry_sync_receipt.take() else {
            return;
        };
        let projected_count = self.project_catalog.registry_projects.len()
            + self.project_catalog.archived_registry_projects.len();
        let expected_count = receipt
            .get("project_count")
            .and_then(Value::as_u64)
            .unwrap_or_default() as usize;
        if projected_count != expected_count {
            self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
            self.project_catalog.registry_sync_status = format!(
                "Échec de la relecture : {projected_count}/{expected_count} projets visibles; nouvelle tentative automatique dans 30 s."
            );
            self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(30);
            return;
        }

        self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Succeeded;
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
        self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(60);
    }

    fn fail_project_catalog_refresh(&mut self, error: String) {
        self.project_catalog.registry_refresh_error = Some(error.clone());
        self.project_catalog.registry_refresh_retry_at =
            Some(Instant::now() + Duration::from_secs(30));
        if self.project_catalog.registry_sync_receipt.take().is_some() {
            self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
            self.project_catalog.registry_sync_status = format!(
                "Synchronisation terminée, mais la relecture du registre projet a échoué : {error}. Nouvelle tentative automatique dans 30 s."
            );
            self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(30);
        }
    }

    fn poll_project_catalog_refresh(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.project_catalog.registry_refresh_rx.take() else {
            if self.project_catalog.registry_refresh_requested {
                self.project_catalog.registry_refresh_requested = false;
                self.start_project_catalog_refresh();
            }
            return;
        };
        match receiver.try_recv() {
            Ok((generation, result)) => {
                if project_catalog_result_is_current(
                    generation,
                    self.project_catalog.registry_generation,
                ) {
                    match result {
                        Ok(snapshot) => self.apply_project_catalog_snapshot(snapshot),
                        Err(error) => self.fail_project_catalog_refresh(error),
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.project_catalog.registry_refresh_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                self.fail_project_catalog_refresh(
                    "Le rafraîchissement du registre projet s’est arrêté sans résultat.".to_owned(),
                );
            }
        }
        if self.project_catalog.registry_refresh_requested {
            self.project_catalog.registry_refresh_requested = false;
            self.start_project_catalog_refresh();
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn start_project_catalog_refresh(&mut self) {
        if self.project_catalog.registry_refresh_rx.is_some() {
            return;
        }
        let generation = self.project_catalog.registry_generation;
        let worker_ctx = self.project_catalog.registry_refresh_context.clone();
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("project-registry-refresh".to_owned())
            .spawn(move || {
                let _ = sender.send((generation, read_project_catalog()));
                if let Some(ctx) = worker_ctx {
                    ctx.request_repaint();
                }
            });
        match worker {
            Ok(_handle) => self.project_catalog.registry_refresh_rx = Some(receiver),
            Err(error) => {
                self.fail_project_catalog_refresh(format!(
                    "Impossible de démarrer le rafraîchissement du registre projet : {error}"
                ));
            }
        }
    }

    fn start_active_project_setting_save(&mut self, project_id: String) {
        let active_project_id = self
            .project_catalog
            .active_project_save
            .active
            .as_ref()
            .map(|(_, active_project_id, _)| active_project_id.clone());
        if let Some(active_project_id) = active_project_id {
            if active_project_id == project_id {
                self.project_catalog.active_project_save.pending_project_id = None;
            } else {
                self.project_catalog.active_project_save.pending_project_id = Some(project_id);
            }
            return;
        }

        self.project_catalog.active_project_save.generation = self
            .project_catalog
            .active_project_save
            .generation
            .wrapping_add(1);
        let generation = self.project_catalog.active_project_save.generation;
        let (sender, receiver) = std::sync::mpsc::channel();
        self.project_catalog.active_project_save.active =
            Some((generation, project_id.clone(), receiver));
        let worker = std::thread::Builder::new()
            .name("project-active-setting-save".to_owned())
            .spawn(move || {
                let result = Database::open().and_then(|mut database| {
                    database.set_setting_text("active_project_id", &project_id)
                });
                let _ = sender.send(result);
            });
        if let Err(error) = worker {
            self.project_catalog.active_project_save.active = None;
            self.shell.error = Some(format!(
                "Le projet reste actif dans cette session, mais le worker d’enregistrement de son identité n’a pas pu démarrer : {error}. Réactive le projet pour réessayer."
            ));
        }
    }

    fn poll_active_project_setting_save(&mut self, ctx: &egui::Context) {
        let Some((generation, project_id, receiver)) =
            self.project_catalog.active_project_save.active.take()
        else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => {
                let is_current = generation == self.project_catalog.active_project_save.generation;
                let pending = self
                    .project_catalog
                    .active_project_save
                    .pending_project_id
                    .take();
                if is_current && project_id == self.shell.project_id && pending.is_none() {
                    match result {
                        Ok(()) => {
                            if self.shell.error.as_deref().is_some_and(|error| {
                                error.starts_with("Le projet reste actif dans cette session, mais")
                            }) {
                                self.shell.error = None;
                            }
                        }
                        Err(error) => {
                            self.shell.error = Some(format!(
                                "Le projet « {} » reste actif dans cette session, mais son identité n’a pas pu être enregistrée pour le prochain démarrage : {error}. Réactive le projet pour réessayer.",
                                self.shell.project_title
                            ));
                        }
                    }
                }
                if let Some(pending_project_id) = pending
                    && pending_project_id == self.shell.project_id
                {
                    self.start_active_project_setting_save(pending_project_id);
                }
            }
            Err(TryRecvError::Empty) => {
                self.project_catalog.active_project_save.active =
                    Some((generation, project_id, receiver));
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                let pending = self
                    .project_catalog
                    .active_project_save
                    .pending_project_id
                    .take();
                if generation == self.project_catalog.active_project_save.generation
                    && project_id == self.shell.project_id
                    && pending.is_none()
                {
                    self.shell.error = Some(format!(
                        "Le projet « {} » reste actif dans cette session, mais le worker s’est arrêté sans confirmer l’enregistrement de son identité. Réactive le projet pour réessayer.",
                        self.shell.project_title
                    ));
                }
                if let Some(pending_project_id) = pending
                    && pending_project_id == self.shell.project_id
                {
                    self.start_active_project_setting_save(pending_project_id);
                }
            }
        }
    }

    fn start_project_import<F>(
        &mut self,
        action: ProjectImportAction,
        operation_label: &'static str,
        pending_notice: &'static str,
        work: F,
    ) where
        F: FnOnce() -> Result<ProjectImportOutcome, String> + Send + 'static,
    {
        if self.project_catalog.active_project_save.active.is_some()
            || self
                .project_catalog
                .active_project_save
                .pending_project_id
                .is_some()
        {
            self.shell.error = Some(
                "L’enregistrement du projet actif est en cours; attends son résultat avant de lancer un import."
                    .to_owned(),
            );
            return;
        }
        if self.project_catalog.import_io.active.is_some() {
            self.shell.error = Some(
                "Un import ou précontrôle de projet est déjà en cours; attends son résultat avant d’en lancer un autre."
                    .to_owned(),
            );
            return;
        }
        self.project_catalog.import_io.generation =
            self.project_catalog.import_io.generation.wrapping_add(1);
        let generation = self.project_catalog.import_io.generation;
        let (sender, receiver) = std::sync::mpsc::channel();
        self.project_catalog.import_io.active = Some((generation, action, receiver));
        self.shell.error = None;
        self.shell.notice = Some(pending_notice.to_owned());
        let spawned = std::thread::Builder::new()
            .name(operation_label.to_owned())
            .spawn(move || {
                let _ = sender.send(work());
            });
        if let Err(error) = spawned {
            self.project_catalog.import_io.active = None;
            self.shell.notice = None;
            self.shell.error = Some(format!(
                "Impossible de démarrer {operation_label} : {error}"
            ));
        }
    }

    fn poll_project_import_io(&mut self, ctx: &egui::Context) {
        let Some((generation, action, receiver)) = self.project_catalog.import_io.active.take()
        else {
            return;
        };
        let operation_label = match &action {
            ProjectImportAction::D1Preview { .. } => "project-d1-import-preview",
            ProjectImportAction::D1Apply { .. } => "project-d1-import-apply",
            ProjectImportAction::BrowserPreview { .. } => "project-browser-import-preview",
            ProjectImportAction::BrowserApply { .. } => "project-browser-import-apply",
        };
        match receiver.try_recv() {
            Ok(result) => {
                if generation != self.project_catalog.import_io.generation {
                    return;
                }
                let source_path = match &action {
                    ProjectImportAction::D1Preview { source_path }
                    | ProjectImportAction::D1Apply { source_path, .. }
                    | ProjectImportAction::BrowserPreview { source_path }
                    | ProjectImportAction::BrowserApply { source_path, .. } => source_path,
                };
                match result {
                    Ok(ProjectImportOutcome::D1Preview(preview)) => {
                        let is_current = self.project_catalog.d1_source_path.trim()
                            == match &action {
                                ProjectImportAction::D1Preview { source_path } => {
                                    source_path.as_str()
                                }
                                _ => "",
                            };
                        if is_current {
                            self.shell.notice = Some(format!(
                                "Aperçu prêt : {} projets, {} nouveaux, {} divergences, {} liaisons CapCut bloquées.",
                                preview.project_count,
                                preview.new_projects,
                                preview.local_conflicts,
                                preview.blocked_links
                            ));
                            self.project_catalog.d1_preview = Some(preview);
                        } else {
                            self.shell.notice = Some(
                                "L’aperçu D1 a été calculé pour un ancien chemin; sélectionne de nouveau Prévisualiser pour le chemin affiché."
                                    .to_owned(),
                            );
                        }
                    }
                    Ok(ProjectImportOutcome::D1Applied(report)) => {
                        self.shell.notice = Some(format!(
                            "Décision d’import enregistrée depuis {} : {} projets, {} révisions, {} liaisons.",
                            source_path,
                            report.projects_imported,
                            report.revisions_added,
                            report.links_added
                        ));
                        self.project_catalog.d1_report = Some(report);
                        let preview_matches_action = matches!(
                            &action,
                            ProjectImportAction::D1Apply { fingerprint, .. }
                                if self.project_catalog.d1_preview.as_ref().is_some_and(|preview| {
                                    preview.source_fingerprint.as_str() == fingerprint.as_str()
                                })
                        );
                        if preview_matches_action {
                            self.project_catalog.d1_preview = None;
                        }
                        self.refresh_projects();
                    }
                    Ok(ProjectImportOutcome::BrowserPreview(preview)) => {
                        let is_current = self.project_catalog.browser_export_path.trim()
                            == match &action {
                                ProjectImportAction::BrowserPreview { source_path } => {
                                    source_path.as_str()
                                }
                                _ => "",
                            };
                        if is_current {
                            self.shell.notice = Some(format!(
                                "Export prêt à examiner : {} clés localStorage, {} enregistrements IndexedDB, {} versions projet.",
                                preview.local_storage_key_count,
                                preview.indexed_record_count,
                                preview.project_versions_found
                            ));
                            self.project_catalog.browser_preview = Some(preview);
                        } else {
                            self.shell.notice = Some(
                                "L’aperçu navigateur a été calculé pour un ancien chemin; sélectionne de nouveau Prévisualiser pour le chemin affiché."
                                    .to_owned(),
                            );
                        }
                    }
                    Ok(ProjectImportOutcome::BrowserApplied(report)) => {
                        self.shell.notice = Some(format!(
                            "Archive navigateur {} conservée dans Desktop : {} entrées, {} exécutions intégrées, {} rejouées sans doublon, {} versions conservées en conflit, {} exécutions à vérifier, {} fichiers médias.",
                            source_path,
                            report.storage_entries_imported,
                            report.tool_runs_imported,
                            report.tool_runs_replayed,
                            report.tool_run_conflicts_preserved,
                            report.blocked_tool_runs,
                            report.binary_files_imported
                        ));
                        self.project_catalog.browser_report = Some(report);
                        let preview_matches_action = matches!(
                            &action,
                            ProjectImportAction::BrowserApply { fingerprint, .. }
                                if self.project_catalog.browser_preview.as_ref().is_some_and(|preview| {
                                    preview.source_fingerprint.as_str() == fingerprint.as_str()
                                })
                        );
                        if preview_matches_action {
                            self.project_catalog.browser_preview = None;
                        }
                        self.refresh_projects();
                    }
                    Err(error) => {
                        self.shell.notice = None;
                        self.shell.error = Some(format!(
                            "{operation_label} a échoué pour {source_path} : {error}"
                        ));
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.project_catalog.import_io.active = Some((generation, action, receiver));
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.shell.notice = None;
                self.shell.error = Some(format!(
                    "{operation_label} pour {} s’est interrompu sans transmettre de résultat.",
                    match &action {
                        ProjectImportAction::D1Preview { source_path }
                        | ProjectImportAction::D1Apply { source_path, .. }
                        | ProjectImportAction::BrowserPreview { source_path }
                        | ProjectImportAction::BrowserApply { source_path, .. } => source_path,
                    }
                ));
            }
        }
    }

    pub(super) fn tick_project_registry_sync(&mut self, ctx: &egui::Context) {
        self.project_catalog.registry_refresh_context = Some(ctx.clone());
        self.poll_active_project_setting_save(ctx);
        self.poll_project_import_io(ctx);
        self.poll_project_catalog_refresh(ctx);
        let retry_at = self.project_catalog.registry_refresh_retry_at;
        let refresh_active = self.project_catalog.registry_refresh_rx.is_some();
        if project_catalog_retry_due(retry_at, Instant::now(), refresh_active) {
            self.project_catalog.registry_refresh_retry_at = None;
            self.refresh_projects();
        } else if !refresh_active && let Some(retry_at) = retry_at {
            ctx.request_repaint_after(
                retry_at
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_secs(5)),
            );
        }
        if let Some(receiver) = self.project_catalog.creation_rx.take() {
            match receiver.try_recv() {
                Ok(Ok(receipt)) => {
                    if receipt.get("mode").is_some() {
                        self.project_catalog.creation_preview = Some(receipt);
                    } else {
                        let title = receipt["title"].as_str().unwrap_or_default().to_owned();
                        let project_id = receipt["projectId"].as_str().unwrap_or_default().to_owned();
                        let draft_id = receipt["draftId"].as_str().unwrap_or_default().to_owned();
                        let recipe = self.project_catalog.creation_recipe;
                        let aspect_ratio = self.project_catalog.creation_format;
                        self.close_project_creation();
                        self.refresh_projects();
                        self.project_catalog.next_registry_sync = Instant::now();
                        if let Some(index) = recipe.filter(|index| *index < self.shell.recipes.len())
                        {
                            self.shell.selected_recipe = index;
                            self.shell.current_plan = None;
                            self.shell.production_stage = 0;
                            self.shell.input_values.clear();
                        }
                        if !project_id.is_empty() {
                            super::editing_studio_composition_ui::format_controls::seed_creation_format(
                                ctx,
                                &project_id,
                                aspect_ratio,
                            );
                            if let Err(error) =
                                self.try_activate_project_identity(&project_id, &title, &draft_id)
                            {
                                self.shell.error = Some(error);
                            } else {
                                self.navigate_to_primary(Screen::EditingStudio);
                            }
                        } else {
                            self.shell.notice = Some(format!(
                                "Projet « {title} » prêt dans le registre commun et Desktop."
                            ));
                        }
                    }
                }
                Ok(Err(error)) => self.shell.error = Some(error),
                Err(TryRecvError::Empty) => { self.project_catalog.creation_rx = Some(receiver); ctx.request_repaint_after(Duration::from_millis(250)); }
                Err(TryRecvError::Disconnected) => self.shell.error = Some("Le gestionnaire de création n’a pas retourné de reçu; reprendre le même titre.".to_owned()),
            }
        }
        if self.project_catalog.registry_sync_receipt.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        if self.project_catalog.registry_sync_starting {
            ctx.request_repaint_after(Duration::from_millis(400));
            return;
        }
        if let Some(run_id) = self.project_catalog.registry_sync_run_id.clone() {
            if Instant::now() >= self.project_catalog.next_registry_sync {
                self.send_script_request(
                    "project.registry-sync.status",
                    "status",
                    json!({"project_id":"desktop-global","run_id":run_id}),
                );
                self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(2);
            }
            ctx.request_repaint_after(Duration::from_millis(400));
            return;
        }
        if Instant::now() < self.project_catalog.next_registry_sync {
            return;
        }
        // Keep the last committed identity projection visible while live sources are
        // unavailable. The status below continues to say whether that cache was
        // verified during this session.
        self.start_project_catalog_refresh();
        if self.scripts.bridge.is_none() {
            self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Failed;
            self.project_catalog.registry_sync_status =
                "Synchronisation indisponible : moteur d’agents absent.".to_owned();
            self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(30);
            return;
        }
        self.project_catalog.registry_sync_starting = true;
        self.project_catalog.registry_sync_state = ProjectRegistrySyncUiState::Running;
        self.project_catalog.registry_sync_status =
            "Précontrôle et synchronisation automatiques en cours…".to_owned();
        self.project_catalog.next_registry_sync = Instant::now() + Duration::from_secs(5);
        self.send_script_request(
            "project.registry-sync.run",
            "run",
            json!({"script_id":"project.registry-sync"}),
        );
        ctx.request_repaint_after(Duration::from_millis(400));
    }

    pub(super) fn activate_project_identity(&mut self, id: &str, title: &str, draft: &str) {
        if let Err(error) = self.try_activate_project_identity(id, title, draft) {
            self.shell.error = Some(error);
        }
    }

    pub(super) fn try_activate_project_identity(
        &mut self,
        id: &str,
        title: &str,
        draft: &str,
    ) -> Result<(), String> {
        if self.workspaces.sites_workspace.media_import_busy() {
            return Err(
                "Le projet cible reste figé jusqu’à la fin de l’import et de sa vérification."
                    .to_owned(),
            );
        }
        if self.project_catalog.import_io.active.is_some() {
            return Err(
                "Un import de projets est en cours; attends sa fin avant de changer de projet."
                    .to_owned(),
            );
        }
        let project_id = id.to_owned();
        let draft_id = draft.to_owned();
        let studio_needs_project_change = self.workspaces.editing_studio.project_id != project_id;
        if studio_needs_project_change {
            self.workspaces
                .editing_studio
                .prepare_project_change(&project_id)?;
        }

        self.shell.project_id = project_id.clone();
        self.shell.draft_id = draft_id;
        self.shell.project_title = title.to_owned();
        if self
            .shell
            .current_plan
            .as_ref()
            .is_some_and(|plan| plan.project_id.as_deref() != Some(self.shell.project_id.as_str()))
        {
            self.shell.current_plan = None;
        }
        self.shell.home_latest_plan = None;
        self.shell.home_snapshot_project_id.clear();
        let link_status = self
            .project_catalog
            .registry_projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| project.link_status.as_str());
        let link_label = capcut_link_notice_label(link_status, &self.shell.draft_id);
        self.shell.notice = Some(format!(
            "Projet actif : {} · liaison CapCut {}.",
            title, link_label
        ));
        self.shell.error = None;
        if studio_needs_project_change {
            self.workspaces
                .editing_studio
                .commit_project_change(&project_id);
        }
        self.workspaces
            .sites_workspace
            .project_destination_selected(&project_id);
        self.start_active_project_setting_save(project_id);
        Ok(())
    }

    pub(super) fn preview_d1_import(&mut self) {
        self.shell.error = None;
        self.project_catalog.d1_report = None;
        if self.project_catalog.d1_source_path.trim().is_empty() {
            self.shell.error = Some("Choisis le fichier de la base D1 locale.".to_owned());
            self.project_catalog.d1_preview = None;
            return;
        }
        let source_path = self.project_catalog.d1_source_path.trim().to_owned();
        let worker_path = PathBuf::from(&source_path);
        self.start_project_import(
            ProjectImportAction::D1Preview {
                source_path: source_path.clone(),
            },
            "project-d1-import-preview",
            "Lecture de la base D1 et calcul de l’aperçu…",
            move || {
                Database::open()
                    .and_then(|database| database.preview_d1_import(&worker_path))
                    .map(ProjectImportOutcome::D1Preview)
            },
        );
    }

    pub(super) fn apply_d1_import(&mut self) {
        let Some(preview) = self.project_catalog.d1_preview.clone() else {
            return;
        };
        self.shell.error = None;
        let source_path = self.project_catalog.d1_source_path.trim().to_owned();
        let worker_path = PathBuf::from(&source_path);
        let fingerprint = preview.source_fingerprint.clone();
        self.start_project_import(
            ProjectImportAction::D1Apply {
                source_path,
                fingerprint: fingerprint.clone(),
            },
            "project-d1-import-apply",
            "Vérification de l’empreinte et import de la base D1…",
            move || {
                Database::open()
                    .and_then(|mut database| database.apply_d1_import(&worker_path, &fingerprint))
                    .map(ProjectImportOutcome::D1Applied)
            },
        );
    }

    pub(super) fn preview_browser_import(&mut self) {
        self.shell.error = None;
        self.project_catalog.browser_report = None;
        if self.project_catalog.browser_export_path.trim().is_empty() {
            self.shell.error = Some("Choisis le JSON exporté depuis l’ancien /tools.".to_owned());
            self.project_catalog.browser_preview = None;
            return;
        }
        let source_path = self.project_catalog.browser_export_path.trim().to_owned();
        let worker_path = PathBuf::from(&source_path);
        self.start_project_import(
            ProjectImportAction::BrowserPreview {
                source_path: source_path.clone(),
            },
            "project-browser-import-preview",
            "Lecture de l’archive navigateur et calcul de l’aperçu…",
            move || {
                Database::open()
                    .and_then(|database| database.preview_browser_import(&worker_path))
                    .map(ProjectImportOutcome::BrowserPreview)
            },
        );
    }

    pub(super) fn apply_browser_import(&mut self) {
        let Some(preview) = self.project_catalog.browser_preview.clone() else {
            return;
        };
        self.shell.error = None;
        let source_path = self.project_catalog.browser_export_path.trim().to_owned();
        let worker_path = PathBuf::from(&source_path);
        let fingerprint = preview.source_fingerprint.clone();
        self.start_project_import(
            ProjectImportAction::BrowserApply {
                source_path,
                fingerprint: fingerprint.clone(),
            },
            "project-browser-import-apply",
            "Vérification de l’empreinte et import de l’archive navigateur…",
            move || {
                Database::open()
                    .and_then(|mut database| {
                        database.apply_browser_import(&worker_path, &fingerprint)
                    })
                    .map(ProjectImportOutcome::BrowserApplied)
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        capcut_link_notice_label, project_catalog_result_is_current, project_catalog_retry_due,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn project_catalog_ignores_results_from_older_refresh_generations() {
        assert!(project_catalog_result_is_current(8, 8));
        assert!(!project_catalog_result_is_current(7, 8));
    }

    #[test]
    fn project_catalog_retry_waits_for_deadline_and_idle_worker() {
        let now = Instant::now();
        let retry_at = Some(now + Duration::from_secs(30));
        assert!(!project_catalog_retry_due(retry_at, now, false));
        assert!(!project_catalog_retry_due(
            retry_at,
            now + Duration::from_secs(30),
            true
        ));
        assert!(project_catalog_retry_due(
            retry_at,
            now + Duration::from_secs(30),
            false
        ));
    }

    #[test]
    fn project_activation_notice_does_not_promote_an_unverified_draft_to_verified() {
        assert_eq!(
            capcut_link_notice_label(Some("unverified"), "draft-1"),
            "non vérifiée"
        );
        assert_eq!(
            capcut_link_notice_label(None, "draft-1"),
            "non vérifiée"
        );
        assert_eq!(
            capcut_link_notice_label(Some("verified"), "draft-1"),
            "vérifiée"
        );
        assert_eq!(capcut_link_notice_label(None, ""), "absente");
    }
}
