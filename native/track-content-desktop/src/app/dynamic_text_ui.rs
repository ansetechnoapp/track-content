//! Native editor, preflight and result handling for dynamic text.
//!
//! Draft state stays on TrackContentApp, while project persistence and worker contracts remain authoritative.

use super::{Screen, TrackContentApp, parse_hex_color, parse_run_timestamp_ms};
use crate::storage::{Database, OperationRecord};
use eframe::egui;
use serde_json::{Value, json};
use std::path::PathBuf;

impl TrackContentApp {
    fn ensure_dynamic_text_draft_loaded(&mut self) {
        let project_id = if self.shell.project_id.trim().is_empty() {
            "desktop-global"
        } else {
            self.shell.project_id.as_str()
        }
        .to_owned();
        if self.dynamic_text.loaded_project_id == project_id {
            return;
        }
        self.dynamic_text.error = None;
        self.dynamic_text.notice = None;
        self.dynamic_text.request_path = None;
        self.dynamic_text.request_id.clear();
        self.dynamic_text.preflight = None;
        if matches!(
            self.shell.module_action_id.as_str(),
            "video.dynamic-text-preflight" | "video.dynamic-text-render"
        ) {
            self.shell.module_action_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
        self.dynamic_text.draft = match Database::open()
            .and_then(|database| database.setting_text(&format!("dynamic-text-draft:{project_id}")))
        {
            Ok(Some(serialized)) => {
                match serde_json::from_str::<crate::dynamic_text::Draft>(&serialized) {
                    Ok(mut draft) => {
                        draft.refresh_cues();
                        draft
                    }
                    Err(error) => {
                        self.dynamic_text.error = Some(format!(
                            "Le brouillon dynamique du projet ne peut pas être lu : {error}"
                        ));
                        crate::dynamic_text::Draft::default()
                    }
                }
            }
            Ok(None) => crate::dynamic_text::Draft::default(),
            Err(error) => {
                self.dynamic_text.error = Some(error);
                crate::dynamic_text::Draft::default()
            }
        };
        self.dynamic_text.loaded_project_id = project_id.clone();
        self.dynamic_text.artifacts = if project_id == "desktop-global" {
            Vec::new()
        } else {
            match Database::open().and_then(|database| database.list_artifacts(&project_id)) {
                Ok(artifacts) => artifacts
                    .into_iter()
                    .filter(|artifact| artifact.tool_id == "dynamic-text")
                    .collect(),
                Err(error) => {
                    self.dynamic_text.error = Some(error);
                    Vec::new()
                }
            }
        };
    }

    fn prepare_dynamic_text_render_request(&mut self) {
        self.dynamic_text.error = None;
        self.dynamic_text.notice = None;
        let request = match self
            .dynamic_text
            .draft
            .render_request(&self.shell.project_id, &self.dynamic_text.quality)
        {
            Ok(request) => request,
            Err(error) => {
                self.dynamic_text.error = Some(error);
                return;
            }
        };
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.dynamic_text.error = Some(
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande de rendu Desktop ne peut pas être créée."
                    .to_owned(),
            );
            return;
        };
        let request_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("agent-inputs");
        let request_id = request
            .get("request_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let result = (|| -> Result<PathBuf, String> {
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
            let request_path =
                request_dir.join(format!("dynamic-text-{}.json", uuid::Uuid::new_v4()));
            let serialized = serde_json::to_vec_pretty(&request).map_err(|error| {
                format!("Impossible de sérialiser la demande de rendu : {error}")
            })?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&request_path)
                .map_err(|error| format!("Impossible d’écrire la demande de rendu : {error}"))?;
            std::io::Write::write_all(&mut file, &serialized)
                .and_then(|_| file.sync_all())
                .map_err(|error| format!("Écriture de la demande de rendu incomplète : {error}"))?;
            Ok(request_path)
        })();
        match result {
            Ok(request_path) => {
                let script_id = "video.dynamic-text-preflight";
                self.dynamic_text.request_path = Some(request_path.clone());
                self.dynamic_text.request_id = request_id;
                self.dynamic_text.preflight = None;
                self.shell.module_action_id = script_id.to_owned();
                self.scripts.selected_id = script_id.to_owned();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path.display().to_string());
                self.scripts.plan = None;
                self.dynamic_text.notice = Some("Demande versionnée créée pour le projet actif. Le précontrôle du moteur est maintenant disponible dans les actions allowlistées ci-dessous.".to_owned());
            }
            Err(error) => self.dynamic_text.error = Some(error),
        }
    }

    fn prepare_dynamic_text_render_action(&mut self) {
        let Some(request_path) = self.dynamic_text.request_path.clone() else {
            self.dynamic_text.error = Some(
                "Crée une demande de rendu et termine son précontrôle avant de préparer le MP4."
                    .to_owned(),
            );
            return;
        };
        let ready = self
            .dynamic_text
            .preflight
            .as_ref()
            .is_some_and(|preflight| {
                preflight.get("ready").and_then(Value::as_bool) == Some(true)
                    && preflight.get("projectId").and_then(Value::as_str)
                        == Some(self.shell.project_id.as_str())
                    && preflight.get("quality").and_then(Value::as_str)
                        == Some(self.dynamic_text.quality.as_str())
                    && preflight.get("requestId").and_then(Value::as_str)
                        == Some(self.dynamic_text.request_id.as_str())
            });
        if !ready {
            self.dynamic_text.error = Some(
                "Le précontrôle exécuté ne correspond pas au projet et à la qualité sélectionnés."
                    .to_owned(),
            );
            return;
        }
        let script_id = "video.dynamic-text-render";
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path.display().to_string());
        self.scripts.plan = None;
        let inputs = json!({ "requestPath": request_path.display().to_string() });
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": inputs }),
        );
    }

    pub(super) fn process_dynamic_text_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let receipt = run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| {
                entry
                    .get("message")
                    .and_then(Value::as_str)
                    .and_then(|line| serde_json::from_str::<Value>(line).ok())
            });
        if script_id == "video.dynamic-text-preflight" {
            if status != "completed" {
                self.dynamic_text.preflight = None;
                self.dynamic_text.error = Some(
                    run.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Le précontrôle du rendu a échoué.")
                        .to_owned(),
                );
                return;
            }
            let Some(preflight) = receipt else {
                self.dynamic_text.preflight = None;
                self.dynamic_text.error =
                    Some("Le précontrôle s’est terminé sans reçu JSON vérifiable.".to_owned());
                return;
            };
            let request_path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
                == self
                    .dynamic_text
                    .request_path
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string())
                    .as_deref();
            let valid = preflight.get("format").and_then(Value::as_str)
                == Some("track-content-dynamic-text-preflight-v1")
                && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                && preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
                && preflight.get("quality").and_then(Value::as_str)
                    == Some(self.dynamic_text.quality.as_str())
                && preflight.get("requestId").and_then(Value::as_str)
                    == Some(self.dynamic_text.request_id.as_str())
                && request_path_matches;
            if valid {
                self.dynamic_text.preflight = Some(preflight);
                self.dynamic_text.error = None;
                self.dynamic_text.notice = Some("Précontrôle moteur réussi. Les versions et la destination sont vérifiées; la taille disque est une estimation d’admission.".to_owned());
            } else {
                self.dynamic_text.preflight = None;
                self.dynamic_text.error = Some("Le reçu du précontrôle ne correspond pas à la demande, au projet ou à la qualité active.".to_owned());
            }
            return;
        }
        if script_id != "video.dynamic-text-render" {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.dynamic_text.registered_run_id == run_id {
            return;
        }
        self.dynamic_text.registered_run_id = run_id.to_owned();
        let expected_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let registration = if status == "completed" {
            receipt
                .as_ref()
                .ok_or_else(|| "Le moteur s’est terminé sans reçu JSON de rendu.".to_owned())
                .and_then(|receipt| {
                    crate::dynamic_text::save_render_receipt(
                        expected_project_id,
                        self.draft_id_if_project(expected_project_id),
                        receipt,
                    )
                    .map(|saved| saved.operation.operation_id)
                })
        } else {
            Err(run
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Le rendu a été interrompu avant la création du MP4.")
                .to_owned())
        };
        match registration {
            Ok(operation_id) => {
                self.dynamic_text.error = None;
                self.dynamic_text.notice = Some(format!(
                    "MP4 vérifié et inscrit dans l’opération {operation_id}."
                ));
                if let Ok(database) = Database::open() {
                    if let Ok(artifacts) = database.list_artifacts(expected_project_id) {
                        self.dynamic_text.artifacts = artifacts
                            .iter()
                            .filter(|artifact| artifact.tool_id == "dynamic-text")
                            .cloned()
                            .collect();
                        self.shell.artifacts = artifacts;
                    }
                    self.refresh_operations();
                }
            }
            Err(error) => {
                self.dynamic_text.error = Some(format!("Enregistrement du rendu : {error}"));
                self.record_dynamic_text_failed_operation(run, &error);
            }
        }
        self.dynamic_text.request_path = None;
        self.dynamic_text.request_id.clear();
        self.dynamic_text.preflight = None;
        if self.shell.module_action_id == "video.dynamic-text-render" {
            self.shell.module_action_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
    }

    fn record_dynamic_text_failed_operation(&mut self, run: &Value, reason: &str) {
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
        let quality = self.dynamic_text.quality.clone();
        let operation = OperationRecord {
            operation_id: format!("dynamic-text-agent-{run_id}"),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "dynamic-text".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({ "quality": quality }),
            inputs: json!({ "agentRunId": run_id, "requestPath": run.pointer("/inputs/requestPath") }),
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
                self.refresh_operations();
            }
            Err(error) => {
                self.dynamic_text.error = Some(format!(
                    "{reason} · et la consignation de cet échec a aussi échoué : {error}"
                ))
            }
        }
    }

    fn persist_dynamic_text_draft(&mut self) {
        let project_id = if self.shell.project_id.trim().is_empty() {
            "desktop-global"
        } else {
            self.shell.project_id.as_str()
        }
        .to_owned();
        match serde_json::to_string(&self.dynamic_text.draft)
            .map_err(|error| format!("Impossible de préparer le brouillon dynamique : {error}"))
            .and_then(|serialized| {
                Database::open()?
                    .set_setting_text(&format!("dynamic-text-draft:{project_id}"), &serialized)
            }) {
            Ok(()) => {
                self.dynamic_text.error = None;
            }
            Err(error) => self.dynamic_text.error = Some(error),
        }
    }

    fn save_dynamic_text_outputs(&mut self) {
        self.dynamic_text.error = None;
        self.dynamic_text.notice = None;
        if self.shell.project_id.trim().is_empty() {
            self.dynamic_text.error = Some(
            "Sélectionne un projet natif avant d’enregistrer les résultats dans son historique."
                .to_owned(),
        );
            return;
        }
        match crate::dynamic_text::save_outputs(
            &self.shell.project_id,
            None,
            &self.dynamic_text.draft,
        )
        .and_then(|saved| {
            Database::open().and_then(|database| {
                Ok((
                    saved,
                    database.list_operations(&self.shell.project_id)?,
                    database.list_artifacts(&self.shell.project_id)?,
                ))
            })
        }) {
            Ok((saved, operations, all_artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = all_artifacts;
                self.dynamic_text.artifacts = self
                    .shell
                    .artifacts
                    .iter()
                    .filter(|artifact| artifact.tool_id == "dynamic-text")
                    .cloned()
                    .collect();
                self.dynamic_text.notice = Some(format!(
                    "{} opération enregistrée avec le SRT et le manifeste dans le centre de résultats.",
                    saved.operation.operation_id
                ));
                self.shell.error = None;
            }
            Err(error) => self.dynamic_text.error = Some(error),
        }
    }

    pub(super) fn dynamic_text_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_dynamic_text_draft_loaded();
        ui.heading("Texte dynamique");
        ui.label(
            "Cues synchronisés, vérification de la zone sûre, sous-titres SRT et manifeste JSON.",
        );
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte du projet").strong());
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    self.shell.project_id.as_str()
                }
            ));
            ui.label(format!(
                "draftId CapCut : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    self.shell.draft_id.as_str()
                }
            ));
            if let Some(project) = &active_project {
                ui.small(format!(
                    "{} · révision {} · source {}",
                    project.title, project.current_revision, project.source
                ));
            }
            if ui.button("Changer le projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });

        let render_active = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("video.dynamic-text-render")
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let mut quality_changed = false;
        let mut changed = false;
        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                ui.heading("Réglages du titre et du texte");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Qualité du MP4");
                    egui::ComboBox::from_id_salt("native-dynamic-text-quality")
                        .selected_text(if self.dynamic_text.quality == "final" {
                            "Rendu final · 1080 × 1920"
                        } else {
                            "Aperçu · 540 × 960"
                        })
                        .show_ui(ui, |ui| {
                            quality_changed |= ui
                                .selectable_value(
                                    &mut self.dynamic_text.quality,
                                    "preview".to_owned(),
                                    "Aperçu · 540 × 960",
                                )
                                .changed();
                            quality_changed |= ui
                                .selectable_value(
                                    &mut self.dynamic_text.quality,
                                    "final".to_owned(),
                                    "Rendu final · 1080 × 1920",
                                )
                                .changed();
                        });
                    ui.label("30 fps · 9:16");
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label("Template");
                    egui::ComboBox::from_id_salt("native-dynamic-text-template")
                        .selected_text(self.dynamic_text.draft.template().name)
                        .show_ui(ui, |ui| {
                            for template in crate::dynamic_text::TEMPLATES {
                                if ui
                                    .selectable_label(
                                        self.dynamic_text.draft.template_id == template.id,
                                        template.name,
                                    )
                                    .clicked()
                                {
                                    self.dynamic_text.draft.set_template(template.id);
                                    changed = true;
                                }
                            }
                        });
                    ui.small(self.dynamic_text.draft.template().description);
                });
                ui.horizontal(|ui| {
                    ui.label("Titre du résultat");
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut self.dynamic_text.draft.title)
                                .desired_width(400.0),
                        )
                        .changed();
                });
                ui.label("Texte à animer (maximum 5 000 caractères; jusqu’à 400 cues)");
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut self.dynamic_text.draft.text)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                ui.small(format!(
                    "{} / 5 000 caractères",
                    self.dynamic_text.draft.text.chars().count()
                ));
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::Slider::new(
                                &mut self.dynamic_text.draft.duration_seconds,
                                crate::dynamic_text::MIN_DURATION_SECONDS
                                    ..=crate::dynamic_text::MAX_DURATION_SECONDS,
                            )
                            .text("Durée (secondes)"),
                        )
                        .changed();
                    changed |= ui
                        .checkbox(
                            &mut self.dynamic_text.draft.show_progress,
                            "Afficher la barre de progression",
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Couleur accent");
                    let mut accent = parse_hex_color(&self.dynamic_text.draft.accent_color)
                        .unwrap_or(egui::Color32::WHITE);
                    if ui.color_edit_button_srgba(&mut accent).changed() {
                        self.dynamic_text.draft.accent_color =
                            format!("#{:02x}{:02x}{:02x}", accent.r(), accent.g(), accent.b());
                        changed = true;
                    }
                    ui.monospace(&self.dynamic_text.draft.accent_color);
                    ui.label(format!(
                        "Zone sûre : {} · maximum {} ligne(s)",
                        self.dynamic_text.draft.template().safe_zone,
                        self.dynamic_text.draft.template().max_lines
                    ));
                });
            });
            crate::ui_theme::media_preview(&mut columns[1], |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading("Aperçu natif · 9:16");
                    let template = self.dynamic_text.draft.template();
                    let foreground =
                        parse_hex_color(template.primary_color).unwrap_or(egui::Color32::WHITE);
                    let accent = parse_hex_color(&self.dynamic_text.draft.accent_color)
                        .unwrap_or(crate::ui_theme::success(ui));
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(8, 12, 14))
                        .stroke(egui::Stroke::new(
                            1.0,
                            ui.visuals().widgets.noninteractive.bg_stroke.color,
                        ))
                        .corner_radius(egui::CornerRadius::same(16))
                        .inner_margin(egui::Margin::symmetric(18, 16))
                        .show(ui, |ui| {
                            ui.set_max_width(220.0);
                            ui.set_min_size(egui::vec2(220.0, 390.0));
                            ui.vertical_centered(|ui| {
                                ui.add_space(116.0);
                                ui.colored_label(accent, &self.dynamic_text.draft.title);
                                ui.add_space(18.0);
                                ui.colored_label(
                                    foreground,
                                    self.dynamic_text
                                        .draft
                                        .cues
                                        .first()
                                        .map(|cue| cue.text.as_str())
                                        .unwrap_or("Le texte apparaîtra ici."),
                                );
                                ui.add_space(30.0);
                                if self.dynamic_text.draft.show_progress {
                                    ui.add(
                                        egui::ProgressBar::new(0.35)
                                            .desired_width(180.0)
                                            .text("Aperçu de progression"),
                                    );
                                }
                                ui.add_space(76.0);
                            });
                        });
                    ui.small(format!(
                        "{} · {} fps · {}",
                        template.name,
                        crate::dynamic_text::FPS,
                        if template.capcut_editable {
                            "CapCut éditable"
                        } else {
                            "effet MP4"
                        }
                    ));
                    ui.small(
                        "Aperçu statique des réglages; le MP4 apparaît après le rendu confirmé.",
                    );
                });
            });
        });
        if quality_changed {
            self.dynamic_text.request_path = None;
            self.dynamic_text.request_id.clear();
            self.dynamic_text.preflight = None;
            self.dynamic_text.error = None;
            if matches!(
                self.shell.module_action_id.as_str(),
                "video.dynamic-text-preflight" | "video.dynamic-text-render"
            ) {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
            }
        }
        if changed {
            self.dynamic_text.draft.title =
                self.dynamic_text.draft.title.chars().take(160).collect();
            self.dynamic_text.draft.refresh_cues();
            self.persist_dynamic_text_draft();
            self.dynamic_text.request_path = None;
            self.dynamic_text.request_id.clear();
            self.dynamic_text.preflight = None;
            self.dynamic_text.error = None;
            if matches!(
                self.shell.module_action_id.as_str(),
                "video.dynamic-text-preflight" | "video.dynamic-text-render"
            ) {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
            }
        }

        let preflight = self.dynamic_text.draft.preflight();
        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new(if preflight.ready {
                    "Précontrôle prêt"
                } else {
                    "Précontrôle bloquant"
                })
                .strong(),
            );
            ui.label(format!(
                "{} mot(s) · environ {} ligne(s) · {} seconde(s)",
                preflight.word_count,
                preflight.estimated_lines,
                self.dynamic_text.draft.duration_seconds
            ));
            for blocker in &preflight.blockers {
                ui.colored_label(crate::ui_theme::error(ui), blocker);
            }
            for warning in &preflight.warnings {
                ui.colored_label(crate::ui_theme::warning(ui), warning);
            }
            ui.small(
                "Le domaine garde la limite de durée et la distribution des mots du module web.",
            );
        });
        ui.collapsing(
            format!(
                "Cues synchronisés · {} mot(s)",
                self.dynamic_text.draft.cues.len()
            ),
            |ui| {
                egui::ScrollArea::vertical()
                    .max_height(190.0)
                    .show(ui, |ui| {
                        egui::Grid::new("native-dynamic-text-cues")
                            .striped(true)
                            .show(ui, |ui| {
                                ui.strong("Début");
                                ui.strong("Durée");
                                ui.strong("Rôle");
                                ui.strong("Texte");
                                ui.end_row();
                                for cue in &self.dynamic_text.draft.cues {
                                    ui.monospace(format!(
                                        "{:.2} s",
                                        cue.start_us as f64 / 1_000_000.0
                                    ));
                                    ui.monospace(format!(
                                        "{:.2} s",
                                        cue.duration_us as f64 / 1_000_000.0
                                    ));
                                    ui.label(&cue.role);
                                    ui.label(&cue.text);
                                    ui.end_row();
                                }
                            });
                    });
            },
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le SRT").clicked() {
                ui.ctx().copy_text(self.dynamic_text.draft.srt());
            }
            if ui.button("Copier le manifeste JSON").clicked() {
                ui.ctx().copy_text(
                    serde_json::to_string_pretty(&self.dynamic_text.draft.manifest())
                        .unwrap_or_default(),
                );
            }
            if ui
                .add_enabled(
                    preflight.ready && !self.shell.project_id.is_empty(),
                    egui::Button::new("Enregistrer SRT + manifeste dans les résultats"),
                )
                .clicked()
            {
                self.save_dynamic_text_outputs();
            }
            if ui
                .add_enabled(
                    preflight.ready && !self.shell.project_id.is_empty() && !render_active,
                    egui::Button::new("Créer la demande et préparer le précontrôle du MP4"),
                )
                .clicked()
            {
                self.prepare_dynamic_text_render_request();
            }
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Rendu MP4").strong());
            if let Some(path) = &self.dynamic_text.request_path {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Demande liée au draft affiché :");
                    ui.monospace(path.display().to_string());
                    if ui.small_button("Copier le chemin").clicked() {
                        ui.ctx().copy_text(path.display().to_string());
                    }
                });
            } else {
                ui.label("La demande de rendu sera créée depuis le draft courant et son projectId natif.");
            }
            if let Some(preflight) = &self.dynamic_text.preflight {
                ui.horizontal(|ui| {
                    ui.colored_label(crate::ui_theme::success(ui), "Précontrôle moteur réussi");
                    if let Some(disk) = preflight.get("disk") {
                        ui.label(format!(
                            "Disque : {} Mio libres; estimation d’admission {} Mio.",
                            disk.get("availableMiB")
                                .and_then(Value::as_u64)
                                .unwrap_or(0),
                            disk.get("requiredFreeMiB")
                                .and_then(Value::as_u64)
                                .unwrap_or(0)
                        ));
                    }
                });
                if ui.button("Préparer le plan de rendu allowlisté…").clicked() {
                    self.prepare_dynamic_text_render_action();
                }
            } else if self.dynamic_text.request_path.is_some() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Termine le précontrôle de l’action ci-dessous avant de préparer le rendu.",
                );
            }
            ui.small("Le rendu final demande une confirmation Desktop et le bail partagé heavy-render. Les seuils de disque et de ressources sont des estimations; aucun pic matériel n’est encore mesuré.");
        });
        if !self.dynamic_text.artifacts.is_empty() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Résultats enregistrés").strong());
                for artifact in self.dynamic_text.artifacts.clone() {
                    self.module_artifact_actions(ui, &artifact);
                }
            });
        }
        self.artifact_video_preview_screen(ui);
        if let Some(error) = &self.dynamic_text.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.dynamic_text.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        self.render_module_action_form(ui, "dynamic-text");
    }
}
