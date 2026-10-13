//! Small browser controls in the existing Sites toolbar.
use super::{FlowBrowser, controller};
use eframe::egui;

fn select_media_button(
    ui: &mut egui::Ui,
    ready: bool,
    has_project: bool,
    picking: bool,
    recovery_pending: bool,
) -> bool {
    ui.add_enabled(
        ready && has_project && !recovery_pending,
        egui::Button::new("Sélectionner les médias")
            .small()
            .selected(picking),
    )
        .on_hover_text(
            if picking {
                "La sélection est active. Clique à nouveau pour la mettre en pause; les médias retenus seront conservés."
            } else {
                "Clique ensuite sur les vignettes Flow; un contour vert indique chaque média retenu."
            },
        )
        .clicked()
}

fn import_media_button(
    ui: &mut egui::Ui,
    ready: bool,
    selected: usize,
    has_project: bool,
    recovery_pending: bool,
) -> bool {
    ui.add_enabled(
        ready && (selected > 0 || recovery_pending) && has_project,
        egui::Button::new(if recovery_pending {
            "Vérifier l’import".to_owned()
        } else {
            format!("Importer ({selected})")
        })
        .small(),
    )
    .on_hover_text(if recovery_pending {
        "Reprend la vérification et le rattachement du même identifiant d’import."
    } else {
        "Enregistre les médias sélectionnés dans le projet cible."
    })
    .clicked()
}

impl FlowBrowser {
    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_flow_toolbar(&mut self) {
        self.controlled = true;
        self.status = "Aperçu isolé de la barre Flow · aucun navigateur Flow connecté.".to_owned();
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_controlled(&mut self) {
        // The dock diagnostic uses only its loopback fixture and an isolated
        // profile, so exercise the same controlled UI as the media workflow.
        self.controlled = true;
    }

    #[cfg(test)]
    pub(in crate::sites) fn set_ui_test_controlled(&mut self) {
        self.controlled = true;
    }

    /// Add the media buttons in right-to-left order inside the compact dock's
    /// address row: Importer, then Sélectionner, so they read left-to-right
    /// after Aller.
    pub fn media_toolbar_buttons_rtl_ui(&mut self, ui: &mut egui::Ui) {
        self.media_buttons_ui(ui, true);
    }

    /// Keep the two Flow commands together when placed after the address field.
    pub fn media_toolbar_buttons_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.media_buttons_ui(ui, false));
    }

    pub fn controls_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| self.media_toolbar_buttons_ui(ui));
        self.controls_status_ui(ui);
    }

    pub fn controls_status_ui(&mut self, ui: &mut egui::Ui) {
        if self
            .closing_started
            .is_some_and(|started| started.elapsed() > super::STARTUP_TIMEOUT)
            && ui.button("Réessayer la fermeture CEF").clicked()
            && let Err(error) = self.retry_close_transition()
        {
            self.status = error;
        }
        let ready = self.controls_ready() && !self.resume_picker_after_mode_switch;
        let picking = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.picking());
        let selected = self
            .controller
            .as_ref()
            .map(|controller| controller.state.phase.selected())
            .unwrap_or(0);

        if let Some(project) = self.project.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Projet cible : {}", project.title));
                if ui.small_button("Médias du projet").clicked() {
                    let operation_id = self
                        .controller
                        .as_ref()
                        .and_then(|controller| controller.state.import_report.as_ref())
                        .filter(|report| report.project_id == project.project_id)
                        .map(|report| report.operation_id.clone());
                    self.project_media_request = Some((project.project_id.clone(), operation_id));
                }
            });
        } else {
            if ui.button("Choisir un projet").clicked() {
                self.project_selection_request = true;
            }
            ui.small("Les médias seront rattachés au projet actif dans Track Content.");
        }

        if !self.controlled {
            ui.small("Ouvre Flow dans cette page, puis clique sur « Sélectionner les médias ». La première activation prépare le navigateur automatiquement.");
        } else if !ready {
            match self
                .controller
                .as_ref()
                .map(|controller| &controller.state.phase)
            {
                Some(controller::Phase::PreparingSelection) => {
                    ui.small("Préparation de la sélection…");
                }
                Some(controller::Phase::PausingSelection { .. }) => {
                    ui.small("Mise en pause de la sélection…");
                }
                Some(controller::Phase::Importing { current, total }) if *total > 0 => {
                    ui.small(format!("Import du média {current} sur {total}…"));
                }
                Some(controller::Phase::Verifying) => {
                    ui.small("Vérification des fichiers enregistrés…");
                }
                _ => {
                    ui.small("Préparation du navigateur et de la sélection…");
                }
            }
        } else if picking {
            ui.small("Sélection active · clique sur les médias Flow; re-clique sur « Sélectionner les médias » pour mettre en pause. L’import est disponible dès maintenant.");
        } else if self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.pending_import.is_some())
        {
            ui.small("L’import attend une vérification. Le projet et la sélection restent conservés jusqu’à sa confirmation.");
        } else if matches!(
            self.controller
                .as_ref()
                .map(|controller| &controller.state.phase),
            Some(controller::Phase::Failed { .. })
        ) {
            ui.small("L’opération a échoué. Aucun succès n’est annoncé; consulte le détail ou relance après vérification.");
        } else if selected > 0 {
            ui.small(format!(
                "Sélection en pause · {selected} média(s) conservé(s) · clique sur « Importer » pour les ajouter au projet."
            ));
        } else {
            ui.small("Clique sur « Sélectionner les médias », puis sur les vignettes Flow. Le contour vert et le compteur confirment les choix.");
        }

        if let Some(controller) = &self.controller {
            if !controller.state.notice.is_empty() {
                ui.small(&controller.state.notice);
            }
            if let Some(error) = &controller.state.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        }
        self.pending_import_ui(ui);
        self.import_report_ui(ui);
        ui.small(&self.status);
    }

    fn pending_import_ui(&mut self, ui: &mut egui::Ui) {
        let Some(controller) = self.controller.as_ref() else {
            return;
        };
        if controller.state.phase.import_in_progress() {
            return;
        }
        let Some(pending) = controller.state.pending_import.clone() else {
            return;
        };
        let can_release_project = controller.state.error.is_some();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.strong("Reprise de l’import en attente");
            ui.small(format!(
                "Opération {} · projet {}",
                pending.operation_id, pending.project_id
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Reprendre la vérification").clicked()
                    && let (Some(controller), Some(project)) =
                        (self.controller.as_mut(), self.project.as_ref())
                    && project.project_id == pending.project_id
                    && let Err(error) = controller.send(controller::Command::Reverify {
                        project: project.clone(),
                        operation_id: pending.operation_id.clone(),
                    })
                {
                    self.status = error;
                }
                if ui
                    .add_enabled(
                        std::path::Path::new(&pending.directory).is_dir(),
                        egui::Button::new("Afficher le dossier conservé"),
                    )
                    .clicked()
                    && let Err(error) = std::process::Command::new("explorer.exe")
                        .arg(&pending.directory)
                        .spawn()
                {
                    self.status = format!("Impossible d’afficher le dossier d’import : {error}");
                }
                if can_release_project && ui.button("Libérer le projet").clicked() {
                    if let Some(controller) = self.controller.as_mut() {
                        controller.state.pending_import = None;
                    }
                    self.status = format!(
                        "Reprise abandonnée · fichiers et reçu conservés dans {} · rattachement non confirmé.",
                        pending.directory
                    );
                }
            });
            if can_release_project {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Rattachement non confirmé. Libérer le projet conserve le reçu et les fichiers sur disque.",
                );
            }
            ui.monospace(&pending.directory);
        });
    }

    fn import_report_ui(&mut self, ui: &mut egui::Ui) {
        let Some(report) = self
            .controller
            .as_ref()
            .and_then(|controller| controller.state.import_report.clone())
        else {
            return;
        };
        if self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.busy())
        {
            return;
        }
        let verified_count = report
            .artifacts
            .iter()
            .filter(|item| {
                item.verification.present
                    && item.verification.size_matches
                    && item.verification.hash_matches
                    && item.verification.project_reference_matches
                    && item.verification.error.is_none()
            })
            .count();
        crate::ui_theme::workspace_panel(ui, |ui| {
            if report.verified && report.failed_count == 0 {
                ui.colored_label(
                    crate::ui_theme::success(ui),
                    format!(
                        "{} médias enregistrés et vérifiés dans « {} »",
                        report.saved_count, report.project_title
                    ),
                );
            } else if report.saved_count > 0 {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    format!(
                        "Import partiel · {verified_count} média(s) vérifié(s), {} échec(s) dans « {} »",
                        report.failed_count, report.project_title
                    ),
                );
            } else {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    format!(
                        "Aucun média n’a été enregistré dans « {} »",
                        report.project_title
                    ),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if report.saved_count > 0
                    && ui
                        .button(format!("Voir les {} médias", report.saved_count))
                        .clicked()
                {
                    self.project_media_request =
                        Some((report.project_id.clone(), Some(report.operation_id.clone())));
                }
                if std::path::PathBuf::from(&report.directory).is_dir()
                    && ui.button("Afficher le dossier").clicked()
                    && let Err(error) = std::process::Command::new("explorer.exe")
                        .arg(&report.directory)
                        .spawn()
                {
                    self.status = format!("Impossible d’afficher le dossier d’import : {error}");
                }
                if ui.button("Voir les détails").clicked() {
                    self.show_report_details = !self.show_report_details;
                }
                let retry_indexes = report
                    .failures
                    .iter()
                    .filter(|failure| failure.selection_index > 0)
                    .map(|failure| failure.selection_index)
                    .collect::<Vec<_>>();
                if !retry_indexes.is_empty()
                    && ui
                        .button(format!("Réessayer les {} échecs", retry_indexes.len()))
                        .clicked()
                    && let (Some(controller), Some(project)) =
                        (self.controller.as_mut(), self.project.as_ref())
                    && let Err(error) = controller.send(controller::Command::RetryImport {
                        project: project.clone(),
                        operation_id: report.operation_id.clone(),
                        selection_indexes: retry_indexes,
                    })
                {
                    self.status = error;
                }
                let needs_reverification = report.artifacts.iter().any(|item| {
                    !item.verification.present
                        || !item.verification.hash_matches
                        || !item.verification.project_reference_matches
                });
                if needs_reverification
                    && ui.button("Vérifier à nouveau").clicked()
                    && let (Some(controller), Some(project)) =
                        (self.controller.as_mut(), self.project.as_ref())
                    && let Err(error) = controller.send(controller::Command::Reverify {
                        project: project.clone(),
                        operation_id: report.operation_id.clone(),
                    })
                {
                    self.status = error;
                }
            });
            if self.show_report_details {
                ui.separator();
                ui.small(format!(
                    "Opération {} · projectId {} · {} demandé(s), {} fichier(s) enregistré(s), {} dédoublonné(s), {} échec(s)",
                    report.operation_id,
                    report.project_id,
                    report.requested_count,
                    report.saved_count,
                    report.deduplicated_count,
                    report.failed_count
                ));
                for item in &report.artifacts {
                    ui.small(format!(
                        "{} · {} · {} octets · {}",
                        item.artifact.name,
                        item.artifact.mime_type,
                        item.verification.bytes.unwrap_or_default(),
                        if item.verification.present
                            && item.verification.size_matches
                            && item.verification.hash_matches
                            && item.verification.project_reference_matches
                        {
                            "fichier, taille, empreinte et rattachement vérifiés"
                        } else {
                            "vérification incomplète"
                        }
                    ));
                    ui.monospace(&item.artifact.storage_ref);
                    ui.monospace(format!("SHA-256 · {}", item.artifact.sha256));
                    if let Some((width, height)) = item.verification.dimensions {
                        ui.small(format!("{width} × {height}"));
                    }
                    if let Some(error) = &item.verification.error {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                }
                for failure in &report.failures {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        format!("{} · {}", failure.name, failure.reason),
                    );
                }
                for warning in &report.cleanup_warnings {
                    ui.colored_label(crate::ui_theme::warning(ui), warning);
                }
                ui.monospace(&report.directory);
            }
        });
    }

    fn media_buttons_ui(&mut self, ui: &mut egui::Ui, right_to_left: bool) {
        let switching = self.closing_started.is_some() || self.resume_picker_after_mode_switch;
        let manual_can_start = !self.controlled && !switching && self.session.is_some();
        let ready =
            (self.controls_ready() && !self.resume_picker_after_mode_switch) || manual_can_start;
        let picking = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.picking());
        let selected = self
            .controller
            .as_ref()
            .map(|controller| controller.state.phase.selected())
            .unwrap_or(0);
        let pending_import = self
            .controller
            .as_ref()
            .and_then(|controller| controller.state.pending_import.as_ref())
            .is_some_and(|pending| {
                self.project
                    .as_ref()
                    .is_some_and(|project| project.project_id == pending.project_id)
            });
        let has_project = self.project.is_some();
        let (selection_clicked, import_clicked) = if right_to_left {
            let import_clicked =
                import_media_button(ui, ready, selected, has_project, pending_import);
            let selection_clicked =
                select_media_button(ui, ready, has_project, picking, pending_import);
            (selection_clicked, import_clicked)
        } else {
            let selection_clicked =
                select_media_button(ui, ready, has_project, picking, pending_import);
            let import_clicked =
                import_media_button(ui, ready, selected, has_project, pending_import);
            (selection_clicked, import_clicked)
        };

        let result = if selection_clicked && !self.controlled {
            self.resume_picker_after_mode_switch = true;
            match self.switch_mode(true) {
                Ok(()) => Ok(()),
                Err(error) => {
                    self.resume_picker_after_mode_switch = false;
                    Err(error)
                }
            }
        } else if selection_clicked {
            self.controller
                .as_mut()
                .map(|controller| controller.send(controller::Command::Picker(!picking)))
                .unwrap_or(Ok(()))
        } else if import_clicked {
            match (self.controller.as_mut(), self.project.as_ref()) {
                (Some(controller), Some(project)) => {
                    if pending_import {
                        let operation_id = controller
                            .state
                            .pending_import
                            .as_ref()
                            .map(|pending| pending.operation_id.clone())
                            .unwrap_or_default();
                        controller.send(controller::Command::Reverify {
                            project: project.clone(),
                            operation_id,
                        })
                    } else {
                        let retry = controller
                            .state
                            .import_report
                            .as_ref()
                            .filter(|report| {
                                report.project_id == project.project_id
                                    && report.operation_id.starts_with("browser-")
                                    && report
                                        .failures
                                        .iter()
                                        .any(|failure| failure.selection_index > 0)
                            })
                            .map(|report| {
                                (
                                    report.operation_id.clone(),
                                    report
                                        .failures
                                        .iter()
                                        .filter(|failure| failure.selection_index > 0)
                                        .map(|failure| failure.selection_index)
                                        .collect::<Vec<_>>(),
                                )
                            });
                        if let Some((operation_id, selection_indexes)) = retry {
                            controller.send(controller::Command::RetryImport {
                                project: project.clone(),
                                operation_id,
                                selection_indexes,
                            })
                        } else {
                            controller.send(controller::Command::Import(project.clone()))
                        }
                    }
                }
                _ => Ok(()),
            }
        } else {
            Ok(())
        };

        if let Err(error) = result {
            self.status = error;
        }
    }
}
