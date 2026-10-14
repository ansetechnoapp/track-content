use super::{
    Database, Duration, Instant, NativeProjectSummary, PathBuf, ProjectRegistrySyncUiState,
    TrackContentApp, TryRecvError, app_state::ProjectCatalogSnapshot, egui,
};
use serde_json::{Value, json};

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
    let rows = crate::project_registry_sync::read_canonical_projects(&cached)?;
    let (archived_registry_projects, registry_projects) =
        rows.into_iter().partition(|row| row.archived);
    Ok(ProjectCatalogSnapshot {
        projects,
        archived_projects,
        registry_projects,
        archived_registry_projects,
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
        self.project_catalog.registry_refresh_error = None;
        self.project_catalog.registry_refresh_retry_at = None;
        if !self.shell.project_id.is_empty()
            && let Some(project) = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id)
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

    pub(super) fn tick_project_registry_sync(&mut self, ctx: &egui::Context) {
        self.project_catalog.registry_refresh_context = Some(ctx.clone());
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
                        self.shell.notice = Some(format!("Projet « {} » prêt dans le registre commun et Desktop.", receipt["title"].as_str().unwrap_or_default()));
                        self.project_catalog.creation_open = false;
                        self.project_catalog.creation_preview = None;
                        self.refresh_projects();
                        self.project_catalog.next_registry_sync = Instant::now();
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

    pub(super) fn activate_project(&mut self, project: &NativeProjectSummary) {
        self.activate_project_identity(
            &project.project_id,
            &project.title,
            project.draft_id.as_deref().unwrap_or_default(),
        );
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
        let project_id = id.to_owned();
        let draft_id = draft.to_owned();
        let studio_needs_project_change = self.workspaces.editing_studio.project_id != project_id;
        if studio_needs_project_change {
            self.workspaces
                .editing_studio
                .prepare_project_change(&project_id)?;
        }
        Database::open()
            .and_then(|mut database| database.set_setting_text("active_project_id", &project_id))?;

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
        self.shell.notice = Some(format!(
            "Projet actif : {} · liaison CapCut {}.",
            title,
            if self.shell.draft_id.is_empty() {
                "absente"
            } else {
                "vérifiée"
            }
        ));
        self.shell.error = None;
        if studio_needs_project_change {
            self.workspaces
                .editing_studio
                .commit_project_change(&project_id);
        }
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
        let source_path = PathBuf::from(self.project_catalog.d1_source_path.trim());
        match Database::open().and_then(|database| database.preview_d1_import(&source_path)) {
            Ok(preview) => {
                self.shell.notice = Some(format!(
                    "Aperçu prêt : {} projets, {} nouveaux, {} divergences, {} liaisons CapCut bloquées.",
                    preview.project_count,
                    preview.new_projects,
                    preview.local_conflicts,
                    preview.blocked_links
                ));
                self.project_catalog.d1_preview = Some(preview);
            }
            Err(error) => {
                self.project_catalog.d1_preview = None;
                self.shell.error = Some(error);
            }
        }
    }

    pub(super) fn apply_d1_import(&mut self) {
        let Some(preview) = self.project_catalog.d1_preview.clone() else {
            return;
        };
        self.shell.error = None;
        let source_path = PathBuf::from(self.project_catalog.d1_source_path.trim());
        match Database::open().and_then(|mut database| {
            database.apply_d1_import(&source_path, &preview.source_fingerprint)
        }) {
            Ok(report) => {
                self.shell.notice = Some(format!(
                    "Décision d’import enregistrée : {} projets, {} révisions, {} liaisons.",
                    report.projects_imported, report.revisions_added, report.links_added
                ));
                self.project_catalog.d1_report = Some(report);
                self.project_catalog.d1_preview = None;
                self.refresh_projects();
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn preview_browser_import(&mut self) {
        self.shell.error = None;
        self.project_catalog.browser_report = None;
        if self.project_catalog.browser_export_path.trim().is_empty() {
            self.shell.error = Some("Choisis le JSON exporté depuis l’ancien /tools.".to_owned());
            self.project_catalog.browser_preview = None;
            return;
        }
        let path = PathBuf::from(self.project_catalog.browser_export_path.trim());
        match Database::open().and_then(|database| database.preview_browser_import(&path)) {
            Ok(preview) => {
                self.shell.notice = Some(format!(
                    "Export prêt à examiner : {} clés localStorage, {} enregistrements IndexedDB, {} versions projet.",
                    preview.local_storage_key_count,
                    preview.indexed_record_count,
                    preview.project_versions_found
                ));
                self.project_catalog.browser_preview = Some(preview);
            }
            Err(error) => {
                self.project_catalog.browser_preview = None;
                self.shell.error = Some(error);
            }
        }
    }

    pub(super) fn apply_browser_import(&mut self) {
        let Some(preview) = self.project_catalog.browser_preview.clone() else {
            return;
        };
        self.shell.error = None;
        let path = PathBuf::from(self.project_catalog.browser_export_path.trim());
        match Database::open().and_then(|mut database| {
            database.apply_browser_import(&path, &preview.source_fingerprint)
        }) {
            Ok(report) => {
                self.shell.notice = Some(format!(
                    "Archive navigateur conservée dans Desktop : {} entrées, {} exécutions intégrées, {} rejouées sans doublon, {} versions conservées en conflit, {} exécutions à vérifier, {} fichiers médias.",
                    report.storage_entries_imported,
                    report.tool_runs_imported,
                    report.tool_runs_replayed,
                    report.tool_run_conflicts_preserved,
                    report.blocked_tool_runs,
                    report.binary_files_imported
                ));
                self.project_catalog.browser_report = Some(report);
                self.project_catalog.browser_preview = None;
                self.refresh_projects();
            }
            Err(error) => self.shell.error = Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{project_catalog_result_is_current, project_catalog_retry_due};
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
}
