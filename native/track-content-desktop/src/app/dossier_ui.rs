//! Desktop presentation and interaction handlers for project dossiers.
//!
//! Dossier UI state remains owned by `TrackContentApp`; keeping this feature's
//! handlers here gives the main shell a clear module boundary without changing
//! its persistence authority or lifecycle.

use super::{DossierImportMessage, TrackContentApp};
use eframe::egui;
use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};

impl TrackContentApp {
    fn refresh_dossier_list(&mut self) {
        self.dossier.error = None;
        if self.dossier.store.is_none() {
            match crate::dossiers::DossierStore::discover() {
                Ok(store) => self.dossier.store = Some(store),
                Err(error) => {
                    self.dossier.error = Some(error);
                    self.dossier.initialized = true;
                    return;
                }
            }
        }
        if self.dossier.import_path.is_empty() {
            if let Ok(current) = std::env::current_dir() {
                let candidate = current.join("project");
                if candidate.is_dir() {
                    self.dossier.import_path = candidate.to_string_lossy().into_owned();
                }
            }
        }
        self.dossier.initialized = true;
        let result = self
            .dossier
            .store
            .as_ref()
            .expect("store initialized")
            .list();
        match result {
            Ok(entries) => {
                self.dossier.entries = entries;
                self.dossier.error = None;
                if !self.dossier.selected_id.is_empty()
                    && !self
                        .dossier
                        .entries
                        .iter()
                        .any(|entry| entry.folder_id == self.dossier.selected_id)
                {
                    self.dossier.selected_id.clear();
                    self.dossier.view = None;
                }
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }

    fn preview_dossier_import(&mut self) {
        if self.dossier.import_busy {
            return;
        }
        self.dossier.error = None;
        self.dossier.notice = None;
        self.dossier.import_report = None;
        self.dossier.import_preview = None;
        let source = std::path::PathBuf::from(self.dossier.import_path.trim());
        let Some(store) = self.dossier.store.clone() else {
            self.dossier.error =
                Some("Le stockage local des dossiers n'est pas initialisé.".to_owned());
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.dossier.import_rx = Some(receiver);
        let control = Arc::new(crate::dossiers::DossierImportControl::new());
        self.dossier.import_control = Some(control.clone());
        self.dossier.import_busy = true;
        self.dossier.import_status =
            Some("Analyse des dossiers, empreintes et historiques en arrière-plan…".to_owned());
        std::thread::spawn(move || {
            let result = store.preview_import_controlled(&source, &control);
            let _ = sender.send(DossierImportMessage::Preview(result));
        });
    }

    fn apply_dossier_import(&mut self) {
        if self.dossier.import_busy {
            return;
        }
        let Some(preview) = self.dossier.import_preview.clone() else {
            return;
        };
        self.dossier.error = None;
        self.dossier.notice = None;
        let source = std::path::PathBuf::from(self.dossier.import_path.trim());
        let Some(store) = self.dossier.store.clone() else {
            self.dossier.error =
                Some("Le stockage local des dossiers n'est pas initialisé.".to_owned());
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.dossier.import_rx = Some(receiver);
        let control = Arc::new(crate::dossiers::DossierImportControl::new());
        self.dossier.import_control = Some(control.clone());
        self.dossier.import_busy = true;
        self.dossier.import_status = Some(
            "Vérification de l’aperçu, puis copie et contrôle des fichiers en arrière-plan…"
                .to_owned(),
        );
        std::thread::spawn(move || {
            let result =
                store.apply_import_controlled(&source, &preview.source_fingerprint, &control);
            let _ = sender.send(DossierImportMessage::Applied(result));
        });
    }

    pub(super) fn poll_dossier_import(&mut self) {
        if self.dossier.import_busy {
            if let Some(control) = &self.dossier.import_control {
                let progress = control.progress();
                let byte_status = if progress.total_bytes > 0 {
                    format!(
                        "{:.1} / {:.1} Mio",
                        progress.completed_bytes as f64 / 1_048_576.0,
                        progress.total_bytes as f64 / 1_048_576.0
                    )
                } else {
                    format!(
                        "{:.1} Mio vérifiés",
                        progress.completed_bytes as f64 / 1_048_576.0
                    )
                };
                let file_status = if progress.total_files > 0 {
                    format!(
                        " · fichiers {}/{}",
                        progress.files_completed, progress.total_files
                    )
                } else {
                    String::new()
                };
                let cancel_status = if control.cancellation_requested() {
                    " · annulation demandée"
                } else {
                    ""
                };
                self.dossier.import_status = Some(format!(
                    "{} · {}{}{}",
                    progress.phase, byte_status, file_status, cancel_status
                ));
            }
        }
        let received = self
            .dossier
            .import_rx
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match received {
            Some(Ok(DossierImportMessage::Preview(Ok(preview)))) => {
                self.dossier.import_rx = None;
                self.dossier.import_control = None;
                self.dossier.import_busy = false;
                self.dossier.import_status = None;
                self.dossier.notice = Some(format!(
                    "Aperçu : {} projets, {} fichiers dont {} artefacts de production, {} nouveaux projets et {} projets divergents.",
                    preview.project_count,
                    preview.file_count,
                    preview.artifact_count,
                    preview.new_projects,
                    preview.divergent_projects,
                ));
                self.dossier.import_preview = Some(preview);
            }
            Some(Ok(DossierImportMessage::Preview(Err(error)))) => {
                self.dossier.import_rx = None;
                let cancelled = self
                    .dossier
                    .import_control
                    .as_ref()
                    .is_some_and(|control| control.cancellation_requested())
                    && error.contains("Import annulé par l’utilisateur");
                self.dossier.import_control = None;
                self.dossier.import_busy = false;
                self.dossier.import_status = None;
                self.dossier.import_preview = None;
                if cancelled {
                    self.dossier.notice = Some("Aperçu interrompu à la demande. La source n’a pas été modifiée; tu peux relancer l’aperçu.".to_owned());
                } else {
                    self.dossier.error = Some(error);
                }
            }
            Some(Ok(DossierImportMessage::Applied(Ok(report)))) => {
                self.dossier.import_rx = None;
                self.dossier.import_control = None;
                self.dossier.import_busy = false;
                self.dossier.import_status = None;
                self.dossier.import_preview = None;
                self.dossier.create_preview = None;
                self.dossier.notice = Some(format!(
                    "Import confirmé : {} projets ajoutés, {} fichiers copiés, {} artefacts inscrits dans les résultats, {} versions divergentes conservées.",
                    report.projects_added,
                    report.files_added,
                    report.artifact_count,
                    report.divergent_projects_preserved,
                ));
                self.dossier.import_report = Some(report);
                self.refresh_dossier_list();
                self.refresh_operations();
            }
            Some(Ok(DossierImportMessage::Applied(Err(error)))) => {
                self.dossier.import_rx = None;
                let cancelled = self
                    .dossier
                    .import_control
                    .as_ref()
                    .is_some_and(|control| control.cancellation_requested())
                    && error.contains("Import annulé par l’utilisateur");
                self.dossier.import_control = None;
                self.dossier.import_busy = false;
                self.dossier.import_status = None;
                if cancelled {
                    self.dossier.notice = Some("Import interrompu à la demande. Les fichiers déjà vérifiés sont conservés; confirme à nouveau l’import pour le reprendre.".to_owned());
                } else {
                    self.dossier.import_preview = None;
                    self.dossier.error = Some(error);
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
            Some(Err(TryRecvError::Disconnected)) => {
                self.dossier.import_rx = None;
                self.dossier.import_control = None;
                self.dossier.import_busy = false;
                self.dossier.import_status = None;
                self.dossier.import_preview = None;
                self.dossier.error = Some(
                    "L’import des dossiers s’est arrêté avant de transmettre son résultat."
                        .to_owned(),
                );
            }
        }
    }

    fn preview_project_dossier_creation(&mut self) {
        self.dossier.error = None;
        self.dossier.notice = None;
        self.dossier.create_preview = None;
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.dossier.error =
                Some("Choisis un projet Desktop actif avant de préparer son dossier.".to_owned());
            return;
        };
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.preview_project_dossier(&project));
        match result {
            Ok(preview) => {
                self.dossier.notice = Some(format!(
                    "Aperçu prêt : dossier {} pour « {} », lié à {}. Aucun fichier n’a encore été écrit.",
                    preview.folder_id, preview.title, preview.draft_id,
                ));
                self.dossier.create_preview = Some(preview);
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }

    fn create_project_dossier(&mut self) {
        let Some(preview) = self.dossier.create_preview.clone() else {
            return;
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == preview.project_id)
            .cloned()
        else {
            self.dossier.error = Some(
                "Le projet n’est plus dans la bibliothèque. Actualise-la puis refais l’aperçu."
                    .to_owned(),
            );
            self.dossier.create_preview = None;
            return;
        };
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| {
                store.create_project_dossier(
                    &project,
                    &preview.folder_id,
                    &preview.registry_fingerprint,
                )
            });
        match result {
            Ok(report) => {
                self.dossier.create_preview = None;
                let mut notice = format!(
                    "Dossier {} créé. La confirmation est enregistrée sous l’opération {}.",
                    report.folder_id, report.operation_id,
                );
                if let Some(warning) = report.index_cleanup_warning {
                    notice.push_str(&format!(" Avertissement : {warning}"));
                }
                self.dossier.notice = Some(notice);
                self.refresh_dossier_list();
                self.open_dossier(&report.folder_id);
            }
            Err(error) => {
                self.dossier.create_preview = None;
                self.refresh_dossier_list();
                self.dossier.error = Some(error);
            }
        }
    }

    fn open_dossier_reference(&mut self, name: &str) {
        self.dossier.error = None;
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.load_registry_document(name));
        match result {
            Ok(content) => {
                self.dossier.reference_name = name.to_owned();
                self.dossier.reference_content = content;
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }

    pub(super) fn open_dossier(&mut self, folder_id: &str) {
        self.load_dossier(folder_id, false);
    }

    fn transition_dossier_user_draft(
        drafts: &mut std::collections::HashMap<String, String>,
        current_folder_id: &str,
        current_draft: &str,
        target_folder_id: &str,
        saved_content: &str,
        discard_target_draft: bool,
    ) -> String {
        if !current_folder_id.is_empty() && current_folder_id != target_folder_id {
            drafts.insert(current_folder_id.to_owned(), current_draft.to_owned());
        } else if !current_folder_id.is_empty() && !discard_target_draft {
            drafts.insert(current_folder_id.to_owned(), current_draft.to_owned());
        }
        if discard_target_draft {
            drafts.remove(target_folder_id);
        }
        let draft = drafts
            .get(target_folder_id)
            .cloned()
            .unwrap_or_else(|| saved_content.to_owned());
        drafts.insert(target_folder_id.to_owned(), draft.clone());
        draft
    }

    fn dossier_user_draft_is_dirty(draft: &str, saved_content: &str) -> bool {
        draft != saved_content
    }

    fn request_dossier_notes_reload(&mut self) {
        let Some(view) = self.dossier.view.as_ref() else {
            return;
        };
        let folder_id = view.summary.folder_id.clone();
        let saved_content = view
            .documents
            .get("users.md")
            .map(String::as_str)
            .unwrap_or("");
        if Self::dossier_user_draft_is_dirty(&self.dossier.users_draft, saved_content) {
            self.dossier.reload_confirmation = true;
        } else {
            self.load_dossier(&folder_id, true);
        }
    }

    fn confirm_dossier_notes_reload(&mut self) {
        let folder_id = self.dossier.selected_id.clone();
        if !folder_id.is_empty() {
            self.load_dossier(&folder_id, true);
        }
    }

    fn load_dossier(&mut self, folder_id: &str, discard_target_draft: bool) {
        self.dossier.error = None;
        let current_folder_id = self.dossier.selected_id.clone();
        let current_draft = self.dossier.users_draft.clone();
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le registre des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.load(folder_id));
        match result {
            Ok(view) => {
                let loaded_folder_id = view.summary.folder_id.clone();
                let same_dossier = current_folder_id == loaded_folder_id;
                let saved_content = view
                    .documents
                    .get("users.md")
                    .map(String::as_str)
                    .unwrap_or("");
                self.dossier.users_draft = Self::transition_dossier_user_draft(
                    &mut self.dossier.users_drafts,
                    &current_folder_id,
                    &current_draft,
                    &loaded_folder_id,
                    saved_content,
                    discard_target_draft,
                );
                self.dossier.selected_id = loaded_folder_id;
                if !same_dossier {
                    self.dossier.active_document = "Info.md".to_owned();
                }
                self.dossier.conflict = None;
                self.dossier.reload_confirmation = false;
                self.dossier.view = Some(std::sync::Arc::new(view));
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }

    fn save_dossier_notes(&mut self) {
        let Some(view) = self.dossier.view.as_ref() else {
            return;
        };
        self.dossier.error = None;
        self.dossier.notice = None;
        let folder_id = view.summary.folder_id.clone();
        let expected = view.users_sha256.clone();
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le registre des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| {
                store.save_user_notes(&folder_id, &self.dossier.users_draft, &expected)
            });
        match result {
            Ok(crate::dossiers::SaveUserNotesResult::Saved { .. }) => {
                self.dossier.notice =
                    Some("users.md enregistré sans reformuler tes remarques.".to_owned());
                self.open_dossier(&folder_id);
                self.dossier.active_document = "users.md".to_owned();
            }
            Ok(crate::dossiers::SaveUserNotesResult::Conflict {
                current_content,
                current_sha256,
            }) => {
                self.dossier.conflict = Some((current_content, current_sha256));
                self.dossier.error = Some("users.md a changé depuis son ouverture. Le texte local est conservé; compare les deux versions avant de recharger.".to_owned());
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }

    fn export_dossier_copy(&mut self, file_name: &str, content: &str) {
        let destination = self.dossier.export_path.trim();
        if destination.is_empty() {
            self.dossier.error =
                Some("Indique un nouveau chemin de fichier pour enregistrer une copie.".to_owned());
            return;
        }
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le registre des dossiers n'est pas initialisé.".to_owned())
            .and_then(|store| store.export_copy(std::path::Path::new(destination), content));
        match result {
            Ok(()) => {
                self.dossier.error = None;
                self.dossier.notice =
                    Some(format!("Copie de {file_name} enregistrée : {destination}"));
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }

    pub(super) fn dossiers_module_screen(&mut self, ui: &mut egui::Ui) {
        if !self.dossier.initialized {
            self.refresh_dossier_list();
        }
        ui.heading("Dossiers et prompts");
        ui.label("Consulte les documents importés; la création prépare un dossier local pour un projet Desktop déjà lié.");
        ui.columns(2, |columns| {
        crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
            ui.heading("Dossier du projet actif");
            let active_project = self.project_catalog.projects.iter().find(|project| project.project_id == self.shell.project_id).cloned();
            let link_is_exact = active_project.as_ref().is_some_and(|project| {
                project.draft_id.as_ref().is_some_and(|draft_id| !draft_id.trim().is_empty())
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            });
            if let Some(project) = &active_project {
                ui.label(format!("{} · projectId {}", project.title, project.project_id));
                ui.label(format!("draftId {} · titre CapCut {}",
                    project.draft_id.as_deref().unwrap_or("non lié"),
                    project.capcut_title.as_deref().unwrap_or("—")));
            } else {
                ui.label("Aucun projet Desktop actif. Choisis-en un dans Projets.");
            }
            if !link_is_exact {
                ui.colored_label(crate::ui_theme::warning(ui), "Il faut une liaison CapCut persistante et des titres strictement identiques.");
            }
            if ui.add_enabled(link_is_exact && !self.dossier.import_busy, egui::Button::new("Prévisualiser le prochain dossier")).clicked() {
                self.preview_project_dossier_creation();
            }
            if let Some(preview) = self.dossier.create_preview.clone() {
                ui.separator();
                ui.strong(format!("Dossier proposé : {}", preview.folder_id));
                ui.label(format!("Titre exact : {}", preview.title));
                ui.label(format!("Liaison persistante : {} ↔ {}", preview.project_id, preview.draft_id));
                ui.label("Fichiers préparés : Info.md, plan.md, Prompts.md, users.md, Prompts/Scenes/ et Index.md.");
                ui.small("La confirmation écrit les fichiers locaux et journalise ton approbation dans Opérations. Elle ne crée ni ne modifie un projet Studio ou CapCut.");
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.dossier.import_busy, egui::Button::new("Confirmer la création locale")).clicked() { self.create_project_dossier(); }
                    if ui.button("Annuler l’aperçu").clicked() { self.dossier.create_preview = None; }
                });
            }
        });
        crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
            ui.label(egui::RichText::new("Importer les dossiers et productions de project/").strong());
            ui.label("La source reste en lecture seule. Les artefacts de production sont copiés en flux continu et ajoutés aux résultats du projet après contrôle de son identifiant et de son titre exact.");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.dossier.import_path)
                    .hint_text("C:\\Users\\...\\track_content\\project").desired_width(540.0).interactive(!self.dossier.import_busy));
                if ui.add_enabled(!self.dossier.import_busy, egui::Button::new("Prévisualiser l’import")).clicked() { self.preview_dossier_import(); }
            });
            if let Some(status) = &self.dossier.import_status {
                ui.horizontal(|ui| { ui.spinner(); ui.label(status); });
            }
            if let Some(preview) = self.dossier.import_preview.clone() {
                let same_source = preview.source_path == self.dossier.import_path.trim();
                ui.small(format!("Source en lecture seule : {}", preview.source_path));
                ui.small(format!(
                    "Empreinte {} · {} projets · {} fichiers · {} productions · {} résultats historiques · {} exécutions · {} historiques non liés · {} octets · {} nouveaux · {} divergents{}",
                    &preview.source_fingerprint[..16], preview.project_count, preview.file_count, preview.artifact_count,
                    preview.legacy_artifact_count, preview.legacy_execution_count, preview.unlinked_history_count, preview.bytes,
                    preview.new_projects, preview.divergent_projects,
                    if preview.already_imported { " · source déjà importée" } else { "" },
                ));
                if !same_source { ui.colored_label(crate::ui_theme::warning(ui), "Le chemin a changé. Recrée l’aperçu avant de confirmer."); }
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.dossier.import_busy && !preview.already_imported && same_source, egui::Button::new("Confirmer l’import")).clicked() {
                        self.apply_dossier_import();
                    }
                    if ui.add_enabled(!self.dossier.import_busy, egui::Button::new("Effacer l’aperçu")).clicked() { self.dossier.import_preview = None; }
                });
            }
            if let Some(report) = self.dossier.import_report.clone() {
                ui.small(format!("Dernier reçu {} · {} projets · {} fichiers copiés · {} productions · {} résultats historiques · {} exécutions · {} historiques non liés · {} versions à comparer{}",
                    &report.source_fingerprint[..16], report.projects_added, report.files_added, report.artifact_count,
                    report.legacy_artifact_count, report.legacy_execution_count, report.unlinked_history_count, report.divergent_projects_preserved,
                    if report.already_imported { " · déjà enregistré" } else { "" }));
                if let Some(warning) = &report.index_cleanup_warning {
                    ui.colored_label(crate::ui_theme::warning(ui), warning);
                }
            }
        });
        });
        ui.horizontal(|ui| {
            ui.label("Références de travail :");
            for (name, label) in [
                ("Index.md", "Index des projets"),
                ("AGENTS.md", "Règles de project/"),
                ("memory-index.md", "Mémoire opérationnelle"),
            ] {
                if ui.button(label).clicked() {
                    self.open_dossier_reference(name);
                }
            }
        });
        if !self.dossier.reference_name.is_empty() {
            let name = self.dossier.reference_name.clone();
            let content = self.dossier.reference_content.clone();
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&name).strong());
                    if ui.button("Copier").clicked() {
                        ui.ctx().copy_text(content.clone());
                    }
                    if ui
                        .add_enabled(
                            !self.dossier.import_busy,
                            egui::Button::new("Enregistrer une copie"),
                        )
                        .clicked()
                    {
                        self.export_dossier_copy(&name, &content);
                    }
                    if ui.button("Fermer").clicked() {
                        self.dossier.reference_name.clear();
                    }
                });
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut content.as_str())
                                .interactive(false)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        }
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.dossier.search)
                    .hint_text("identifiant, titre, type")
                    .desired_width(300.0),
            );
            ui.checkbox(&mut self.dossier.group_by_type, "Trier par type");
            if ui.button("Actualiser les dossiers").clicked() {
                self.refresh_dossier_list();
            }
        });
        let query = self.dossier.search.trim().to_lowercase();
        let mut entries: Vec<_> = self
            .dossier
            .entries
            .iter()
            .filter(|entry| {
                query.is_empty()
                    || entry.folder_id.to_lowercase().contains(&query)
                    || entry.title.to_lowercase().contains(&query)
                    || entry.content_type.to_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        if self.dossier.group_by_type {
            entries.sort_by(|left, right| {
                left.content_type
                    .to_lowercase()
                    .cmp(&right.content_type.to_lowercase())
                    .then_with(|| left.folder_id.len().cmp(&right.folder_id.len()))
                    .then_with(|| left.folder_id.cmp(&right.folder_id))
            });
        }
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(format!("Dossiers locaux · {} résultat(s)", entries.len()));
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for entry in &entries {
                        let kind = if entry.content_type.is_empty() {
                            "type à confirmer"
                        } else {
                            entry.content_type.as_str()
                        };
                        if ui
                            .selectable_label(
                                self.dossier.selected_id == entry.folder_id,
                                format!(
                                    "{} · {} · {} · {}",
                                    entry.folder_id,
                                    entry.title,
                                    kind,
                                    if self.dossier.group_by_type {
                                        "type"
                                    } else {
                                        "identifiant"
                                    }
                                ),
                            )
                            .clicked()
                        {
                            self.open_dossier(&entry.folder_id);
                        }
                    }
                });
        });

        if let Some(error) = &self.dossier.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.dossier.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        let Some(view) = self.dossier.view.clone() else {
            if entries.is_empty() && self.dossier.error.is_none() {
                ui.label("Aucun dossier numérique n'est disponible dans project/.");
            } else {
                ui.label("Sélectionne un dossier pour consulter ses documents.");
            }
            return;
        };
        ui.add_space(8.0);
        ui.heading(format!(
            "{} · {}",
            view.summary.folder_id, view.summary.title
        ));
        ui.small(format!(
            "Type : {}",
            if view.summary.content_type.is_empty() {
                "à confirmer"
            } else {
                view.summary.content_type.as_str()
            }
        ));
        ui.horizontal_wrapped(|ui| {
            for name in ["Info.md", "plan.md", "Prompts.md", "users.md"] {
                if ui
                    .selectable_label(self.dossier.active_document == name, name)
                    .clicked()
                {
                    self.dossier.active_document = name.to_owned();
                    self.dossier.conflict = None;
                    self.dossier.reload_confirmation = false;
                }
            }
            for prompt in &view.prompt_files {
                let id = format!("prompt:{}", prompt.file_name);
                if ui
                    .selectable_label(
                        self.dossier.active_document == id,
                        format!(
                            "{} · {}",
                            if prompt.is_scene { "Scène" } else { "Prompt" },
                            prompt.title
                        ),
                    )
                    .clicked()
                {
                    self.dossier.active_document = id;
                    self.dossier.conflict = None;
                    self.dossier.reload_confirmation = false;
                }
            }
        });

        let prompt = self
            .dossier
            .active_document
            .strip_prefix("prompt:")
            .and_then(|name| view.prompt_files.iter().find(|file| file.file_name == name));
        let file_name = prompt
            .map(|file| file.file_name.clone())
            .unwrap_or_else(|| self.dossier.active_document.clone());
        let mut content = if self.dossier.active_document == "users.md" {
            self.dossier.users_draft.clone()
        } else if let Some(prompt) = prompt {
            prompt.content.clone()
        } else {
            view.documents
                .get(&self.dossier.active_document)
                .cloned()
                .unwrap_or_default()
        };
        ui.horizontal(|ui| {
            if ui.button("Copier le document").clicked() {
                ui.ctx().copy_text(content.clone());
            }
            ui.label("Copie locale");
            ui.add(
                egui::TextEdit::singleline(&mut self.dossier.export_path)
                    .hint_text("C:\\Users\\...\\Desktop\\nom-du-fichier.md")
                    .desired_width(390.0),
            );
            if ui
                .add_enabled(
                    !self.dossier.import_busy,
                    egui::Button::new("Enregistrer une copie"),
                )
                .clicked()
            {
                self.export_dossier_copy(&file_name, &content);
            }
        });
        if self.dossier.active_document == "users.md" {
            ui.label("Écris tes remarques avec tes mots. L'application les conserve telles quelles et vérifie l'empreinte avant la sauvegarde.");
            ui.add(
                egui::TextEdit::multiline(&mut self.dossier.users_draft)
                    .desired_rows(16)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.dossier.import_busy,
                        egui::Button::new("Enregistrer users.md"),
                    )
                    .clicked()
                {
                    self.save_dossier_notes();
                }
                if ui
                    .add_enabled(
                        !self.dossier.import_busy,
                        egui::Button::new("Recharger la version enregistrée"),
                    )
                    .clicked()
                {
                    self.request_dossier_notes_reload();
                }
                ui.label(format!(
                    "{} / 100 000 octets",
                    self.dossier.users_draft.len()
                ));
            });
            if self.dossier.reload_confirmation {
                let mut confirm_reload = false;
                let mut keep_editing = false;
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Cette saisie diffère de users.md enregistré. La recharger effacera ce brouillon.",
                    );
                    ui.horizontal(|ui| {
                        confirm_reload = ui.button("Abandonner ma saisie et recharger").clicked();
                        keep_editing = ui.button("Garder ma saisie").clicked();
                    });
                });
                if keep_editing {
                    self.dossier.reload_confirmation = false;
                } else if confirm_reload {
                    self.confirm_dossier_notes_reload();
                }
            }
            if let Some((remote, _)) = &self.dossier.conflict {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Version actuellement enregistrée (lecture seule)",
                    );
                    egui::ScrollArea::vertical()
                        .max_height(150.0)
                        .show(ui, |ui| {
                            ui.monospace(remote);
                        });
                    if ui.button("Copier ma saisie locale").clicked() {
                        ui.ctx().copy_text(self.dossier.users_draft.clone());
                    }
                });
            }
        } else {
            if self.dossier.active_document == "plan.md" {
                let steps = content
                    .lines()
                    .filter(|line| line.trim_start().starts_with("- ["))
                    .count();
                let done = content
                    .lines()
                    .filter(|line| {
                        line.trim_start().starts_with("- [x]")
                            || line.trim_start().starts_with("- [X]")
                    })
                    .count();
                ui.label(format!(
                    "Progression consignée dans le plan : {done} / {steps} cases cochées"
                ));
            }
            egui::ScrollArea::vertical()
                .max_height(390.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut content)
                            .interactive(false)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
        }
        for revision in &view.revisions {
            let alternate = self
                .dossier
                .active_document
                .strip_prefix("prompt:")
                .and_then(|name| {
                    revision
                        .prompt_files
                        .iter()
                        .find(|file| file.file_name == name)
                        .map(|file| file.content.clone())
                })
                .or_else(|| {
                    revision
                        .documents
                        .get(&self.dossier.active_document)
                        .cloned()
                });
            let Some(alternate) = alternate else {
                continue;
            };
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Version importée à comparer · {}",
                        revision.source_fingerprint
                    ))
                    .strong(),
                );
                ui.small(format!(
                    "Document : {file_name} · la version active reste inchangée."
                ));
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut alternate.as_str())
                                .interactive(false)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
                if ui.button("Copier cette version").clicked() {
                    ui.ctx().copy_text(alternate.clone());
                }
                if ui.button("Exporter cette version").clicked() {
                    self.export_dossier_copy(&format!("{file_name} · revision"), &alternate);
                }
            });
        }
    }
}

#[cfg(test)]
mod dossier_user_draft_transition_tests {
    use super::TrackContentApp;
    use std::collections::HashMap;

    #[test]
    fn switching_dossiers_keeps_each_users_draft() {
        let mut drafts = HashMap::new();
        let second = TrackContentApp::transition_dossier_user_draft(
            &mut drafts,
            "00000001",
            "remarque locale du premier dossier",
            "00000002",
            "texte enregistré du second dossier",
            false,
        );
        assert_eq!(second, "texte enregistré du second dossier");

        let first = TrackContentApp::transition_dossier_user_draft(
            &mut drafts,
            "00000002",
            "brouillon du second dossier",
            "00000001",
            "texte enregistré du premier dossier",
            false,
        );
        assert_eq!(first, "remarque locale du premier dossier");
        assert_eq!(
            drafts.get("00000002").unwrap(),
            "brouillon du second dossier"
        );
    }

    #[test]
    fn reloading_requires_confirmation_only_for_changed_text() {
        assert!(!TrackContentApp::dossier_user_draft_is_dirty(
            "même texte",
            "même texte"
        ));
        assert!(TrackContentApp::dossier_user_draft_is_dirty(
            "saisie locale",
            "version enregistrée"
        ));
    }

    #[test]
    fn confirmed_reload_replaces_only_the_target_dossier_draft() {
        let mut drafts = HashMap::from([
            ("00000001".to_owned(), "brouillon à abandonner".to_owned()),
            ("00000002".to_owned(), "autre brouillon conservé".to_owned()),
        ]);
        let reloaded = TrackContentApp::transition_dossier_user_draft(
            &mut drafts,
            "00000001",
            "brouillon à abandonner",
            "00000001",
            "version enregistrée fraîche",
            true,
        );
        assert_eq!(reloaded, "version enregistrée fraîche");
        assert_eq!(
            drafts.get("00000001").unwrap(),
            "version enregistrée fraîche"
        );
        assert_eq!(drafts.get("00000002").unwrap(), "autre brouillon conservé");
    }
}
