//! Media catalog and media module UI.

use super::{
    ArtifactRecord, Database, OperationRecord, Screen, TrackContentApp, TryRecvError, Value, egui,
    json, local_desktop_artifact_path, media_detail_label, media_filter_combo, mpsc,
    parse_run_timestamp_ms, script_stdout_json,
};
use sha2::{Digest, Sha256};
use std::io::Read;

pub(super) enum MediaLoadMessage {
    CatalogLoaded {
        key: MediaTaskKey,
        result: Result<MediaCatalogSnapshot, String>,
    },
    CatalogSaved {
        key: MediaTaskKey,
        snapshot: Vec<crate::media::ContentMediaRecord>,
        result: Result<i64, String>,
        journal_error: Option<String>,
    },
    CapCutReportImported {
        key: MediaTaskKey,
        draft_id: String,
        base_records: Vec<crate::media::ContentMediaRecord>,
        result: Result<Option<Vec<crate::media::ContentMediaRecord>>, String>,
    },
    JsonCopied {
        key: MediaTaskKey,
        result: Result<String, String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MediaTaskKind {
    CatalogLoad,
    CatalogSave,
    CapCutImport,
    JsonExport,
}

impl MediaTaskKind {
    fn key(self) -> &'static str {
        match self {
            Self::CatalogLoad => "load",
            Self::CatalogSave => "save",
            Self::CapCutImport => "capcut-import",
            Self::JsonExport => "json-export",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CatalogLoad => "chargement du catalogue",
            Self::CatalogSave => "enregistrement du catalogue",
            Self::CapCutImport => "fusion de l’inventaire CapCut",
            Self::JsonExport => "préparation du JSON",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "load" => Some(Self::CatalogLoad),
            "save" => Some(Self::CatalogSave),
            "capcut-import" => Some(Self::CapCutImport),
            "json-export" => Some(Self::JsonExport),
            _ => None,
        }
    }
}

// Jeton gardé dans l’emplacement de tâche Media existant : projet, action et
// génération empêchent un worker tardif d’écraser l’état d’une tâche suivante.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MediaTaskKey {
    project_id: String,
    kind: MediaTaskKind,
    generation: String,
}

impl MediaTaskKey {
    fn new(project_id: String, kind: MediaTaskKind) -> Self {
        Self {
            project_id,
            kind,
            generation: uuid::Uuid::new_v4().simple().to_string(),
        }
    }

    fn state_key(&self) -> String {
        format!(
            "{}\n{}\n{}",
            self.generation,
            self.kind.key(),
            self.project_id
        )
    }

    fn matches_state(&self, state: Option<&str>) -> bool {
        state == Some(self.state_key().as_str())
    }

    fn from_state_key(state: &str) -> Option<Self> {
        let mut parts = state.splitn(3, '\n');
        let generation = parts.next()?.to_owned();
        let kind = MediaTaskKind::parse(parts.next()?)?;
        let project_id = parts.next()?.to_owned();
        if project_id.is_empty() || generation.is_empty() {
            return None;
        }
        Some(Self {
            project_id,
            kind,
            generation,
        })
    }
}

pub(super) struct MediaCatalogSnapshot {
    revision: i64,
    records: Vec<crate::media::ContentMediaRecord>,
    operations: Vec<OperationRecord>,
}

const MEDIA_REVISION_CONFLICT_PREFIX: &str = "Conflit de révision :";

impl TrackContentApp {
    pub(super) fn ensure_media_catalog_loaded(&mut self) {
        if self.shell.project_id.trim().is_empty() {
            if self.media.dirty && !self.media.loaded_project_id.is_empty() {
                self.media.error = Some(format!(
                    "Le catalogue non enregistré appartient à {}; reviens à ce projet pour l’enregistrer ou le recharger.",
                    self.media.loaded_project_id
                ));
                return;
            }
            // Keep the last project's cache available for a later return. It is
            // hidden while no project is selected and must not be relabelled.
            self.media.load_rx = None;
            self.media.loading_project_id = None;
            self.media.load_failed_project_id = None;
            self.media.error =
                Some("Sélectionne un projet natif avant de classifier ses médias.".to_owned());
            self.media.notice = None;
            return;
        }
        let project_id = self.shell.project_id.clone();
        if self.media.dirty
            && !self.media.loaded_project_id.is_empty()
            && self.media.loaded_project_id != project_id
        {
            self.media.error = Some(format!(
                "Le catalogue non enregistré appartient à {}; enregistre-le ou recharge explicitement ce projet avant d’en changer.",
                self.media.loaded_project_id
            ));
            return;
        }
        if self
            .media
            .loading_project_id
            .as_deref()
            .and_then(MediaTaskKey::from_state_key)
            .is_some_and(|task| task.project_id == project_id)
        {
            return;
        }
        if self.media.load_failed_project_id.as_deref() == Some(&project_id) {
            return;
        }
        if self.media.loaded_project_id == project_id {
            if self.media.load_failed_project_id.take().is_some() {
                self.media.error = None;
                self.media.notice = None;
            }
            if self.media.error.as_deref()
                == Some("Sélectionne un projet natif avant de classifier ses médias.")
            {
                self.media.error = None;
            }
            return;
        }

        self.start_media_catalog_load(project_id);
    }

    fn start_media_catalog_load(&mut self, project_id: String) {
        if self.media.dirty
            && !self.media.loaded_project_id.is_empty()
            && self.media.loaded_project_id != project_id
        {
            self.media.error = Some(format!(
                "Le catalogue non enregistré appartient à {}; enregistre-le ou recharge explicitement ce projet avant d’en changer.",
                self.media.loaded_project_id
            ));
            return;
        }
        let key = MediaTaskKey::new(project_id.clone(), MediaTaskKind::CatalogLoad);
        let (sender, receiver) = mpsc::channel();
        self.media.loading_project_id = Some(key.state_key());
        self.media.load_failed_project_id = None;
        self.media.load_rx = Some(receiver);
        self.media.error = None;
        self.media.notice = Some(format!("Chargement du catalogue du projet {project_id}…"));
        let worker_key = key.clone();
        let worker_project_id = project_id.clone();
        let spawned = std::thread::Builder::new()
            .name("track-media-catalog-load".to_owned())
            .spawn(move || {
                let result = Database::open().and_then(|database| {
                    let (revision, content) = database.load_project_revision(&worker_project_id)?;
                    let artifacts: Vec<ArtifactRecord> =
                        database.list_artifacts(&worker_project_id)?;
                    let desktop_assets = database.list_project_media_assets(&worker_project_id)?;
                    let operations = database.list_operations(&worker_project_id)?;
                    let artifact_values = crate::media::artifact_values(&artifacts);
                    let desktop_asset_values = crate::media::media_asset_values(&desktop_assets);
                    let records = crate::media::reconcile_catalog(
                        &content,
                        &artifact_values,
                        &desktop_asset_values,
                        None,
                        &crate::media::now_iso8601(),
                    );
                    Ok(MediaCatalogSnapshot {
                        revision,
                        records,
                        operations,
                    })
                });
                let _ = sender.send(MediaLoadMessage::CatalogLoaded {
                    key: worker_key,
                    result,
                });
            });
        if let Err(error) = spawned {
            self.media.loading_project_id = None;
            self.media.load_rx = None;
            self.media.load_failed_project_id = Some(project_id);
            self.media.notice = None;
            self.media.error = Some(format!(
                "Impossible de démarrer le chargement du catalogue : {error}"
            ));
        }
    }

    pub(super) fn poll_media_catalog_load(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.media.load_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                let key = match &message {
                    MediaLoadMessage::CatalogLoaded { key, .. }
                    | MediaLoadMessage::CatalogSaved { key, .. }
                    | MediaLoadMessage::CapCutReportImported { key, .. }
                    | MediaLoadMessage::JsonCopied { key, .. } => key.clone(),
                };
                if !key.matches_state(self.media.loading_project_id.as_deref()) {
                    return;
                }
                self.media.loading_project_id = None;
                match message {
                    MediaLoadMessage::CatalogLoaded { key, result } => {
                        if key.project_id != self.shell.project_id {
                            return;
                        }
                        match result {
                            Ok(snapshot) => {
                                self.media.records = snapshot.records;
                                self.media.loaded_revision = snapshot.revision;
                                self.media.loaded_project_id = key.project_id;
                                self.media.dirty = false;
                                self.media.load_failed_project_id = None;
                                self.shell.operations = snapshot.operations;
                                self.media.error = None;
                                self.media.notice = Some(format!(
                                    "Catalogue chargé depuis la révision {} du projet.",
                                    snapshot.revision
                                ));
                            }
                            Err(error) => {
                                self.media.load_failed_project_id = Some(key.project_id);
                                self.media.error = Some(error);
                                self.media.notice = None;
                            }
                        }
                    }
                    MediaLoadMessage::CatalogSaved {
                        key,
                        snapshot,
                        result,
                        journal_error,
                    } => {
                        if self.media.loaded_project_id != key.project_id {
                            return;
                        }
                        match result {
                            Ok(revision) => {
                                self.media.loaded_revision = revision;
                                if self.media.records == snapshot {
                                    self.media.dirty = false;
                                }
                                self.media.error = None;
                                self.media.notice = Some(if self.media.dirty {
                                    format!(
                                        "Révision locale {revision} enregistrée; de nouvelles modifications restent à enregistrer."
                                    )
                                } else {
                                    format!(
                                        "Catalogue enregistré dans la révision locale {revision}."
                                    )
                                });
                                self.refresh_projects();
                                self.refresh_operations();
                            }
                            Err(error) => {
                                self.media.error = Some(
                                    if let Some(journal_error) = journal_error {
                                        format!(
                                            "{error} · l’échec du journal local est aussi visible : {journal_error}"
                                        )
                                    } else {
                                        error
                                    },
                                );
                                self.media.notice = None;
                                self.refresh_operations();
                            }
                        }
                    }
                    MediaLoadMessage::CapCutReportImported {
                        key,
                        draft_id,
                        base_records,
                        result,
                    } => {
                        if key.project_id != self.shell.project_id
                            || self.media.loaded_project_id != key.project_id
                            || self.shell.draft_id != draft_id
                        {
                            return;
                        }
                        if self.media.records != base_records {
                            self.media.error = Some("Le catalogue a changé pendant la fusion CapCut; relance l’import pour préserver les modifications récentes.".to_owned());
                            self.media.notice = None;
                            return;
                        }
                        match result {
                            Ok(Some(records)) => {
                                let imported = records.len().saturating_sub(base_records.len());
                                self.media.records = records;
                                self.media.dirty = true;
                                self.media.error = None;
                                self.media.notice = Some(format!(
                                    "Inventaire CapCut fusionné · {imported} nouveau(x) média(s). Enregistre la révision pour le conserver."
                                ));
                            }
                            Ok(None) => {
                                self.media.error = None;
                                self.media.notice = Some(
                                    "L’inventaire inspecté ne contient aucun nouveau média à importer."
                                        .to_owned(),
                                );
                            }
                            Err(error) => {
                                self.media.error = Some(error);
                                self.media.notice = None;
                            }
                        }
                    }
                    MediaLoadMessage::JsonCopied { key, result } => {
                        if key.project_id != self.shell.project_id
                            || self.media.loaded_project_id != key.project_id
                        {
                            return;
                        }
                        match result {
                            Ok(json) => {
                                ctx.copy_text(json);
                                self.media.error = None;
                                self.media.notice =
                                    Some("Catalogue JSON copié dans le presse-papiers.".to_owned());
                            }
                            Err(error) => {
                                self.media.error = Some(error);
                                self.media.notice = None;
                            }
                        }
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.media.load_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                if let Some(state_key) = self.media.loading_project_id.take()
                    && let Some(key) = MediaTaskKey::from_state_key(&state_key)
                {
                    if key.kind == MediaTaskKind::CatalogLoad {
                        self.media.load_failed_project_id = Some(key.project_id);
                    }
                    self.media.error = Some(format!(
                        "Le {} s’est interrompu avant son résultat; l’état précédent est conservé.",
                        key.kind.label()
                    ));
                    self.media.notice = None;
                }
            }
        }
    }

    fn save_media_catalog(&mut self) {
        if self.shell.project_id.is_empty() || self.media.loaded_project_id != self.shell.project_id
        {
            self.media.error =
                Some("Recharge le catalogue du projet actif avant de l’enregistrer.".to_owned());
            return;
        }
        if self.media.loading_project_id.is_some() {
            self.media.error = Some("Une opération du catalogue est déjà en cours; attends son résultat avant de recommencer.".to_owned());
            return;
        }
        if !self.media.dirty {
            self.media.notice = Some(format!(
                "Aucune modification à enregistrer · révision {}.",
                self.media.loaded_revision
            ));
            return;
        }
        let project_id = self.shell.project_id.clone();
        let expected_revision = self.media.loaded_revision;
        let records = self.media.records.clone();
        let started_at_ms = media_now_ms();
        let started = std::time::Instant::now();
        let operation_id = format!("media-catalog-{}", uuid::Uuid::new_v4().simple());
        let operation_key = MediaTaskKey::new(project_id.clone(), MediaTaskKind::CatalogSave);
        let (sender, receiver) = mpsc::channel();
        self.media.loading_project_id = Some(operation_key.state_key());
        self.media.load_rx = Some(receiver);
        self.media.error = None;
        self.media.notice = Some("Enregistrement atomique de la révision média…".to_owned());
        let worker_key = operation_key.clone();
        let spawned = std::thread::Builder::new()
            .name("track-media-catalog-save".to_owned())
            .spawn(move || {
                let summary = crate::media::summarize(&records);
                let mut operation = OperationRecord {
                    operation_id,
                    project_id: project_id.clone(),
                    draft_id: None,
                    tool_id: "media".to_owned(),
                    status: "completed".to_owned(),
                    settings: json!({"catalogVersion": 4}),
                    inputs: json!({"expectedRevision": expected_revision, "mediaCount": summary.media_count}),
                    outputs: json!({"localRevision": expected_revision.saturating_add(1), "classification": summary.classification, "classifiedCount": summary.classified_count, "unclassifiedCount": summary.unclassified_count}),
                    error: None,
                    created_at_ms: started_at_ms,
                    started_at_ms: Some(started_at_ms),
                    completed_at_ms: Some(started_at_ms),
                    duration_ms: Some(0),
                };
                let result = Database::open().and_then(|mut database| {
                    let (current_revision, mut content) =
                        database.load_project_revision(&project_id)?;
                    if current_revision != expected_revision {
                        return Err(format!(
                            "{MEDIA_REVISION_CONFLICT_PREFIX} le projet est maintenant à la révision {current_revision}; tes modifications restent en mémoire. Recharge avant de les enregistrer."
                        ));
                    }
                    let object = content.as_object_mut().ok_or_else(|| {
                        "Le contenu actif du projet n’est pas un objet JSON.".to_owned()
                    })?;
                    object.insert(
                        "media".to_owned(),
                        serde_json::to_value(&records).map_err(|error| {
                            format!("Impossible de préparer le catalogue à sauvegarder : {error}")
                        })?,
                    );
                    operation.completed_at_ms = Some(media_now_ms());
                    operation.duration_ms = Some(
                        started.elapsed().as_millis().min(i64::MAX as u128) as i64,
                    );
                    database.save_project_revision_and_operation(
                        &project_id,
                        current_revision,
                        &content,
                        &operation,
                    )
                });
                let journal_error = if let Err(error) = &result {
                    let mut failed = operation;
                    failed.status = "failed".to_owned();
                    failed.error = Some(error.clone());
                    failed.completed_at_ms = Some(media_now_ms());
                    failed.duration_ms = Some(
                        started.elapsed().as_millis().min(i64::MAX as u128) as i64,
                    );
                    Database::open()
                        .and_then(|mut database| database.save_operation_record(&failed))
                        .err()
                } else {
                    None
                };
                let _ = sender.send(MediaLoadMessage::CatalogSaved {
                    key: worker_key,
                    snapshot: records,
                    result,
                    journal_error,
                });
            });
        if let Err(error) = spawned {
            self.media.loading_project_id = None;
            self.media.load_rx = None;
            self.media.error = Some(format!(
                "Impossible de démarrer l’enregistrement du catalogue : {error}"
            ));
            self.media.notice = None;
        }
    }

    fn import_capcut_media_report(&mut self) {
        if self.media.loading_project_id.is_some() {
            self.media.error = Some("Une opération du catalogue est déjà en cours; attends son résultat avant de recommencer.".to_owned());
            return;
        }
        if self.media.loaded_project_id != self.shell.project_id || self.shell.project_id.is_empty()
        {
            self.media.error = Some(
                "Charge le catalogue du projet actif avant d’importer son inventaire CapCut."
                    .to_owned(),
            );
            return;
        }
        if self.shell.draft_id.is_empty() {
            self.media.error = Some("Le projet actif n’a pas de liaison CapCut.".to_owned());
            return;
        }
        let Some(report) = self
            .media
            .capcut_inspection_report
            .as_ref()
            .filter(|report| {
                report.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
            })
            .cloned()
        else {
            self.media.error = Some(
                "Aucun rapport d’inspection du draft actif n’est chargé. Lance « Inspecter les médias du brouillon CapCut » ci-dessous, puis réessaie.".to_owned(),
            );
            return;
        };
        let project_id = self.shell.project_id.clone();
        let draft_id = self.shell.draft_id.clone();
        let base_records = self.media.records.clone();
        let report_draft_id = report
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let key = MediaTaskKey::new(project_id, MediaTaskKind::CapCutImport);
        let (sender, receiver) = mpsc::channel();
        self.media.loading_project_id = Some(key.state_key());
        self.media.load_rx = Some(receiver);
        self.media.error = None;
        self.media.notice = Some("Fusion et validation de l’inventaire CapCut…".to_owned());
        let worker_key = key.clone();
        let worker_records = base_records.clone();
        let worker_draft_id = draft_id.clone();
        let spawned = std::thread::Builder::new()
            .name("track-media-capcut-import".to_owned())
            .spawn(move || {
                let result = reconcile_capcut_report(
                    &worker_records,
                    &report,
                    &worker_draft_id,
                    &report_draft_id,
                );
                let _ = sender.send(MediaLoadMessage::CapCutReportImported {
                    key: worker_key,
                    draft_id,
                    base_records,
                    result,
                });
            });
        if let Err(error) = spawned {
            self.media.loading_project_id = None;
            self.media.load_rx = None;
            self.media.error = Some(format!(
                "Impossible de démarrer la fusion de l’inventaire CapCut : {error}"
            ));
            self.media.notice = None;
        }
    }

    fn copy_media_catalog_json(&mut self) {
        if self.media.loading_project_id.is_some() {
            self.media.error = Some("Une opération du catalogue est déjà en cours; attends son résultat avant de recommencer.".to_owned());
            return;
        }
        let project_id = self.media.loaded_project_id.clone();
        if project_id.is_empty() || project_id != self.shell.project_id {
            self.media.error =
                Some("Charge le catalogue du projet actif avant de le copier.".to_owned());
            return;
        }
        let records = self.media.records.clone();
        let key = MediaTaskKey::new(project_id, MediaTaskKind::JsonExport);
        let (sender, receiver) = mpsc::channel();
        self.media.loading_project_id = Some(key.state_key());
        self.media.load_rx = Some(receiver);
        self.media.error = None;
        self.media.notice = Some("Préparation du JSON du catalogue…".to_owned());
        let worker_key = key.clone();
        let spawned = std::thread::Builder::new()
            .name("track-media-json-export".to_owned())
            .spawn(move || {
                let result = serde_json::to_string_pretty(&records).map_err(|error| {
                    format!("Impossible de sérialiser le catalogue JSON : {error}")
                });
                let _ = sender.send(MediaLoadMessage::JsonCopied {
                    key: worker_key,
                    result,
                });
            });
        if let Err(error) = spawned {
            self.media.loading_project_id = None;
            self.media.load_rx = None;
            self.media.error = Some(format!(
                "Impossible de démarrer la préparation du JSON : {error}"
            ));
            self.media.notice = None;
        }
    }

    pub(super) fn media_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_media_catalog_loaded();
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                (
                    project.title.clone(),
                    format!(
                        "révision active {} · draftId {}",
                        project.current_revision,
                        project.draft_id.as_deref().unwrap_or("aucune liaison")
                    ),
                )
            });
        let active_title = active_project
            .as_ref()
            .map(|(title, _)| title.clone())
            .unwrap_or_default();
        self.scripts
            .inputs
            .insert("projectId".to_owned(), self.shell.project_id.clone());
        self.scripts
            .inputs
            .insert("draftId".to_owned(), self.shell.draft_id.clone());
        self.scripts
            .inputs
            .insert("projectTitle".to_owned(), active_title);
        ui.heading("Classification des médias");
        ui.label("Classe l’origine de chaque média et ordonne les traitements. Le résumé et les étapes de workflow sont calculés depuis les fiches individuelles.");
        if let Some((title, project_summary)) = &active_project {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Projet actif").strong());
                ui.label(format!("projectId : {}", self.shell.project_id));
                ui.label(format!("{title} · {project_summary}"));
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
        } else {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new("CONTEXTE REQUIS")
                        .small()
                        .color(crate::ui_theme::warning(ui)),
                );
                ui.heading("Inventaire non chargé");
                ui.label(
                    "Les médias, filtres et traitements viennent du projet CapCut actif. Choisis un projet pour les afficher.",
                );
                if ui.button("Choisir un projet natif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            return;
        }

        if self.media.dirty
            && !self.media.loaded_project_id.is_empty()
            && self.media.loaded_project_id != self.shell.project_id
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    self.media
                        .error
                        .as_deref()
                        .unwrap_or("Le catalogue non enregistré appartient à un autre projet."),
                );
                ui.label("Reviens au projet propriétaire pour enregistrer ses changements ou le recharger explicitement.");
            });
            return;
        }
        let pending_project_id = self
            .media
            .loading_project_id
            .as_deref()
            .and_then(MediaTaskKey::from_state_key)
            .map(|key| key.project_id);
        if pending_project_id.as_deref() == Some(self.shell.project_id.as_str()) {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.spinner();
                ui.label(
                    self.media
                        .notice
                        .as_deref()
                        .unwrap_or("Opération sur le catalogue média en cours…"),
                );
            });
            return;
        }
        if self.media.load_failed_project_id.as_deref() == Some(self.shell.project_id.as_str()) {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    self.media.error.as_deref().unwrap_or(
                        "Le catalogue n’a pas pu être chargé depuis le stockage Desktop.",
                    ),
                );
                if ui.button("Réessayer le chargement du catalogue").clicked() {
                    self.media.load_failed_project_id = None;
                    self.media.error = None;
                    self.start_media_catalog_load(self.shell.project_id.clone());
                }
            });
            return;
        }

        let summary = crate::media::summarize(&self.media.records);
        let (stages, voice) = crate::media::workflow_requirements(&self.media.records);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Classification calculée du projet").strong());
            ui.label(format!("{} · {} média(s) · {} classé(s) · {} à classer · {} original(aux) · {} réutilisé(s) · {} hybride(s)",
                crate::media::origin_label(&summary.classification), summary.media_count, summary.classified_count,
                summary.unclassified_count, summary.original_count, summary.reused_count, summary.hybrid_count));
            ui.label("Étapes nécessaires selon les traitements :");
            if stages.is_empty() {
                ui.label("Aucune étape déterminée par le catalogue courant.");
            } else {
                ui.label(stages.join(" · "));
            }
            ui.small(match voice {
                "required" => "Voix requise pour ce projet.",
                "optional" => "Voix optionnelle selon les traitements.",
                _ => "Voix non nécessaire.",
            });
        });

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.media.loading_project_id.is_none(),
                    egui::Button::new("Enregistrer la révision locale"),
                )
                .clicked()
            {
                self.save_media_catalog();
            }
            let reload_discards_changes = self.media.dirty
                && self
                    .media
                    .error
                    .as_deref()
                    .is_some_and(|error| error.starts_with(MEDIA_REVISION_CONFLICT_PREFIX));
            let reload_label = if reload_discards_changes {
                "Abandonner les changements et recharger"
            } else {
                "Recharger la révision"
            };
            if ui
                .add_enabled(
                    !self.media.dirty || reload_discards_changes,
                    egui::Button::new(reload_label),
                )
                .clicked()
            {
                if reload_discards_changes {
                    self.media.dirty = false;
                }
                self.media.load_failed_project_id = None;
                self.media.error = None;
                self.start_media_catalog_load(self.shell.project_id.clone());
            }
            let has_capcut_report = self
                .media
                .capcut_inspection_report
                .as_ref()
                .is_some_and(|report| {
                    !self.shell.draft_id.is_empty()
                        && report.get("draftId").and_then(Value::as_str)
                            == Some(self.shell.draft_id.as_str())
                });
            if ui
                .add_enabled(
                    has_capcut_report && self.media.loading_project_id.is_none(),
                    egui::Button::new("Importer l’inventaire CapCut inspecté"),
                )
                .clicked()
            {
                self.import_capcut_media_report();
            }
            if ui
                .add_enabled(
                    self.media.loading_project_id.is_none(),
                    egui::Button::new("Copier le catalogue JSON"),
                )
                .clicked()
            {
                self.copy_media_catalog_json();
            }
            ui.label(format!(
                "Révision chargée {}{}",
                self.media.loaded_revision,
                if self.media.dirty {
                    " · modifications non enregistrées"
                } else {
                    ""
                }
            ));
        });
        ui.small("L’inspection CapCut ci-dessous est en lecture seule; ajoute ensuite explicitement son inventaire au catalogue.");

        if let Some(error) = &self.media.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.media.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }

        ui.heading("Filtres du catalogue");
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.media.search_query)
                    .hint_text("nom, identifiant, chemin, segment, note, traitement…")
                    .desired_width(390.0),
            );
            if ui.small_button("Effacer").clicked() {
                self.media.search_query.clear();
            }
        });
        ui.horizontal_wrapped(|ui| {
            media_filter_combo(
                ui,
                "Origine",
                &mut self.media.origin_filter,
                &[
                    ("all", "Toutes"),
                    ("unclassified", "À classer"),
                    ("original", "Original"),
                    ("reused", "Réutilisé"),
                    ("hybrid", "Hybride"),
                ],
            );
            media_filter_combo(
                ui,
                "Classement",
                &mut self.media.classification_filter,
                &[
                    ("all", "Tous"),
                    ("classified", "Classés"),
                    ("unclassified", "À classer"),
                ],
            );
            media_filter_combo(
                ui,
                "Détail",
                &mut self.media.detail_filter,
                &[
                    ("all", "Tous"),
                    ("brut", "Brut"),
                    ("reposte", "Reposté"),
                    ("compilation", "Compilation"),
                    ("spiral-hypnose", "Spiral / hypnose"),
                    ("histoire", "Histoire"),
                    ("trouvee-ailleurs", "Trouvée ailleurs"),
                    ("creee-par-toi", "Créée par toi"),
                ],
            );
            media_filter_combo(
                ui,
                "Surface",
                &mut self.media.surface_filter,
                &[
                    ("all", "Toutes"),
                    ("asset", "Assets"),
                    ("workflow", "Workflow"),
                    ("tool", "Outils"),
                    ("capcut", "CapCut"),
                ],
            );
            let mut treatment_options = vec![("all", "Tous")];
            treatment_options.extend(
                crate::media::TREATMENTS
                    .iter()
                    .map(|item| (*item, crate::media::treatment_label(item))),
            );
            media_filter_combo(
                ui,
                "Traitement",
                &mut self.media.treatment_filter,
                &treatment_options,
            );
        });

        let all_records = self.media.records.clone();
        let search_query = self.media.search_query.clone();
        let mut next_records = Vec::with_capacity(all_records.len() + 4);
        let mut derived_records = Vec::new();
        let mut edit_errors = Vec::new();
        let mut changed = false;
        let mut empty_filter = true;
        egui::ScrollArea::vertical()
            .max_height(580.0)
            .show(ui, |ui| {
                for mut record in all_records {
                    let origin = crate::media::origin_summary(&record);
                    if !crate::media::matches_search(&record, &search_query) {
                        next_records.push(record);
                        continue;
                    }
                    if self.media.origin_filter != "all" && origin != self.media.origin_filter {
                        next_records.push(record);
                        continue;
                    }
                    if self.media.classification_filter != "all"
                        && record.classification != self.media.classification_filter
                    {
                        next_records.push(record);
                        continue;
                    }
                    if self.media.detail_filter != "all"
                        && !record
                            .segments
                            .iter()
                            .any(|segment| segment.detail == self.media.detail_filter)
                    {
                        next_records.push(record);
                        continue;
                    }
                    if self.media.surface_filter != "all"
                        && record.surface != self.media.surface_filter
                    {
                        next_records.push(record);
                        continue;
                    }
                    if self.media.treatment_filter != "all"
                        && !record
                            .treatments
                            .iter()
                            .any(|step| step.treatment == self.media.treatment_filter)
                    {
                        next_records.push(record);
                        continue;
                    }
                    empty_filter = false;
                    let before = record.clone();
                    egui::CollapsingHeader::new(format!(
                        "{} · {} · {} traitement(s) · {} segment(s)",
                        record.label,
                        crate::media::origin_label(origin),
                        record.treatments.len(),
                        record.segments.len()
                    ))
                    .id_salt(record.media_id.clone())
                    .show(ui, |ui| {
                        ui.small(format!(
                            "{} · {} · source {}",
                            record.surface, record.kind, record.source_ref
                        ));
                        if let Some(lineage) = &record.lineage {
                            ui.small(format!(
                                "Dérivé de {} · {}",
                                lineage.parent_media_id,
                                crate::media::treatment_label(&lineage.treatment)
                            ));
                        }
                        ui.separator();
                        ui.label("Segments d’origine");
                        if record.segments.is_empty() {
                            ui.small("Aucun segment : média à classer.");
                        }
                        let segments = record.segments.clone();
                        for segment in segments {
                            ui.horizontal(|ui| {
                                ui.label(format!(
                                    "{} · {}",
                                    if segment.kind == "source-ia" {
                                        "IA"
                                    } else {
                                        "Existant"
                                    },
                                    media_detail_label(&segment.detail)
                                ));
                                if ui.small_button("Retirer").clicked() {
                                    record.segments.retain(|item| item.id != segment.id);
                                    record.classification = if record.segments.is_empty() {
                                        "unclassified"
                                    } else {
                                        "classified"
                                    }
                                    .to_owned();
                                    record.updated_at = crate::media::now_iso8601();
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for detail in [
                                "brut",
                                "reposte",
                                "compilation",
                                "spiral-hypnose",
                                "histoire",
                            ] {
                                if ui
                                    .small_button(format!("+ {}", media_detail_label(detail)))
                                    .clicked()
                                {
                                    if let Err(error) = crate::media::add_origin_segment(
                                        &mut record,
                                        "source-existante",
                                        detail,
                                        &crate::media::now_iso8601(),
                                    ) {
                                        edit_errors.push(error);
                                    }
                                }
                            }
                            for detail in ["trouvee-ailleurs", "creee-par-toi"] {
                                if ui
                                    .small_button(format!("+ IA {}", media_detail_label(detail)))
                                    .clicked()
                                {
                                    if let Err(error) = crate::media::add_origin_segment(
                                        &mut record,
                                        "source-ia",
                                        detail,
                                        &crate::media::now_iso8601(),
                                    ) {
                                        edit_errors.push(error);
                                    }
                                }
                            }
                        });
                        ui.separator();
                        ui.label("Pipeline de traitements ordonné");
                        let steps = record.treatments.clone();
                        if steps.is_empty() {
                            ui.small("Aucun traitement déclaré.");
                        }
                        for (index, step) in steps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!(
                                    "{}. {}",
                                    index + 1,
                                    crate::media::treatment_label(&step.treatment)
                                ));
                                if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() {
                                    record.treatments.swap(index, index - 1);
                                    record.updated_at = crate::media::now_iso8601();
                                }
                                if ui
                                    .add_enabled(index + 1 < steps.len(), egui::Button::new("↓"))
                                    .clicked()
                                {
                                    record.treatments.swap(index, index + 1);
                                    record.updated_at = crate::media::now_iso8601();
                                }
                                if ui.small_button("Retirer").clicked() {
                                    record.treatments.retain(|item| item.id != step.id);
                                    record.updated_at = crate::media::now_iso8601();
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for treatment in crate::media::TREATMENTS {
                                if ui
                                    .small_button(format!(
                                        "+ {}",
                                        crate::media::treatment_label(treatment)
                                    ))
                                    .clicked()
                                {
                                    if let Err(error) = crate::media::add_treatment(
                                        &mut record,
                                        treatment,
                                        &crate::media::now_iso8601(),
                                    ) {
                                        edit_errors.push(error);
                                    }
                                }
                            }
                        });
                        ui.separator();
                        ui.label(
                            "Créer un dérivé qui hérite des segments et traitements du parent",
                        );
                        ui.horizontal_wrapped(|ui| {
                            for treatment in [
                                "montage-improvement",
                                "derivative-generation",
                                "satisfying-loop",
                            ] {
                                if ui
                                    .small_button(format!(
                                        "Dérivé · {}",
                                        crate::media::treatment_label(treatment)
                                    ))
                                    .clicked()
                                {
                                    match crate::media::derive_media(
                                        &record,
                                        treatment,
                                        &crate::media::now_iso8601(),
                                    ) {
                                        Ok(derived) => derived_records.push(derived),
                                        Err(error) => edit_errors.push(error),
                                    }
                                }
                            }
                        });
                    });
                    if record != before {
                        changed = true;
                    }
                    next_records.push(record);
                }
            });
        if empty_filter && !self.media.records.is_empty() {
            ui.label("Aucun média ne correspond à la recherche et aux filtres.");
        }
        if self.media.records.is_empty() {
            ui.label("Aucun média dans le catalogue du projet actif.");
        }
        if !derived_records.is_empty() {
            next_records.extend(derived_records);
            changed = true;
        }
        if changed {
            self.media.records = next_records;
            self.media.dirty = true;
            self.media.notice = Some(
                "Modifications locales en attente de sauvegarde dans une nouvelle révision."
                    .to_owned(),
            );
        }
        if !edit_errors.is_empty() {
            self.media.error = Some(edit_errors.join(" · "));
        } else if changed {
            self.media.error = None;
        }
        let history = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id && operation.tool_id == "media"
            })
            .collect::<Vec<_>>();
        ui.heading(format!(
            "Historique de classification · {} opération(s)",
            history.len()
        ));
        if history.is_empty() {
            ui.small("Les sauvegardes et leurs résultats apparaîtront ici.");
        }
        for operation in &history {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(format!(
                    "{} · {} · révision attendue {} · {} média(s)",
                    operation.status,
                    operation.operation_id,
                    operation
                        .inputs
                        .get("expectedRevision")
                        .and_then(Value::as_i64)
                        .unwrap_or(0),
                    operation
                        .inputs
                        .get("mediaCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if let Some(error) = &operation.error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                ui.small(format!(
                    "Résultat : {}",
                    serde_json::to_string(&operation.outputs).unwrap_or_default()
                ));
            });
        }
        if ui
            .button("Ouvrir l’historique complet des opérations")
            .clicked()
        {
            self.shell.screen = Screen::History;
        }
        self.render_module_action_shortcuts(ui, "media");
    }

    pub(super) fn sync_media_inspection_inputs(&mut self) {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        self.scripts.inputs.insert(
            "projectId".to_owned(),
            self.shell.project_id.clone(),
        );
        self.scripts.inputs.insert(
            "draftId".to_owned(),
            project
                .and_then(|project| project.draft_id.clone())
                .unwrap_or_default(),
        );
        self.scripts.inputs.insert(
            "projectTitle".to_owned(),
            project.map(|project| project.title.clone()).unwrap_or_default(),
        );
    }

    pub(super) fn process_media_inspection_script_result(&mut self, run: &Value) {
        if run.get("scriptId").and_then(Value::as_str) != Some("capcut.draft-inspect") {
            return;
        }
        let status = run.get("status").and_then(Value::as_str).unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || run_id == self.media.capcut_inspection_run_id {
            return;
        }
        self.media.capcut_inspection_run_id = run_id.to_owned();
        if status != "completed" {
            self.media.capcut_inspection_report = None;
            self.media.error = Some(
                run.get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("L’inspection du brouillon CapCut s’est interrompue.")
                    .to_owned(),
            );
            return;
        }
        let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| MediaInspectionBinding {
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
            });
        let registration = build_media_inspection_registration(run, project.as_ref());
        match registration {
            Ok((operation, artifacts, report)) => {
                let outcome = Database::open().and_then(|mut database| {
                    database.save_operation_and_artifacts(&operation, &artifacts)
                });
                match outcome {
                    Ok(()) => {
                        self.media.notice = Some(
                            "Inventaire CapCut inspecté : importe-le pour classer les médias du draft."
                                .to_owned(),
                        );
                    }
                    Err(error) => {
                        self.media.error = Some(format!(
                            "Rapport d’inspection chargé, mais son reçu n’a pas été enregistré dans SQLite : {error}"
                        ));
                    }
                }
                self.media.capcut_inspection_report = Some(report);
            }
            Err(error) => {
                self.media.capcut_inspection_report = None;
                self.media.error = Some(error);
            }
        }
    }
}

const MAX_INSPECTION_ARTIFACTS: usize = 8;

struct MediaInspectionBinding {
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
}

/// Reconciles a `capcut.draft-inspect` run with the CapCut binding frozen in the
/// project catalog before its report may feed the media classifier.
fn build_media_inspection_registration(
    run: &Value,
    project: Option<&MediaInspectionBinding>,
) -> Result<(OperationRecord, Vec<ArtifactRecord>, Value), String> {
    let project_id = run.get("projectId").and_then(Value::as_str).unwrap_or_default();
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    let requested_project = run
        .pointer("/inputs/projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let title = run
        .pointer("/inputs/projectTitle")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if project_id.is_empty()
        || run_id.is_empty()
        || requested_project != project_id
        || draft_id.is_empty()
        || title.is_empty()
    {
        return Err(
            "La demande d’inspection ne porte pas le projet, le brouillon et le titre actifs."
                .to_owned(),
        );
    }
    let exact_binding = project.is_some_and(|project| {
        project.draft_id.as_deref() == Some(draft_id)
            && project.title == title
            && project.capcut_title.as_deref() == Some(title)
    });
    if !exact_binding {
        return Err(
            "La liaison CapCut du projet actif ne correspond plus à l’inspection demandée."
                .to_owned(),
        );
    }
    let receipt = script_stdout_json(run)
        .ok_or_else(|| "Le script s’est terminé sans reçu JSON consultable.".to_owned())?;
    if receipt.get("format").and_then(Value::as_str)
        != Some("track-content-capcut-draft-inspection")
        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
    {
        return Err(
            "Le reçu d’inspection ne correspond pas au projet actif ou au format attendu."
                .to_owned(),
        );
    }
    let report = receipt
        .get("report")
        .cloned()
        .ok_or_else(|| "Le reçu d’inspection ne contient aucun rapport.".to_owned())?;
    if report.get("draftId").and_then(Value::as_str) != Some(draft_id)
        || report.get("name").and_then(Value::as_str) != Some(title)
    {
        return Err(
            "Le rapport d’inspection ne correspond pas au brouillon CapCut actif.".to_owned(),
        );
    }
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_else(media_now_ms);
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let declared = receipt
        .get("artifacts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if declared.is_empty() || declared.len() > MAX_INSPECTION_ARTIFACTS {
        return Err(format!(
            "Le reçu d’inspection doit déclarer entre 1 et {MAX_INSPECTION_ARTIFACTS} artefacts."
        ));
    }
    let mut artifacts = Vec::with_capacity(declared.len());
    for (index, item) in declared.iter().enumerate() {
        let storage_ref = item.get("storageRef").and_then(Value::as_str).ok_or_else(|| {
            format!("L’artefact {} d’inspection n’a pas de chemin Desktop.", index + 1)
        })?;
        let path = local_desktop_artifact_path(storage_ref)?;
        let kind = item.get("kind").and_then(Value::as_str).unwrap_or("report");
        if kind != "report" {
            return Err(format!(
                "Type d’artefact inattendu dans le reçu d’inspection : {kind}."
            ));
        }
        let (sha256, size_bytes) = hash_media_report_file(&path)?;
        let expected_sha = item.get("sha256").and_then(Value::as_str).unwrap_or_default();
        let expected_size = item.get("sizeBytes").and_then(Value::as_u64);
        if expected_sha.len() != 64
            || !sha256.eq_ignore_ascii_case(expected_sha)
            || expected_size != Some(size_bytes)
        {
            return Err(format!(
                "La taille ou l’empreinte SHA-256 de l’artefact {} ne correspond pas au reçu.",
                index + 1
            ));
        }
        artifacts.push(ArtifactRecord {
            artifact_id: format!("media-inspection-agent-{run_id}-{index}"),
            project_id: project_id.to_owned(),
            tool_id: "media".to_owned(),
            kind: kind.to_owned(),
            name: item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Rapport d’inspection CapCut")
                .to_owned(),
            mime_type: item
                .get("mimeType")
                .and_then(Value::as_str)
                .unwrap_or("application/json")
                .to_owned(),
            storage_ref: path.to_string_lossy().into_owned(),
            sha256,
            prompt: None,
            metadata: item
                .get("metadata")
                .cloned()
                .unwrap_or_else(|| json!({ "agentRunId": run_id })),
            created_at_ms,
            updated_at_ms: created_at_ms,
        });
    }
    let operation = OperationRecord {
        operation_id: format!("media-inspection-agent-{run_id}"),
        project_id: project_id.to_owned(),
        draft_id: Some(draft_id.to_owned()),
        tool_id: "media".to_owned(),
        status: "completed".to_owned(),
        settings: json!({ "scriptId": "capcut.draft-inspect" }),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: receipt,
        error: None,
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(started, completed)| (completed - started).max(0)),
    };
    Ok((operation, artifacts, report))
}

fn hash_media_report_file(path: &std::path::Path) -> Result<(String, u64), String> {
    const MAX_REPORT_BYTES: u64 = 32 * 1024 * 1024;
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible de lire le rapport d’inspection : {error}"))?;
    let size_bytes = file
        .metadata()
        .map(|metadata| metadata.len())
        .map_err(|error| format!("Impossible de peser le rapport d’inspection : {error}"))?;
    if size_bytes > MAX_REPORT_BYTES {
        return Err("Le rapport d’inspection dépasse la taille maximale vérifiable.".to_owned());
    }
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de hacher le rapport d’inspection : {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok((format!("{:x}", hasher.finalize()), size_bytes))
}

fn media_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn reconcile_capcut_report(
    records: &[crate::media::ContentMediaRecord],
    report: &Value,
    expected_draft_id: &str,
    report_draft_id: &str,
) -> Result<Option<Vec<crate::media::ContentMediaRecord>>, String> {
    if expected_draft_id.trim().is_empty() || report_draft_id != expected_draft_id {
        return Err(
            "Le rapport CapCut ne correspond plus au brouillon lié au projet actif.".to_owned(),
        );
    }
    if report.get("draftId").and_then(Value::as_str) != Some(expected_draft_id) {
        return Err(
            "Le rapport CapCut a perdu son identifiant de brouillon pendant la fusion.".to_owned(),
        );
    }
    let serialized = serde_json::to_value(records)
        .map_err(|error| format!("Impossible de fusionner le catalogue : {error}"))?;
    let content = serde_json::json!({"media": serialized});
    let next = crate::media::reconcile_catalog(
        &content,
        &[],
        &[],
        Some(report),
        &crate::media::now_iso8601(),
    );
    Ok((next.as_slice() != records).then_some(next))
}

#[cfg(test)]
mod media_task_tests {
    use super::{MediaTaskKey, MediaTaskKind};

    #[test]
    fn media_task_state_key_binds_project_kind_and_generation() {
        let key = MediaTaskKey {
            project_id: "project-a".to_owned(),
            kind: MediaTaskKind::CatalogSave,
            generation: "generation-17".to_owned(),
        };

        let state_key = key.state_key();

        assert_eq!(MediaTaskKey::from_state_key(&state_key), Some(key.clone()));
        assert!(key.matches_state(Some(&state_key)));
        assert!(!key.matches_state(Some("generation-16\nsave\nproject-a")));
        assert!(!key.matches_state(Some("generation-17\nsave\nproject-b")));
        assert!(!key.matches_state(Some("generation-17\nload\nproject-a")));
    }

    #[test]
    fn capcut_merge_rejects_a_report_for_a_different_draft() {
        let report = serde_json::json!({"draftId": "draft-b"});

        let error = super::reconcile_capcut_report(&[], &report, "draft-a", "draft-b")
            .expect_err("a report from another draft must not be merged");

        assert!(error.contains("ne correspond plus"));
    }
}

#[cfg(test)]
mod media_inspection_tests {
    use super::{MediaInspectionBinding, build_media_inspection_registration};
    use serde_json::json;

    fn binding() -> MediaInspectionBinding {
        MediaInspectionBinding {
            draft_id: Some("draft-1".to_owned()),
            title: "Titre Studio".to_owned(),
            capcut_title: Some("Titre Studio".to_owned()),
        }
    }

    fn run(receipt: serde_json::Value) -> serde_json::Value {
        json!({
            "projectId": "project-a",
            "runId": "run-1",
            "scriptId": "capcut.draft-inspect",
            "status": "completed",
            "inputs": {
                "projectId": "project-a",
                "draftId": "draft-1",
                "projectTitle": "Titre Studio"
            },
            "logs": [{ "stream": "stdout", "message": receipt.to_string() }]
        })
    }

    fn receipt() -> serde_json::Value {
        json!({
            "format": "track-content-capcut-draft-inspection",
            "schemaVersion": 1,
            "projectId": "project-a",
            "report": { "draftId": "draft-1", "name": "Titre Studio" },
            "artifacts": []
        })
    }

    #[test]
    fn inspection_needs_the_active_draft_and_title_in_the_request() {
        let error = build_media_inspection_registration(
            &json!({ "projectId": "project-a", "runId": "run-1" }),
            Some(&binding()),
        )
        .expect_err("une demande sans brouillon ni titre actifs doit être refusée");
        assert!(error.contains("ne porte pas le projet"));
    }

    #[test]
    fn inspection_is_refused_when_the_capcut_link_drifted() {
        let mut drifted = binding();
        drifted.capcut_title = Some("Autre titre CapCut".to_owned());

        let error = build_media_inspection_registration(&run(receipt()), Some(&drifted))
            .expect_err("une liaison qui a bougé depuis la demande doit être refusée");
        assert!(error.contains("ne correspond plus"));
    }

    #[test]
    fn inspection_rejects_a_receipt_from_another_project_or_format() {
        let mut foreign = receipt();
        foreign["projectId"] = json!("project-b");

        let error = build_media_inspection_registration(&run(foreign), Some(&binding()))
            .expect_err("un reçu d'un autre projet ne doit pas être enregistré");
        assert!(error.contains("format attendu"));
    }

    #[test]
    fn inspection_rejects_a_report_that_lost_its_draft_identity() {
        let mut report = receipt();
        report["report"]["draftId"] = json!("draft-2");

        let error = build_media_inspection_registration(&run(report), Some(&binding()))
            .expect_err("un rapport sans le brouillon lié doit être refusé");
        assert!(error.contains("brouillon CapCut actif"));
    }

    #[test]
    fn inspection_requires_at_least_one_declared_report_artifact() {
        let error = build_media_inspection_registration(&run(receipt()), Some(&binding()))
            .expect_err("un reçu sans artefact ne peut rien inscrire");
        assert!(error.contains("entre 1 et 8 artefacts"));
    }
}
