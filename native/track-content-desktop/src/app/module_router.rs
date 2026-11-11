//! Dispatch from the selected tool to its feature screen.

use super::{Screen, TrackContentApp, Value, egui};

fn render_module_parity_inventory(ui: &mut egui::Ui, module: &crate::tool_catalog::ToolModule) {
    egui::CollapsingHeader::new("Réglages, actions et limites recensés")
        .id_salt((module.id, "parity-inventory"))
        .show(ui, |ui| {
            for (heading, entries) in [
                ("Réglages et entrées", module.settings),
                ("Précontrôles", module.preflight),
                ("Actions actives dans la version web", module.actions),
                ("Résultats et fichiers", module.outputs),
                ("Historique et erreurs", module.history_and_errors),
            ] {
                ui.add_space(8.0);
                ui.heading(heading);
                for entry in entries {
                    ui.horizontal(|ui| {
                        ui.label("•");
                        ui.label(*entry);
                    });
                }
            }
            ui.add_space(10.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Moteur existant").strong());
                ui.label(module.engine);
                ui.small(format!(
                    "Page de provenance dans l’ancien produit : {}",
                    module.source_route
                ));
            });
            ui.add_space(10.0);
            ui.colored_label(crate::ui_theme::warning(ui), module.native_status);
        });
}

fn caption_conversion_column(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let _ = ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |column| {
            let _ = crate::ui_theme::workspace_panel(column, |panel| {
                panel.set_min_height((height - 26.0).max(0.0));
                add_contents(panel);
            });
        },
    );
}

impl TrackContentApp {
    pub(super) fn module_screen(&mut self, ui: &mut egui::Ui) {
        if self.shell.selected_tool_id == "capcut" {
            self.capcut_module_screen(ui);
            self.render_module_action_shortcuts(ui, "capcut");
            return;
        }
        if self.shell.selected_tool_id == "speech" {
            self.speech_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "vectorize" {
            self.vectorize_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "compilation" {
            self.compilation_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "dossiers" {
            self.dossiers_module_screen(ui);
            self.render_module_action_shortcuts(ui, "dossiers");
            return;
        }
        if self.shell.selected_tool_id == "scripts" {
            self.script_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "quiz-video" {
            self.quiz_video_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "visual-variation" {
            self.visual_variation_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "frame-animation" {
            self.frame_animation_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "media" {
            self.media_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "hyperframes" {
            self.hyperframes_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "voice" {
            self.shell.selected_tool_id = "audio".to_owned();
            self.shell.module_action_id.clear();
        }
        if self.shell.selected_tool_id == "motion" {
            self.motion_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "audio" {
            self.audacity_module_screen(ui);
            return;
        }
        let Some(module) = crate::tool_catalog::find_module(&self.shell.selected_tool_id) else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Ce module n’existe pas dans le catalogue.",
            );
            return;
        };
        if module.id == "reuse" {
            self.ensure_caption_conversion_result_loaded(ui.ctx());
            self.caption_conversion_module_screen(ui, module);
            return;
        }
        ui.heading(module.title);
        ui.label(format!("{} · {}", module.category, module.id));
        ui.add_space(8.0);
        ui.label(module.summary);
        ui.add_space(12.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte d’exécution").strong());
            let active = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id);
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    self.shell.project_id.as_str()
                }
            ));
            ui.label(format!(
                "draftId : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    self.shell.draft_id.as_str()
                }
            ));
            if let Some(active) = active {
                ui.small(format!(
                    "Projet : {} · révision {} · source {}",
                    active.title, active.current_revision, active.source
                ));
            }
            if ui.button("Changer le projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
            if module.requires_project && self.shell.project_id.trim().is_empty() {
                ui.colored_label(crate::ui_theme::warning(ui), "Ce module demande un projectId. Aucun projet n’est encore sélectionné dans le prototype natif.");
            }
            if matches!(module.id, "capcut" | "reuse" | "frame-animation")
                && self.shell.draft_id.trim().is_empty()
            {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Ce parcours demande aussi un draftId CapCut explicite.",
                );
            }
        });
        ui.add_space(12.0);
        render_module_parity_inventory(ui, module);
        if crate::tool_catalog::available_script_ids(module.id).is_empty()
            && !matches!(module.id, "scripts" | "reuse")
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Actions disponibles").strong());
                ui.colored_label(crate::ui_theme::warning(ui), "Aucune commande native n’est encore raccordée à ce module. Les réglages et sorties listés ci-dessus restent un inventaire de parité, pas un formulaire exécutable.");
            });
        }
        self.render_module_action_shortcuts(ui, module.id);
        if ui.button("Copier l’identifiant du module").clicked() {
            ui.ctx().copy_text(module.id.to_owned());
        }
    }

    fn caption_conversion_module_screen(
        &mut self,
        ui: &mut egui::Ui,
        module: &crate::tool_catalog::ToolModule,
    ) {
        ui.heading(module.title);
        ui.label(format!("{} · {}", module.category, module.id));
        ui.add_space(8.0);
        ui.label(module.summary);
        ui.add_space(12.0);

        let content_width = ui.available_width();
        if content_width >= 900.0 {
            let gap = 14.0;
            let context_width = (content_width * 0.24).clamp(220.0, 282.0);
            let actions_width = (content_width * 0.36).clamp(320.0, 420.0);
            let result_width =
                (content_width - context_width - actions_width - gap * 2.0).max(280.0);
            let panel_height = (ui.available_height() - 80.0).clamp(280.0, 360.0);

            ui.horizontal_top(|row| {
                row.spacing_mut().item_spacing.x = gap;
                caption_conversion_column(row, context_width, panel_height, |panel| {
                    self.caption_conversion_context_contents(panel, module);
                });
                caption_conversion_column(row, actions_width, panel_height, |panel| {
                    self.render_module_action_shortcuts_contents(panel, module.id, None, 34.0);
                });
                caption_conversion_column(row, result_width, panel_height, |panel| {
                    self.caption_conversion_result_contents(panel);
                });
            });
        } else {
            crate::ui_theme::workspace_panel(ui, |panel| {
                self.caption_conversion_context_contents(panel, module);
            });
            ui.add_space(10.0);
            let action_columns = if ui.available_width() >= 340.0 { 2 } else { 1 };
            let action_button_height = if action_columns == 2 { 52.0 } else { 34.0 };
            crate::ui_theme::workspace_panel(ui, |panel| {
                self.render_module_action_shortcuts_contents(
                    panel,
                    module.id,
                    Some(action_columns),
                    action_button_height,
                );
            });
            ui.add_space(10.0);
            crate::ui_theme::workspace_panel(ui, |panel| {
                self.caption_conversion_result_contents(panel);
            });
        }

        ui.add_space(10.0);
        ui.separator();
        let footer_width = ui.available_width();
        if footer_width >= 620.0 {
            ui.columns(2, |columns| {
                render_module_parity_inventory(&mut columns[0], module);
                columns[1].with_layout(egui::Layout::right_to_left(egui::Align::Min), |copy| {
                    if copy
                        .add_sized(
                            [192.0, 32.0],
                            egui::Button::new("Copier l’identifiant du module"),
                        )
                        .clicked()
                    {
                        copy.ctx().copy_text(module.id.to_owned());
                    }
                });
            });
        } else {
            ui.vertical(|footer| {
                render_module_parity_inventory(footer, module);
                footer.add_space(4.0);
                footer.with_layout(egui::Layout::right_to_left(egui::Align::Min), |copy| {
                    if copy.button("Copier l’identifiant du module").clicked() {
                        copy.ctx().copy_text(module.id.to_owned());
                    }
                });
            });
        }
    }

    fn caption_conversion_context_contents(
        &mut self,
        ui: &mut egui::Ui,
        module: &crate::tool_catalog::ToolModule,
    ) {
        ui.label(egui::RichText::new("Contexte d’exécution").strong());
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                format!(
                    "Projet : {} · révision {} · source {}",
                    project.title, project.current_revision, project.source
                )
            });
        ui.label(format!(
            "projectId : {}",
            if self.shell.project_id.is_empty() {
                "aucun"
            } else {
                self.shell.project_id.as_str()
            }
        ));
        ui.label(format!(
            "draftId : {}",
            if self.shell.draft_id.is_empty() {
                "aucune liaison"
            } else {
                self.shell.draft_id.as_str()
            }
        ));
        if let Some(active) = active {
            ui.small(active);
        }
        if ui.button("Changer le projet actif…").clicked() {
            self.shell.screen = Screen::Projects;
        }
        if module.requires_project && self.shell.project_id.trim().is_empty() {
            ui.colored_label(crate::ui_theme::warning(ui), "Ce module demande un projectId. Aucun projet n’est encore sélectionné dans le prototype natif.");
        }
        if self.shell.draft_id.trim().is_empty() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Ce parcours demande aussi un draftId CapCut explicite.",
            );
        }
    }

    fn caption_conversion_result_contents(&mut self, ui: &mut egui::Ui) {
        let result = self.capture.caption_conversion_result.clone();
        let report_path = self.capture.caption_conversion_report_path.clone();
        let backup_path = self.capture.caption_conversion_backup_path.clone();
        let result_error = self.capture.caption_conversion_result_error.clone();
        let desktop_open_error = self.capture.desktop_open_error.clone();
        let retry_action = self.caption_conversion_retry_action(result.is_some());
        let mut result_text = result
            .as_ref()
            .map(|value| serde_json::to_string_pretty(value).unwrap_or_default())
            .unwrap_or_default();
        let mut copied = false;
        let mut open_report = false;
        let mut open_backup = false;
        let mut retry = false;
        ui.label(egui::RichText::new("Résultat natif · précontrôle et conversion").strong());
        if let Some(result) = &result {
            ui.label(format!(
                "{} · draftId {}",
                result
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("résultat"),
                result
                    .pointer("/target/draftId")
                    .and_then(Value::as_str)
                    .or_else(|| result.pointer("/result/draftId").and_then(Value::as_str))
                    .unwrap_or("—")
            ));
            egui::ScrollArea::vertical()
                .max_height(250.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut result_text)
                            .interactive(false)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.horizontal_wrapped(|ui| {
                copied = ui.button("Copier le rapport affiché").clicked();
                if report_path.is_some() {
                    open_report = ui.button("Ouvrir le rapport JSON").clicked();
                }
                if backup_path.is_some() {
                    open_backup = ui.button("Ouvrir la sauvegarde CapCut").clicked();
                }
            });
        } else {
            ui.label("Lance d’abord le précontrôle ou la conversion depuis les commandes ci-dessus. Le run sélectionné restera consultable ici après son retour.");
        }
        if let Some(action) = retry_action {
            let label = match action {
                super::capture_ui::CaptionConversionRetryAction::RereadRunResult => {
                    "Réessayer la lecture du résultat"
                }
                super::capture_ui::CaptionConversionRetryAction::RetryRegistration => {
                    "Réessayer l’enregistrement du résultat"
                }
            };
            retry = ui.button(label).clicked();
        }
        if let Some(error) = result_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if self.capture.desktop_open_pending {
            ui.label("Ouverture de l’Explorateur en cours…");
        }
        if let Some(error) = desktop_open_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if copied {
            ui.ctx().copy_text(result_text);
        }
        if open_report {
            if let Some(path) = report_path {
                self.reveal_desktop_path(ui.ctx(), &path, true);
            }
        }
        if open_backup {
            if let Some(path) = backup_path {
                self.reveal_desktop_path(ui.ctx(), &path, false);
            }
        }
        if retry {
            self.retry_caption_conversion_result(ui.ctx());
        }
    }
}
