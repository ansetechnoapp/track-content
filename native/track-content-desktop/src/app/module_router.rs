//! Dispatch from the selected tool to its feature screen.

use super::{Screen, TrackContentApp, Value, egui};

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
        if self.shell.selected_tool_id == "comparison" {
            self.comparison_module_screen(ui);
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
        if self.shell.selected_tool_id == "captures" {
            self.captures_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "scripts" {
            self.script_module_screen(ui);
            return;
        }
        if self.shell.selected_tool_id == "dynamic-text" {
            self.dynamic_text_module_screen(ui);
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
            self.voice_module_screen(ui);
            return;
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
            self.ensure_caption_conversion_result_loaded();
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
        if crate::tool_catalog::available_script_ids(module.id).is_empty()
            && !matches!(module.id, "scripts" | "reuse")
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Actions disponibles").strong());
                ui.colored_label(crate::ui_theme::warning(ui), "Aucune commande native n’est encore raccordée à ce module. Les réglages et sorties listés ci-dessus restent un inventaire de parité, pas un formulaire exécutable.");
            });
        }
        self.render_module_action_shortcuts(ui, module.id);
        if module.id == "reuse" {
            let result = self.capture.caption_conversion_result.clone();
            let report_path = self.capture.caption_conversion_report_path.clone();
            let backup_path = self.capture.caption_conversion_backup_path.clone();
            let result_error = self.capture.caption_conversion_result_error.clone();
            let mut result_text = result
                .as_ref()
                .map(|value| serde_json::to_string_pretty(value).unwrap_or_default())
                .unwrap_or_default();
            let mut copied = false;
            let mut open_report = false;
            let mut open_backup = false;
            let mut retry_registration = false;
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new("Résultat natif · précontrôle et conversion").strong(),
                );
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
                    if self.capture.caption_conversion_result_error.is_some() {
                        retry_registration = ui
                            .button("Réessayer l’enregistrement du résultat")
                            .clicked();
                    }
                } else {
                    ui.label("Lance d’abord le précontrôle ou la conversion depuis les commandes ci-dessus. Le run sélectionné restera consultable ici après son retour.");
                }
                if let Some(error) = result_error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
            if copied {
                ui.ctx().copy_text(result_text.clone());
            }
            if open_report {
                if let Some(path) = report_path {
                    self.reveal_desktop_path(&path, true);
                }
            }
            if open_backup {
                if let Some(path) = backup_path {
                    self.reveal_desktop_path(&path, false);
                }
            }
            if retry_registration {
                self.capture.caption_conversion_loaded_run_id.clear();
                self.ensure_caption_conversion_result_loaded();
            }
        }
        if ui.button("Copier l’identifiant du module").clicked() {
            ui.ctx().copy_text(module.id.to_owned());
        }
    }
}
