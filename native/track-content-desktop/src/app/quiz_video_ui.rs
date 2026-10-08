//! Desktop editor, preflight and result handling for Quiz video.
//!
//! Draft state remains attached to TrackContentApp; render commands still use the registered worker contract.

use super::{Screen, TrackContentApp, parse_run_timestamp_ms};
use crate::storage::{Database, OperationRecord};
use eframe::egui;
use serde_json::{Value, json};

impl TrackContentApp {
    fn ensure_quiz_video_draft_loaded(&mut self) {
        let project_id = if self.shell.project_id.trim().is_empty() {
            "desktop-global"
        } else {
            self.shell.project_id.as_str()
        }
        .to_owned();
        if self.quiz_video.loaded_project_id == project_id {
            return;
        }
        self.quiz_video.error = None;
        self.quiz_video.notice = None;
        self.quiz_video.draft = match Database::open()
            .and_then(|database| database.setting_text(&format!("quiz-video-draft:{project_id}")))
        {
            Ok(Some(serialized)) => serde_json::from_str::<crate::quiz_video::Draft>(&serialized)
                .unwrap_or_else(|error| {
                    self.quiz_video.error =
                        Some(format!("Le brouillon Quiz vidéo est illisible : {error}"));
                    crate::quiz_video::Draft::default()
                }),
            Ok(None) => crate::quiz_video::Draft::default(),
            Err(error) => {
                self.quiz_video.error = Some(error);
                crate::quiz_video::Draft::default()
            }
        };
        self.quiz_video.loaded_project_id = project_id.clone();
        self.quiz_video.artifacts = if project_id == "desktop-global" {
            Vec::new()
        } else {
            match Database::open().and_then(|database| database.list_artifacts(&project_id)) {
                Ok(artifacts) => artifacts
                    .into_iter()
                    .filter(|artifact| artifact.tool_id == "quiz-video")
                    .collect(),
                Err(error) => {
                    self.quiz_video.error = Some(error);
                    Vec::new()
                }
            }
        };
        self.quiz_video.render_loaded_run_id.clear();
    }

    fn persist_quiz_video_draft(&mut self) {
        if self.shell.project_id.trim().is_empty() {
            return;
        }
        match serde_json::to_string(&self.quiz_video.draft)
            .map_err(|error| format!("Sérialisation du brouillon Quiz vidéo impossible : {error}"))
            .and_then(|serialized| {
                Database::open()?.set_setting_text(
                    &format!("quiz-video-draft:{}", self.shell.project_id),
                    &serialized,
                )
            }) {
            Ok(()) => self.quiz_video.error = None,
            Err(error) => self.quiz_video.error = Some(error),
        }
    }

    pub(super) fn sync_quiz_video_render_inputs(&mut self) {
        let project_id = self.shell.project_id.clone();
        let request = crate::quiz_video::renderer_request(&project_id, &self.quiz_video.draft);
        self.scripts
            .inputs
            .insert("projectId".to_owned(), project_id);
        self.scripts
            .inputs
            .insert("draftJson".to_owned(), request.to_string());
    }

    fn ensure_quiz_video_render_result_loaded(&mut self) {
        let Some(run) = self.scripts.run.clone() else {
            return;
        };
        if run.get("scriptId").and_then(Value::as_str) != Some("quiz-video.render") {
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty()
            || self.quiz_video.render_loaded_run_id == run_id
            || run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        {
            return;
        }
        self.quiz_video.render_loaded_run_id = run_id.clone();
        if run.get("status").and_then(Value::as_str) != Some("completed") {
            let reason = run
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Le rendu Quiz vidéo ne s’est pas terminé.")
                .to_owned();
            if run.get("projectId").and_then(Value::as_str) == Some(self.shell.project_id.as_str())
            {
                self.quiz_video.error = Some(reason.clone());
            } else if let Some(project_id) = run.get("projectId").and_then(Value::as_str) {
                self.quiz_video.notice = Some(format!(
                    "Rendu interrompu pour le projet {project_id} : {reason}"
                ));
            }
            self.record_quiz_video_render_failure(&run, &reason);
            return;
        }
        let receipt = run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|entry| {
                if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
                    return None;
                }
                let parsed: Value =
                    serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
                (parsed.get("format").and_then(Value::as_str)
                    == Some("track-content-quiz-video-render"))
                .then_some(parsed)
            });
        let Some(receipt) = receipt else {
            let reason =
                "Le rendu est terminé, mais le moteur n’a pas fourni de reçu MP4 vérifiable.";
            if run.get("projectId").and_then(Value::as_str) == Some(self.shell.project_id.as_str())
            {
                self.quiz_video.error = Some(reason.to_owned());
            } else if let Some(project_id) = run.get("projectId").and_then(Value::as_str) {
                self.quiz_video.notice = Some(format!(
                    "Rendu incomplet pour le projet {project_id} : {reason}"
                ));
            }
            self.record_quiz_video_render_failure(&run, reason);
            return;
        };
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        match crate::quiz_video::save_rendered_artifact(
            project_id,
            &run_id,
            &receipt,
            started_at_ms,
            completed_at_ms,
        )
        .and_then(|_| {
            Database::open().and_then(|database| {
                Ok((
                    database.list_operations(project_id)?,
                    database.list_artifacts(project_id)?,
                ))
            })
        }) {
            Ok((operations, artifacts)) => {
                if self.shell.project_id == project_id {
                    self.shell.operations = operations;
                    self.shell.artifacts = artifacts;
                    self.quiz_video.artifacts = self
                        .shell
                        .artifacts
                        .iter()
                        .filter(|artifact| artifact.tool_id == "quiz-video")
                        .cloned()
                        .collect();
                    self.quiz_video.notice =
                        Some("MP4 vérifié et ajouté au centre des résultats du projet.".to_owned());
                    self.shell.error = None;
                } else {
                    self.quiz_video.notice = Some(format!(
                        "MP4 vérifié et ajouté aux résultats du projet {project_id}. Reviens sur ce projet pour consulter son fichier."
                    ));
                }
            }
            Err(error) => {
                self.quiz_video.error = Some(format!(
                    "Le MP4 existe, mais son enregistrement natif a échoué : {error}"
                ));
                self.record_quiz_video_render_failure(&run, &error);
            }
        }
    }

    fn record_quiz_video_render_failure(&mut self, run: &Value, reason: &str) {
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            return;
        }
        let created_at = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or("run-inconnu");
        let quality = run
            .pointer("/inputs/quality")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let operation = OperationRecord {
            operation_id: format!("quiz-video-agent-{run_id}"),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "quiz-video".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({ "quality": quality }),
            inputs: json!({ "agentRunId": run_id, "draft": run.pointer("/inputs/draftJson") }),
            outputs: json!({}),
            error: Some(reason.to_owned()),
            created_at_ms: created_at,
            started_at_ms: started_at,
            completed_at_ms: completed_at,
            duration_ms: started_at
                .zip(completed_at)
                .map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => {
                if self.shell.project_id == project_id {
                    if let Ok(operations) =
                        Database::open().and_then(|database| database.list_operations(project_id))
                    {
                        self.shell.operations = operations;
                    }
                } else {
                    self.quiz_video.notice = Some(format!(
                        "L’échec du rendu a été enregistré dans les opérations du projet {project_id}."
                    ));
                }
            }
            Err(error) => {
                if self.shell.project_id == project_id {
                    self.quiz_video.error = Some(format!(
                        "{reason} · l’échec n’a pas pu être inscrit dans SQLite : {error}"
                    ));
                } else {
                    self.quiz_video.notice = Some(format!(
                        "{reason} · l’échec n’a pas pu être inscrit pour le projet {project_id} : {error}"
                    ));
                }
            }
        }
    }

    fn save_quiz_video_outputs(&mut self) {
        self.quiz_video.error = None;
        self.quiz_video.notice = None;
        let project_id = self.shell.project_id.clone();
        let draft = self.quiz_video.draft.clone();
        match crate::quiz_video::save_outputs(&project_id, &draft) {
            Ok(saved) => {
                match Database::open().and_then(|database| database.list_artifacts(&project_id)) {
                    Ok(artifacts) => {
                        self.quiz_video.artifacts = artifacts
                            .into_iter()
                            .filter(|artifact| artifact.tool_id == "quiz-video")
                            .collect();
                        self.shell.operations = Database::open()
                            .and_then(|database| database.list_operations(&project_id))
                            .unwrap_or_default();
                        self.shell.artifacts = self.quiz_video.artifacts.clone();
                        self.quiz_video.notice = Some(format!(
                            "{} fichiers enregistrés dans le centre de résultats · {}",
                            saved.artifacts.len(),
                            saved.result_dir.display()
                        ));
                    }
                    Err(error) => {
                        self.quiz_video.error = Some(format!(
                            "Les fichiers sont enregistrés mais l’actualisation des artefacts a échoué : {error}"
                        ))
                    }
                }
            }
            Err(error) => self.quiz_video.error = Some(error),
        }
    }

    pub(super) fn quiz_video_module_screen(&mut self, ui: &mut egui::Ui) {
        if self.shell.project_id.trim().is_empty() {
            ui.heading("Quiz vidéo");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("CONTEXTE REQUIS")
                            .small()
                            .strong()
                            .color(crate::ui_theme::accent(ui)),
                    );
                    ui.separator();
                    ui.heading("Choisis un projet natif");
                });
                ui.label("Les quiz et leurs résultats sont enregistrés avec le projectId actif. Sélectionne un projet pour reprendre son brouillon ou en créer un.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Choisir un projet…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Aucun résultat ne peut être enregistré sans projet.",
                    );
                });
            });
            return;
        }
        self.ensure_quiz_video_draft_loaded();
        self.ensure_quiz_video_render_result_loaded();
        ui.heading("Quiz vidéo · drapeaux d’Afrique");
        ui.small(format!(
            "projectId : {} · draftId CapCut : {}",
            self.shell.project_id,
            if self.shell.draft_id.is_empty() {
                "aucune liaison"
            } else {
                &self.shell.draft_id
            }
        ));
        ui.label("Un indice visuel, trois choix neutres, puis une révélation différée et une explication.");
        let mut changed = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.strong("Pays cible");
            ui.horizontal_wrapped(|ui| {
                for country in crate::quiz_video::COUNTRIES {
                    if ui
                        .selectable_label(
                            self.quiz_video.draft.country_id == country.id,
                            country.name,
                        )
                        .clicked()
                        && self.quiz_video.draft.country_id != country.id
                    {
                        self.quiz_video.draft.set_country(country.id);
                        changed = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.strong("Template d’animation");
            ui.horizontal_wrapped(|ui| {
                for template in crate::quiz_video::TEMPLATES {
                    if ui
                        .selectable_label(
                            self.quiz_video.draft.template_id == template.id,
                            template.name,
                        )
                        .clicked()
                        && self.quiz_video.draft.template_id != template.id
                    {
                        self.quiz_video.draft.set_template(template.id);
                        changed = true;
                    }
                }
            });
            ui.small(self.quiz_video.draft.template().description);
        });
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new("Contenu").strong());
                ui.label("Titre du résultat");
                changed |= ui.add(egui::TextEdit::singleline(&mut self.quiz_video.draft.title).char_limit(160).desired_width(f32::INFINITY)).changed();
                ui.label("Accroche éditoriale · ne doit pas répéter la question");
                changed |= ui.add(egui::TextEdit::singleline(&mut self.quiz_video.draft.hook).char_limit(120).desired_width(f32::INFINITY)).changed();
                ui.label("Question");
                changed |= ui.add(egui::TextEdit::multiline(&mut self.quiz_video.draft.question).char_limit(220).desired_rows(2).desired_width(f32::INFINITY)).changed();
                ui.add_space(5.0);
                ui.label("Réponses · sélectionne la bonne réponse");
                for index in 0..3 {
                    ui.horizontal(|ui| {
                        let letter = char::from(b'A' + index as u8);
                        if ui.selectable_label(self.quiz_video.draft.correct_index == index, letter.to_string()).clicked() {
                            self.quiz_video.draft.correct_index = index;
                            changed = true;
                        }
                        if let Some(option) = self.quiz_video.draft.options.get_mut(index) {
                            changed |= ui.add(egui::TextEdit::singleline(option).char_limit(80).desired_width(ui.available_width())).changed();
                        }
                    });
                }
                ui.label("Explication de la réponse");
                changed |= ui.add(egui::TextEdit::multiline(&mut self.quiz_video.draft.explanation).char_limit(320).desired_rows(3).desired_width(f32::INFINITY)).changed();
                changed |= ui.add(egui::Slider::new(&mut self.quiz_video.draft.duration_seconds, crate::quiz_video::MIN_DURATION_SECONDS..=crate::quiz_video::MAX_DURATION_SECONDS).text("Durée (secondes)")).changed();
            });
            crate::ui_theme::media_preview(&mut columns[1], |ui| {
                ui.label(egui::RichText::new("Aperçu structurel · 9 étapes").strong());
                ui.colored_label(egui::Color32::WHITE, &self.quiz_video.draft.question);
                for (index, option) in self.quiz_video.draft.options.iter().enumerate() {
                    ui.label(format!("{} · {}{}", char::from(b'A' + index as u8), option, if index == self.quiz_video.draft.correct_index { " — réponse cible, révélée à la fin" } else { "" }));
                }
                ui.small(format!("{} · {} s · 9:16 · {} fps", self.quiz_video.draft.template().name, self.quiz_video.draft.duration_seconds, crate::quiz_video::FPS));
                ui.small("Cet aperçu présente la hiérarchie du quiz; il ne simule pas le rendu vidéo animé.");
            });
        });
        if changed {
            self.persist_quiz_video_draft();
        }
        let preflight = self.quiz_video.draft.preflight();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new(if preflight.ready {
                    "Précontrôle prêt"
                } else {
                    "Précontrôle bloqué"
                })
                .strong(),
            );
            for blocker in &preflight.blockers {
                ui.colored_label(crate::ui_theme::error(ui), blocker);
            }
            for warning in &preflight.warnings {
                ui.colored_label(crate::ui_theme::warning(ui), warning);
            }
            ui.label("9 visuels clés");
            egui::Grid::new("quiz-video-keyframes")
                .striped(true)
                .num_columns(3)
                .show(ui, |ui| {
                    ui.strong("Étape");
                    ui.strong("Repère");
                    ui.strong("Objectif");
                    ui.end_row();
                    for item in crate::quiz_video::KEYFRAMES {
                        ui.label(format!("{:02} · {}", item.index, item.label));
                        ui.label(item.timing);
                        ui.label(item.purpose);
                        ui.end_row();
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le prompt").clicked() {
                ui.ctx().copy_text(self.quiz_video.draft.prompt());
            }
            if ui.button("Copier le manifeste JSON").clicked() {
                ui.ctx().copy_text(
                    serde_json::to_string_pretty(&self.quiz_video.draft.manifest())
                        .unwrap_or_default(),
                );
            }
            if ui.button("Copier le JSON de rendu v1").clicked() {
                let request = crate::quiz_video::renderer_request(
                    &self.shell.project_id,
                    &self.quiz_video.draft,
                );
                ui.ctx()
                    .copy_text(serde_json::to_string_pretty(&request).unwrap_or_default());
            }
            if ui
                .add_enabled(
                    preflight.ready,
                    egui::Button::new("Enregistrer le manifeste et le prompt"),
                )
                .clicked()
            {
                self.save_quiz_video_outputs();
            }
        });
        ui.label("Le moteur HyperFrames local partage les ressources déclarées et ne modifie aucun projet CapCut.");
        if let Some(error) = &self.quiz_video.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.quiz_video.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if !self.quiz_video.artifacts.is_empty() {
            ui.add_space(10.0);
            ui.heading(format!(
                "Résultats enregistrés · {}",
                self.quiz_video.artifacts.len()
            ));
            for artifact in self.quiz_video.artifacts.clone() {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    self.module_artifact_actions(ui, &artifact);
                });
            }
        }
        self.artifact_video_preview_screen(ui);
        self.sync_quiz_video_render_inputs();
        self.render_module_action_shortcuts(ui, "quiz-video");
    }
}
