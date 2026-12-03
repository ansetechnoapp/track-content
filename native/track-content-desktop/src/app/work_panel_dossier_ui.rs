//! Compact presentation of canonical project dossiers in the shared dock.

use super::{TrackContentApp, egui};

/// Persisted egui key that tracks which project the dock already synchronised.
const PROJECT_CONTEXT_ID: &str = "work-panel-dossier-project-context";

fn dossier_users_document_active(active_document: &str) -> bool {
    active_document == "users.md"
}

fn dossier_preview_matches_active_project(preview_project_id: &str, active_project_id: &str) -> bool {
    preview_project_id == active_project_id
}

#[cfg(test)]
mod tests {
    use super::{dossier_preview_matches_active_project, dossier_users_document_active};

    #[test]
    fn save_shortcut_is_scoped_to_the_editable_users_document() {
        assert!(dossier_users_document_active("users.md"));
        assert!(!dossier_users_document_active("Info.md"));
        assert!(!dossier_users_document_active("plan.md"));
        assert!(!dossier_users_document_active("Prompts.md"));
        assert!(!dossier_users_document_active("prompt:scene-01.md"));
    }

    #[test]
    fn dossier_creation_preview_is_scoped_to_the_active_project() {
        assert!(dossier_preview_matches_active_project("project-a", "project-a"));
        assert!(!dossier_preview_matches_active_project("project-a", "project-b"));
    }
}

impl TrackContentApp {
    pub(super) fn work_panel_dossier_contents(&mut self, ui: &mut egui::Ui) {
        self.initialize_work_panel_dossiers();

        let ctx = ui.ctx().clone();
        let active_project_id = self.shell.project_id.clone();
        let active_registry_project = self
            .project_catalog
            .registry_projects
            .iter()
            .find(|project| project.project_id == active_project_id && !project.archived)
            .cloned();
        let project_context_id = egui::Id::new(PROJECT_CONTEXT_ID);
        let previous_project_id =
            ctx.data_mut(|data| data.get_persisted::<String>(project_context_id));
        let project_changed = previous_project_id.as_deref() != Some(active_project_id.as_str());
        if project_changed {
            self.dossier.create_preview = None;
            self.dossier.error = None;
            self.dossier.notice = None;
            let linked_folder_id = active_registry_project
                .as_ref()
                .filter(|project| {
                    self.dossier
                        .entries
                        .iter()
                        .any(|entry| entry.folder_id == project.folder_id)
                })
                .map(|project| project.folder_id.clone());
            let current_view_is_target = linked_folder_id.as_ref().is_some_and(|folder_id| {
                self.dossier.selected_id == *folder_id
                    && self
                        .dossier
                        .view
                        .as_ref()
                        .is_some_and(|view| view.summary.folder_id == *folder_id)
            });
            if !current_view_is_target {
                self.cache_and_clear_work_panel_dossier();
                if let Some(folder_id) = linked_folder_id {
                    let _ = self.work_panel_open_dossier(&folder_id, false, None);
                }
            }
            ctx.data_mut(|data| {
                data.insert_persisted(project_context_id, active_project_id.clone())
            });
        }

        let save_shortcut = dossier_users_document_active(&self.dossier.active_document)
            && ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::COMMAND, egui::Key::S)
                    || input.consume_key(egui::Modifiers::CTRL, egui::Key::S)
            });

        egui::ScrollArea::vertical()
            .id_salt("work-panel-dossier")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.heading("Dossier & Prompts");
                if let Some(project) = active_registry_project.as_ref() {
                    ui.small(format!(
                        "Projet actif · {} · projectId {}",
                        project.title, project.project_id
                    ));
                } else {
                    ui.small("Aucun projet Desktop actif lié au registre.");
                }

                if self
                    .dossier
                    .view
                    .as_ref()
                    .is_some_and(|view| view.documents.contains_key("plan.md"))
                {
                    ui.add_enabled(
                        false,
                        egui::Button::new("Lancer la coordination agent (plan.md)"),
                    )
                    .on_hover_text(
                        "Aucun flux natif ne consomme encore plan.md pour lancer cette coordination.",
                    );
                    ui.small(
                        "Aucun flux natif ne consomme encore plan.md pour lancer cette coordination.",
                    );
                }

                self.work_panel_project_dossier_creation(ui);
                self.work_panel_dossier_picker(ui);

                if let Some(error) = &self.dossier.error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                    if ui.button("Réessayer la lecture des dossiers").clicked() {
                        self.dossier.initialized = false;
                    }
                }
                if let Some(notice) = &self.dossier.notice {
                    ui.colored_label(crate::ui_theme::success(ui), notice);
                }

                if let Some(view) = self.dossier.view.clone() {
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "project/{} · {}",
                            view.summary.folder_id, view.summary.title
                        ))
                        .strong(),
                    );
                    ui.small(format!(
                        "Type : {} · dossier canonique project/{}/",
                        if view.summary.content_type.is_empty() {
                            "à confirmer"
                        } else {
                            view.summary.content_type.as_str()
                        },
                        view.summary.folder_id,
                    ));
                    self.dossier_google_drive_section(
                        ui,
                        &view.summary.folder_id,
                        &view.summary.title,
                    );
                    ui.add_space(4.0);
                    self.work_panel_dossier_documents(ui, &view, save_shortcut);
                } else if self.dossier.error.is_none() {
                    ui.label(
                        "Sélectionne un dossier pour consulter Info.md, plan.md, les prompts ou users.md.",
                    );
                }
            });
    }

    /// Records the active project as already synchronised so an explicit dossier
    /// selection is not replaced by the linked one on the next frame.
    pub(super) fn mark_work_panel_dossier_project_context(&self, ctx: &egui::Context) {
        let project_id = self.shell.project_id.clone();
        ctx.data_mut(|data| {
            data.insert_persisted(egui::Id::new(PROJECT_CONTEXT_ID), project_id)
        });
    }

    pub(super) fn initialize_work_panel_dossiers(&mut self) {
        if self.dossier.initialized {
            return;
        }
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
        self.dossier.initialized = true;
        self.refresh_work_panel_dossier_entries();
    }

    fn refresh_work_panel_dossier_entries(&mut self) {
        let Some(store) = self.dossier.store.as_ref() else {
            return;
        };
        match store.list() {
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

    fn work_panel_dossier_picker(&mut self, ui: &mut egui::Ui) {
        let entries = self.dossier.entries.clone();
        let selected_label = self
            .dossier
            .view
            .as_ref()
            .map(|view| format!("{} · {}", view.summary.folder_id, view.summary.title))
            .unwrap_or_else(|| "Choisir un dossier".to_owned());
        let mut selected_id = self.dossier.selected_id.clone();
        egui::ComboBox::from_id_salt("work-panel-dossier-selection")
            .selected_text(selected_label)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                for entry in &entries {
                    ui.selectable_value(
                        &mut selected_id,
                        entry.folder_id.clone(),
                        format!("{} · {}", entry.folder_id, entry.title),
                    );
                }
            });
        if selected_id != self.dossier.selected_id && !selected_id.is_empty() {
            let _ = self.work_panel_open_dossier(&selected_id, false, None);
        }
        if ui.small_button("Actualiser les dossiers").clicked() {
            self.refresh_work_panel_dossier_entries();
        }
    }

    fn work_panel_dossier_documents(
        &mut self,
        ui: &mut egui::Ui,
        view: &crate::dossiers::DossierView,
        save_shortcut: bool,
    ) {
        let mut save_clicked = false;
        let mut active_document = self.dossier.active_document.clone();
        ui.horizontal_wrapped(|ui| {
            for name in ["Info.md", "plan.md", "Prompts.md", "users.md"] {
                if ui.selectable_label(active_document == name, name).clicked() {
                    active_document = name.to_owned();
                }
            }
            for prompt in &view.prompt_files {
                let id = format!("prompt:{}", prompt.file_name);
                if ui
                    .selectable_label(
                        active_document == id,
                        format!(
                            "{} · {}",
                            if prompt.is_scene { "Scène" } else { "Prompt" },
                            prompt.title
                        ),
                    )
                    .clicked()
                {
                    active_document = id;
                }
            }
        });
        if active_document != self.dossier.active_document {
            self.dossier.active_document = active_document;
            self.dossier.conflict = None;
            self.dossier.reload_confirmation = false;
        }

        let prompt = self
            .dossier
            .active_document
            .strip_prefix("prompt:")
            .and_then(|name| view.prompt_files.iter().find(|file| file.file_name == name));
        let file_name = prompt
            .map(|prompt| prompt.file_name.clone())
            .unwrap_or_else(|| self.dossier.active_document.clone());
        let content = if self.dossier.active_document == "users.md" {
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
            if self.dossier.active_document == "users.md" {
                ui.small("Ctrl+S pour enregistrer");
            } else {
                ui.small(file_name);
            }
        });

        if self.dossier.active_document == "users.md" {
            ui.label("Écris tes remarques avec tes mots. La sauvegarde vérifie que users.md n’a pas changé depuis son ouverture.");
            ui.add(
                egui::TextEdit::multiline(&mut self.dossier.users_draft)
                    .desired_rows(12)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        true,
                        egui::Button::new("Enregistrer users.md"),
                    )
                    .clicked()
                {
                    save_clicked = true;
                }
                if ui
                    .add_enabled(
                        true,
                        egui::Button::new("Recharger la version enregistrée"),
                    )
                    .clicked()
                {
                    let saved = view
                        .documents
                        .get("users.md")
                        .map(String::as_str)
                        .unwrap_or_default();
                    if self.dossier.users_draft == saved {
                        let _ = self.work_panel_open_dossier(&view.summary.folder_id, true, None);
                    } else {
                        self.dossier.reload_confirmation = true;
                    }
                }
            });
            if self.dossier.reload_confirmation {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Cette saisie diffère de users.md enregistré. La recharger effacera ce brouillon.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Abandonner ma saisie et recharger").clicked() {
                        let _ = self.work_panel_open_dossier(&view.summary.folder_id, true, None);
                    }
                    if ui.button("Garder ma saisie").clicked() {
                        self.dossier.reload_confirmation = false;
                    }
                });
            }
            if let Some((remote, _)) = &self.dossier.conflict {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Version actuellement enregistrée (lecture seule)",
                    );
                    egui::ScrollArea::vertical()
                        .max_height(130.0)
                        .show(ui, |ui| ui.monospace(remote));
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
                ui.small(format!(
                    "Progression du plan · {done} / {steps} étapes cochées"
                ));
            }
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut content.as_str())
                            .interactive(false)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
        }

        if dossier_users_document_active(&self.dossier.active_document)
            && (save_shortcut || save_clicked)
        {
            self.save_dossier_user_notes_from_dock();
        }
    }

    fn work_panel_project_dossier_creation(&mut self, ui: &mut egui::Ui) {
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_is_exact = active_project.as_ref().is_some_and(|project| {
            project
                .draft_id
                .as_ref()
                .is_some_and(|draft_id| !draft_id.trim().is_empty())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        let create_preview_matches_active_project = self
            .dossier
            .create_preview
            .as_ref()
            .is_some_and(|preview| {
                dossier_preview_matches_active_project(
                    &preview.project_id,
                    &self.shell.project_id,
                )
            })
            && link_is_exact;

        ui.collapsing("Créer le dossier canonique du projet actif", |ui| {
            if let Some(project) = &active_project {
                ui.small(format!(
                    "{} · projectId {} · draftId {}",
                    project.title,
                    project.project_id,
                    project.draft_id.as_deref().unwrap_or("non lié"),
                ));
            } else {
                ui.label("Choisis un projet Desktop actif avant de préparer son dossier.");
            }
            if !link_is_exact {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "La liaison CapCut doit être persistante et son titre identique au titre du projet.",
                );
            }
            if ui
                .add_enabled(
                    link_is_exact,
                    egui::Button::new("Prévisualiser le prochain dossier"),
                )
                .clicked()
            {
                self.preview_project_dossier_from_dock();
            }
            if let Some(preview) = self.dossier.create_preview.clone() {
                ui.separator();
                ui.label(format!(
                    "Dossier proposé : {} · {}",
                    preview.folder_id, preview.title
                ));
                ui.small(format!(
                    "Liaison persistante : {} ↔ {}",
                    preview.project_id, preview.draft_id
                ));
                ui.small("La confirmation crée uniquement le dossier local et journalise ton approbation.");
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            create_preview_matches_active_project,
                            egui::Button::new("Confirmer la création locale"),
                        )
                        .clicked()
                    {
                        self.create_project_dossier_from_dock();
                    }
                    if ui.button("Annuler l’aperçu").clicked() {
                        self.dossier.create_preview = None;
                    }
                });
            }
        });
    }

    fn preview_project_dossier_from_dock(&mut self) {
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
        match self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n’est pas initialisé.".to_owned())
            .and_then(|store| store.preview_project_dossier(&project))
        {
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

    fn create_project_dossier_from_dock(&mut self) {
        let Some(preview) = self.dossier.create_preview.clone() else {
            return;
        };
        if !dossier_preview_matches_active_project(
            &preview.project_id,
            &self.shell.project_id,
        ) {
            self.dossier.create_preview = None;
            self.dossier.error = Some(
                "Le projet actif a changé depuis l’aperçu. Refais l’aperçu avant de confirmer."
                    .to_owned(),
            );
            return;
        }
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
        match self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le stockage local des dossiers n’est pas initialisé.".to_owned())
            .and_then(|store| {
                store.create_project_dossier(
                    &project,
                    &preview.folder_id,
                    &preview.registry_fingerprint,
                )
            }) {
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
                self.refresh_work_panel_dossier_entries();
                let _ = self.work_panel_open_dossier(&report.folder_id, false, None);
            }
            Err(error) => {
                self.dossier.create_preview = None;
                self.refresh_work_panel_dossier_entries();
                self.dossier.error = Some(error);
            }
        }
    }

    pub(super) fn work_panel_open_dossier(
        &mut self,
        folder_id: &str,
        discard_target_draft: bool,
        active_document: Option<&str>,
    ) -> Result<(), String> {
        self.dossier.error = None;
        let current_folder_id = self.dossier.selected_id.clone();
        let current_draft = self.dossier.users_draft.clone();
        let view = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le registre des dossiers n’est pas initialisé.".to_owned())
            .and_then(|store| store.load(folder_id))
            .map_err(|error| {
                self.dossier.error = Some(error.clone());
                error
            })?;
        if let Some(document) = active_document {
            if !view.has_document(document) {
                let error = format!("Le document {document} n’existe pas dans ce dossier.");
                self.dossier.error = Some(error.clone());
                return Err(error);
            }
        }
        let loaded_folder_id = view.summary.folder_id.clone();
        let saved_content = view
            .documents
            .get("users.md")
            .map(String::as_str)
            .unwrap_or("");
        if !current_folder_id.is_empty()
            && (current_folder_id != loaded_folder_id || !discard_target_draft)
        {
            self.dossier
                .users_drafts
                .insert(current_folder_id.clone(), current_draft);
        }
        if discard_target_draft {
            self.dossier.users_drafts.remove(&loaded_folder_id);
        }
        let draft = self
            .dossier
            .users_drafts
            .get(&loaded_folder_id)
            .cloned()
            .unwrap_or_else(|| saved_content.to_owned());
        self.dossier
            .users_drafts
            .insert(loaded_folder_id.clone(), draft.clone());
        self.dossier.users_draft = draft;
        self.dossier.selected_id = loaded_folder_id.clone();
        if let Some(document) = active_document {
            self.dossier.active_document = document.to_owned();
        } else if current_folder_id != loaded_folder_id {
            self.dossier.active_document = "Info.md".to_owned();
        }
        self.dossier.conflict = None;
        self.dossier.reload_confirmation = false;
        self.dossier.view = Some(std::sync::Arc::new(view));
        Ok(())
    }

    fn cache_and_clear_work_panel_dossier(&mut self) {
        if !self.dossier.selected_id.is_empty() {
            self.dossier.users_drafts.insert(
                self.dossier.selected_id.clone(),
                self.dossier.users_draft.clone(),
            );
        }
        self.dossier.selected_id.clear();
        self.dossier.view = None;
        self.dossier.users_draft.clear();
        self.dossier.active_document = "Info.md".to_owned();
        self.dossier.conflict = None;
        self.dossier.reload_confirmation = false;
    }

    fn save_dossier_user_notes_from_dock(&mut self) {
        let Some(view) = self.dossier.view.as_ref() else {
            return;
        };
        let folder_id = view.summary.folder_id.clone();
        let expected_sha256 = view.users_sha256.clone();
        let draft = self.dossier.users_draft.clone();
        self.dossier.error = None;
        self.dossier.notice = None;
        let result = self
            .dossier
            .store
            .as_ref()
            .ok_or_else(|| "Le registre des dossiers n’est pas initialisé.".to_owned())
            .and_then(|store| store.save_user_notes(&folder_id, &draft, &expected_sha256));

        match result {
            Ok(crate::dossiers::SaveUserNotesResult::Saved { .. }) => {
                self.dossier.notice =
                    Some("users.md enregistré sans reformuler tes remarques.".to_owned());
                let _ = self.work_panel_open_dossier(&folder_id, false, None);
                self.dossier.active_document = "users.md".to_owned();
            }
            Ok(crate::dossiers::SaveUserNotesResult::Conflict {
                current_content,
                current_sha256,
            }) => {
                self.dossier.conflict = Some((current_content, current_sha256));
                self.dossier.error = Some(
                    "users.md a changé depuis son ouverture. Le texte local est conservé; compare les deux versions avant de recharger."
                        .to_owned(),
                );
            }
            Err(error) => self.dossier.error = Some(error),
        }
    }
}
