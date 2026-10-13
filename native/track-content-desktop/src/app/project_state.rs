use super::{
    Database, Duration, Instant, NativeProjectSummary, PathBuf, ProjectRegistrySyncUiState,
    TrackContentApp, TryRecvError, egui,
};
use serde_json::json;

impl TrackContentApp {
    pub(super) fn refresh_projects(&mut self) {
        match Database::open().and_then(|database| {
            Ok((
                database.list_projects()?,
                database.list_archived_projects()?,
                database.list_project_registry(false)?,
                database.list_project_registry(true)?,
            ))
        }) {
            Ok((active, archived, registry, archived_registry)) => {
                self.project_catalog.projects = active;
                self.project_catalog.archived_projects = archived;
                self.project_catalog.registry_projects = registry;
                self.project_catalog.archived_registry_projects = archived_registry;
                self.shell.error = None;
            }
            Err(error) => {
                self.project_catalog.registry_projects.clear();
                self.project_catalog.archived_registry_projects.clear();
                self.shell.error = Some(error);
            }
        }
        let cached = self
            .project_catalog
            .registry_projects
            .iter()
            .chain(self.project_catalog.archived_registry_projects.iter())
            .cloned()
            .collect::<Vec<_>>();
        match crate::project_registry_sync::read_canonical_projects(&cached) {
            Ok(rows) => {
                (
                    self.project_catalog.archived_registry_projects,
                    self.project_catalog.registry_projects,
                ) = rows.into_iter().partition(|row| row.archived);
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn tick_project_registry_sync(&mut self, ctx: &egui::Context) {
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
        self.refresh_projects();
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
        if self.workspaces.sites_workspace.media_import_busy() {
            self.shell.error = Some(
                "Le projet cible reste figé jusqu’à la fin de l’import et de sa vérification."
                    .to_owned(),
            );
            return;
        }
        let project_id = project.project_id.clone();
        let draft_id = project.draft_id.clone().unwrap_or_default();
        match Database::open()
            .and_then(|mut database| database.set_setting_text("active_project_id", &project_id))
        {
            Ok(()) => {
                self.shell.project_id = project_id;
                self.shell.draft_id = draft_id;
                self.shell.project_title = project.title.clone();
                if self.shell.current_plan.as_ref().is_some_and(|plan| {
                    plan.project_id.as_deref() != Some(self.shell.project_id.as_str())
                }) {
                    self.shell.current_plan = None;
                }
                self.shell.home_latest_plan = None;
                self.shell.home_snapshot_project_id.clear();
                self.shell.notice = Some(format!(
                    "Projet actif : {} · liaison CapCut {}.",
                    project.title,
                    if self.shell.draft_id.is_empty() {
                        "absente"
                    } else {
                        "vérifiée"
                    }
                ));
                self.shell.error = None;
            }
            Err(error) => self.shell.error = Some(error),
        }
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
