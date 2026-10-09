//! Frame animation inputs, templates, previews, and result handling.

use super::{
    ArtifactAction, ArtifactRecord, Command, Database, Digest, OperationRecord, PathBuf, Screen,
    TrackContentApp, Value, egui, frame_animation_artifact_record, json,
    local_desktop_artifact_path, parse_hex_color, parse_run_timestamp_ms,
};

impl TrackContentApp {
    fn sync_frame_animation_inputs(&mut self) {
        if self.frame_animation.loaded_project_id != self.shell.project_id {
            self.frame_animation.loaded_project_id = self.shell.project_id.clone();
            self.frame_animation.report = None;
            self.frame_animation.preflight = None;
            self.frame_animation.selected_ids.clear();
            self.frame_animation.session = None;
            self.frame_animation.render = None;
            self.frame_animation.insert_result = None;
            self.frame_animation.capture_artifacts.clear();
            self.frame_animation.registered_run_id.clear();
            self.frame_animation.preview = None;
            self.frame_animation.error = None;
            self.frame_animation.notice = None;
            self.frame_animation.templates =
                crate::frame_animation::FrameAnimationTemplate::builtins();
            self.frame_animation.template = self.frame_animation.templates[0].clone();
            self.frame_animation.output_title = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id)
                .map(|_| "Animation des captures".to_owned())
                .unwrap_or_default();
            self.frame_animation.mode = "single".to_owned();
            self.frame_animation.capture_density = "auto".to_owned();
            self.frame_animation.capture_count = 30;
            self.frame_animation.duration = 5;
            self.frame_animation.audio = false;
            self.frame_animation.insert_at = "end".to_owned();
            self.frame_animation.insert_time = 0.0;
            if !self.shell.project_id.is_empty() {
                if let Ok(database) = Database::open() {
                    let key = format!("frame-animation.templates.{}", self.shell.project_id);
                    if let Ok(Some(raw)) = database.setting_text(&key) {
                        if let Ok(values) = serde_json::from_str::<Vec<Value>>(&raw) {
                            for value in values {
                                if let Ok(mut template) =
                                    crate::frame_animation::from_engine_json(&value)
                                {
                                    if !self
                                        .frame_animation
                                        .templates
                                        .iter()
                                        .any(|item| item.id == template.id)
                                    {
                                        if !template.id.starts_with("custom-") {
                                            template.id =
                                                format!("custom-{}", uuid::Uuid::new_v4());
                                        }
                                        self.frame_animation.templates.push(template);
                                    }
                                }
                            }
                        }
                    }
                    if let Ok(operations) = database.list_operations(&self.shell.project_id) {
                        let mut records = operations
                            .into_iter()
                            .filter(|operation| operation.tool_id == "frame-animation")
                            .collect::<Vec<_>>();
                        records.sort_by_key(|operation| std::cmp::Reverse(operation.created_at_ms));
                        for operation in records {
                            match operation.outputs.get("format").and_then(Value::as_str) {
                                Some("track-content-frame-animation-inspect")
                                    if self.frame_animation.report.is_none() =>
                                {
                                    self.frame_animation.report =
                                        operation.outputs.get("report").cloned()
                                }
                                Some("track-content-frame-animation-preflight")
                                    if self.frame_animation.preflight.is_none() =>
                                {
                                    self.frame_animation.preflight = Some(operation.outputs.clone())
                                }
                                Some("track-content-frame-animation-session")
                                    if self.frame_animation.session.is_none() =>
                                {
                                    self.frame_animation.session = Some(operation.outputs.clone());
                                    self.frame_animation.capture_artifacts = operation
                                        .outputs
                                        .get("artifacts")
                                        .and_then(Value::as_array)
                                        .cloned()
                                        .unwrap_or_default();
                                }
                                Some("track-content-frame-animation-render")
                                    if self.frame_animation.render.is_none() =>
                                {
                                    self.frame_animation.render = Some(operation.outputs.clone())
                                }
                                Some("track-content-frame-animation-insert")
                                    if self.frame_animation.insert_result.is_none() =>
                                {
                                    self.frame_animation.insert_result =
                                        Some(operation.outputs.clone())
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            return;
        };
        self.scripts
            .inputs
            .insert("projectId".to_owned(), self.shell.project_id.clone());
        self.scripts.inputs.insert(
            "draftId".to_owned(),
            project.draft_id.clone().unwrap_or_default(),
        );
        self.scripts
            .inputs
            .insert("projectTitle".to_owned(), project.title.clone());
        self.scripts.inputs.insert(
            "mediaIds".to_owned(),
            serde_json::to_string(&self.frame_animation.selected_ids.iter().collect::<Vec<_>>())
                .unwrap_or_else(|_| "[]".to_owned()),
        );
        self.scripts
            .inputs
            .insert("mode".to_owned(), self.frame_animation.mode.clone());
        self.scripts.inputs.insert(
            "captureDensity".to_owned(),
            self.frame_animation.capture_density.clone(),
        );
        self.scripts.inputs.insert(
            "captureCount".to_owned(),
            self.frame_animation.capture_count.to_string(),
        );
        self.scripts.inputs.insert(
            "duration".to_owned(),
            self.frame_animation.duration.to_string(),
        );
        self.scripts
            .inputs
            .insert("audio".to_owned(), self.frame_animation.audio.to_string());
        self.scripts.inputs.insert(
            "templateJson".to_owned(),
            self.frame_animation.template.to_engine_json().to_string(),
        );
        self.scripts.inputs.insert(
            "sessionId".to_owned(),
            self.frame_animation
                .session
                .as_ref()
                .and_then(|value| value.get("sessionId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        self.scripts.inputs.insert(
            "renderId".to_owned(),
            self.frame_animation
                .render
                .as_ref()
                .and_then(|value| value.get("renderId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        self.scripts.inputs.insert(
            "outputTitle".to_owned(),
            self.frame_animation.output_title.clone(),
        );
        self.scripts.inputs.insert(
            "insertAt".to_owned(),
            self.frame_animation.insert_at.clone(),
        );
        self.scripts.inputs.insert(
            "insertTime".to_owned(),
            format!("{:.1}", self.frame_animation.insert_time),
        );
    }

    fn persist_frame_animation_templates(&mut self) {
        let custom = self
            .frame_animation
            .templates
            .iter()
            .filter(|template| template.id.starts_with("custom-"))
            .map(crate::frame_animation::FrameAnimationTemplate::to_engine_json)
            .collect::<Vec<_>>();
        let value = serde_json::to_string(&custom).unwrap_or_else(|_| "[]".to_owned());
        let key = format!("frame-animation.templates.{}", self.shell.project_id);
        if let Err(error) =
            Database::open().and_then(|mut database| database.set_setting_text(&key, &value))
        {
            self.frame_animation.error = Some(format!(
                "Le template est utilisable, mais sa sauvegarde Desktop a échoué : {error}"
            ));
        }
    }

    fn invalidate_frame_animation_jobs(&mut self) {
        self.frame_animation.preflight = None;
        self.frame_animation.session = None;
        self.frame_animation.render = None;
        self.frame_animation.capture_artifacts.clear();
        self.frame_animation.preview = None;
    }

    pub(super) fn frame_animation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_frame_animation_inputs();
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}));
        }
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && !self.shell.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Animation des captures CapCut");
        ui.label("Inspecter la timeline, extraire les captures, choisir un template, rendre le MP4 et l’ajouter sur une nouvelle piste du brouillon lié.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Projet actif verrouillé").strong());
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    &self.shell.project_id
                }
            ));
            ui.label(format!(
                "draftId : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    &self.shell.draft_id
                }
            ));
            if let Some(project) = &active {
                ui.small(format!(
                    "Titre Studio : {} · titre CapCut : {}",
                    project.title,
                    project.capcut_title.as_deref().unwrap_or("non lié")
                ));
            }
            if !link_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet lié à un seul draftId dont le titre Studio correspond exactement au titre CapCut.");
            }
            if ui.button("Changer le projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });
        if !link_ready {
            self.render_module_action_shortcuts(ui, "frame-animation");
            return;
        }

        let mut invalidate_jobs = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Capture de la timeline").strong());
            ui.horizontal_wrapped(|ui| {
                ui.label("Mode");
                egui::ComboBox::from_id_salt("frame-animation-mode")
                    .selected_text(&self.frame_animation.mode)
                    .show_ui(ui, |ui| {
                        for (id, title) in [
                            ("single", "Une vidéo"),
                            ("multi", "Multi-sélection · sortie combinée"),
                            ("batch", "Batch · une sortie par vidéo"),
                        ] {
                            if ui
                                .selectable_value(
                                    &mut self.frame_animation.mode,
                                    id.to_owned(),
                                    title,
                                )
                                .changed()
                            {
                                if self.frame_animation.mode == "single" {
                                    self.frame_animation.selected_ids = self
                                        .frame_animation
                                        .selected_ids
                                        .iter()
                                        .take(1)
                                        .cloned()
                                        .collect();
                                }
                                invalidate_jobs = true;
                            }
                        }
                    });
                ui.label("Densité");
                egui::ComboBox::from_id_salt("frame-animation-density")
                    .selected_text(if self.frame_animation.capture_density == "auto" {
                        "Auto · 2 images/s"
                    } else {
                        "Manuelle · 30–150"
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut self.frame_animation.capture_density,
                                "auto".to_owned(),
                                "Auto · 2 images/s",
                            )
                            .changed()
                        {
                            invalidate_jobs = true;
                        }
                        if ui
                            .selectable_value(
                                &mut self.frame_animation.capture_density,
                                "manual".to_owned(),
                                "Manuelle · 30–150",
                            )
                            .changed()
                        {
                            invalidate_jobs = true;
                        }
                    });
                if self.frame_animation.capture_density == "manual"
                    && ui
                        .add(
                            egui::Slider::new(&mut self.frame_animation.capture_count, 30..=150)
                                .text("Captures par source"),
                        )
                        .changed()
                {
                    invalidate_jobs = true;
                }
                if ui
                    .add(
                        egui::Slider::new(&mut self.frame_animation.duration, 1..=5)
                            .text("Durée · secondes"),
                    )
                    .changed()
                {
                    invalidate_jobs = true;
                }
                if ui
                    .checkbox(
                        &mut self.frame_animation.audio,
                        "Extraire les extraits audio",
                    )
                    .changed()
                {
                    invalidate_jobs = true;
                }
            });
        });

        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Vidéos visibles dans le brouillon").strong());
            ui.small("Inspecte le brouillon puis coche explicitement les médias. Aucune sélection n’est déduite automatiquement.");
            let media = self
                .frame_animation
                .report
                .as_ref()
                .and_then(|report| report.get("media"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucun rapport chargé.");
                if ui.button("Inspecter le brouillon CapCut").clicked() {
                    self.shell.module_action_id = "capcut.frame-animation-inspect".to_owned();
                    self.scripts.selected_id = self.shell.module_action_id.clone();
                }
            } else {
                egui::ScrollArea::vertical()
                    .max_height(230.0)
                    .show(ui, |ui| {
                        for item in &media {
                            let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else {
                                continue;
                            };
                            let blockers = item
                                .get("blockers")
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            let blocked = !blockers.is_empty()
                                || item.get("available").and_then(Value::as_bool) != Some(true);
                            let mut selected = self.frame_animation.selected_ids.contains(media_id);
                            let label = format!(
                                "{} · {} portion(s) · {}",
                                item.get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Vidéo sans nom"),
                                item.get("occurrenceCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                item.get("duration")
                                    .and_then(Value::as_f64)
                                    .map(|seconds| format!("{seconds:.1} s"))
                                    .unwrap_or_else(|| "durée inconnue".to_owned())
                            );
                            if ui
                                .add_enabled(!blocked, egui::Checkbox::new(&mut selected, label))
                                .changed()
                            {
                                if selected {
                                    if self.frame_animation.mode == "single" {
                                        self.frame_animation.selected_ids.clear();
                                    }
                                    self.frame_animation
                                        .selected_ids
                                        .insert(media_id.to_owned());
                                } else {
                                    self.frame_animation.selected_ids.remove(media_id);
                                }
                                invalidate_jobs = true;
                            }
                            if blocked {
                                for blocker in blockers.iter().filter_map(Value::as_str) {
                                    ui.colored_label(crate::ui_theme::error(ui), blocker);
                                }
                            }
                            if let Some(warnings) = item.get("warnings").and_then(Value::as_array) {
                                for warning in warnings.iter().filter_map(Value::as_str) {
                                    ui.colored_label(crate::ui_theme::warning(ui), warning);
                                }
                            }
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.frame_animation.selected_ids = media
                            .iter()
                            .filter(|item| {
                                item.get("available").and_then(Value::as_bool) == Some(true)
                                    && item
                                        .get("blockers")
                                        .and_then(Value::as_array)
                                        .is_none_or(Vec::is_empty)
                            })
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        if self.frame_animation.mode == "single" {
                            self.frame_animation.selected_ids = self
                                .frame_animation
                                .selected_ids
                                .iter()
                                .take(1)
                                .cloned()
                                .collect();
                        }
                        invalidate_jobs = true;
                    }
                    if ui.button("Tout désélectionner").clicked() {
                        self.frame_animation.selected_ids.clear();
                        invalidate_jobs = true;
                    }
                    ui.label(format!(
                        "{} vidéo(s) sélectionnée(s)",
                        self.frame_animation.selected_ids.len()
                    ));
                });
            }
        });

        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Templates et réglages").strong());
            ui.horizontal_wrapped(|ui| {
                for template in &self.frame_animation.templates {
                    if ui
                        .selectable_label(
                            self.frame_animation.template.id == template.id,
                            &template.name,
                        )
                        .clicked()
                    {
                        self.frame_animation.template = template.clone();
                        invalidate_jobs = true;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut changed = false;
                ui.label("Nom");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.frame_animation.template.name)
                            .desired_width(180.0),
                    )
                    .changed();
                ui.label("Mise en page");
                egui::ComboBox::from_id_salt("frame-animation-layout")
                    .selected_text(&self.frame_animation.template.layout)
                    .show_ui(ui, |ui| {
                        for value in [
                            "flipbook",
                            "photo-montage",
                            "collage",
                            "filmstrip",
                            "cards",
                            "grid",
                        ] {
                            changed |= ui
                                .selectable_value(
                                    &mut self.frame_animation.template.layout,
                                    value.to_owned(),
                                    value,
                                )
                                .changed();
                        }
                    });
                ui.label("Ordre");
                egui::ComboBox::from_id_salt("frame-animation-order")
                    .selected_text(&self.frame_animation.template.order)
                    .show_ui(ui, |ui| {
                        for value in ["chronological", "reverse", "ping-pong"] {
                            changed |= ui
                                .selectable_value(
                                    &mut self.frame_animation.template.order,
                                    value.to_owned(),
                                    value,
                                )
                                .changed();
                        }
                    });
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.frame_animation.template.intensity, 0.0..=1.0)
                            .text("Intensité"),
                    )
                    .changed();
                ui.label("Mouvement");
                egui::ComboBox::from_id_salt("frame-animation-motion")
                    .selected_text(&self.frame_animation.template.motion)
                    .show_ui(ui, |ui| {
                        for value in ["none", "zoom-in", "zoom-out", "pan"] {
                            changed |= ui
                                .selectable_value(
                                    &mut self.frame_animation.template.motion,
                                    value.to_owned(),
                                    value,
                                )
                                .changed();
                        }
                    });
                ui.label("Transition");
                egui::ComboBox::from_id_salt("frame-animation-transition")
                    .selected_text(&self.frame_animation.template.transition)
                    .show_ui(ui, |ui| {
                        for value in ["cut", "crossfade", "flash", "slide"] {
                            changed |= ui
                                .selectable_value(
                                    &mut self.frame_animation.template.transition,
                                    value.to_owned(),
                                    value,
                                )
                                .changed();
                        }
                    });
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.frame_animation.template.gap, 0..=80)
                            .text("Espacement"),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.frame_animation.template.hero_count, 4..=30)
                            .text("Images fortes"),
                    )
                    .changed();
                let mut background = parse_hex_color(&self.frame_animation.template.background)
                    .unwrap_or(egui::Color32::from_rgb(9, 9, 11));
                let mut accent = parse_hex_color(&self.frame_animation.template.accent)
                    .unwrap_or(egui::Color32::WHITE);
                ui.label("Fond");
                if ui.color_edit_button_srgba(&mut background).changed() {
                    self.frame_animation.template.background = format!(
                        "#{:02x}{:02x}{:02x}",
                        background.r(),
                        background.g(),
                        background.b()
                    );
                    changed = true;
                }
                ui.label("Accent");
                if ui.color_edit_button_srgba(&mut accent).changed() {
                    self.frame_animation.template.accent =
                        format!("#{:02x}{:02x}{:02x}", accent.r(), accent.g(), accent.b());
                    changed = true;
                }
                if changed {
                    if !self.frame_animation.template.id.starts_with("custom-") {
                        self.frame_animation.template.id =
                            format!("custom-{}", uuid::Uuid::new_v4());
                    }
                    self.frame_animation.template.clamp();
                    if let Some(existing) = self
                        .frame_animation
                        .templates
                        .iter_mut()
                        .find(|item| item.id == self.frame_animation.template.id)
                    {
                        *existing = self.frame_animation.template.clone();
                    } else {
                        self.frame_animation
                            .templates
                            .push(self.frame_animation.template.clone());
                    }
                    self.persist_frame_animation_templates();
                    invalidate_jobs = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Importer JSON depuis");
                ui.add(
                    egui::TextEdit::singleline(&mut self.frame_animation.import_path)
                        .desired_width(300.0)
                        .hint_text("Chemin d’un template JSON"),
                );
                if ui.button("Importer et enregistrer").clicked() {
                    let imported = std::fs::read_to_string(&self.frame_animation.import_path)
                        .map_err(|error| error.to_string())
                        .and_then(|raw| {
                            serde_json::from_str::<Value>(&raw).map_err(|error| error.to_string())
                        })
                        .and_then(|value| crate::frame_animation::from_engine_json(&value));
                    match imported {
                        Ok(mut template) => {
                            template.id = format!("custom-{}", uuid::Uuid::new_v4());
                            self.frame_animation.template = template.clone();
                            self.frame_animation.templates.push(template);
                            self.persist_frame_animation_templates();
                            invalidate_jobs = true;
                            self.frame_animation.notice =
                                Some("Template importé et enregistré dans Desktop.".to_owned());
                            self.frame_animation.error = None;
                        }
                        Err(error) => {
                            self.frame_animation.error =
                                Some(format!("Import du template impossible : {error}"))
                        }
                    }
                }
                ui.label("Exporter vers");
                ui.add(
                    egui::TextEdit::singleline(&mut self.frame_animation.export_path)
                        .desired_width(300.0)
                        .hint_text("Chemin .json"),
                );
                if ui.button("Exporter JSON").clicked() {
                    let destination = if self.frame_animation.export_path.trim().is_empty() {
                        crate::desktop_data::local_root_os()
                            .map(PathBuf::from)
                            .map(|root| {
                                root.join("TrackContent/Desktop/exports")
                                    .join(format!("{}.json", self.frame_animation.template.id))
                            })
                    } else {
                        Some(PathBuf::from(self.frame_animation.export_path.trim()))
                    };
                    let result = destination
                        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())
                        .and_then(|path| {
                            if path.exists() {
                                return Err(format!("Le fichier existe déjà : {}", path.display()));
                            }
                            if let Some(parent) = path.parent() {
                                std::fs::create_dir_all(parent)
                                    .map_err(|error| error.to_string())?;
                            }
                            let body = serde_json::to_string_pretty(
                                &self.frame_animation.template.to_engine_json(),
                            )
                            .map_err(|error| error.to_string())?;
                            std::fs::write(&path, format!("{body}\n"))
                                .map_err(|error| error.to_string())?;
                            Ok(path)
                        });
                    match result {
                        Ok(path) => {
                            self.frame_animation.export_path = path.display().to_string();
                            self.frame_animation.notice =
                                Some(format!("Template exporté : {}", path.display()));
                            self.frame_animation.error = None;
                        }
                        Err(error) => self.frame_animation.error = Some(error),
                    }
                }
            });
        });

        let selected_duration = self
            .frame_animation
            .report
            .as_ref()
            .and_then(|report| report.get("media"))
            .and_then(Value::as_array)
            .map(|media| {
                media
                    .iter()
                    .filter(|item| {
                        item.get("mediaId")
                            .and_then(Value::as_str)
                            .is_some_and(|id| self.frame_animation.selected_ids.contains(id))
                    })
                    .flat_map(|item| {
                        item.get("occurrences")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default()
                    })
                    .filter(|occurrence| {
                        occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                    })
                    .map(|occurrence| {
                        occurrence
                            .get("targetDuration")
                            .and_then(Value::as_f64)
                            .unwrap_or_default()
                    })
                    .sum::<f64>()
            })
            .unwrap_or_default();
        let captures = if self.frame_animation.capture_density == "manual" {
            self.frame_animation.capture_count
        } else {
            (selected_duration * 2.0).ceil().clamp(30.0, 150.0) as u32
        };
        let total_captures = captures
            * if self.frame_animation.mode == "batch" {
                self.frame_animation.selected_ids.len().max(1) as u32
            } else {
                1
            };
        ui.label(format!("{total_captures} capture(s) prévues · {selected_duration:.1} s de timeline · sortie {} s", self.frame_animation.duration));
        ui.horizontal_wrapped(|ui| {
            ui.label("Nom de la piste CapCut");
            ui.add(
                egui::TextEdit::singleline(&mut self.frame_animation.output_title)
                    .desired_width(340.0),
            );
            ui.label("Insertion");
            egui::ComboBox::from_id_salt("frame-animation-insert-at")
                .selected_text(if self.frame_animation.insert_at == "end" {
                    "Fin du montage"
                } else {
                    "Timecode manuel"
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.frame_animation.insert_at,
                        "end".to_owned(),
                        "Fin du montage",
                    );
                    ui.selectable_value(
                        &mut self.frame_animation.insert_at,
                        "manual".to_owned(),
                        "Timecode manuel",
                    );
                });
            if self.frame_animation.insert_at == "manual" {
                ui.add(
                    egui::DragValue::new(&mut self.frame_animation.insert_time)
                        .range(0.0..=1_000_000.0)
                        .speed(0.1)
                        .suffix(" s"),
                );
            }
        });
        if invalidate_jobs {
            self.invalidate_frame_animation_jobs();
        }
        self.sync_frame_animation_inputs();
        if let Some(preflight) = &self.frame_animation.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        if preflight.get("status").and_then(Value::as_str) == Some("ready") {
                            "Précontrôle prêt"
                        } else {
                            "Précontrôle bloqué"
                        },
                    )
                    .strong(),
                );
                for blocker in preflight
                    .get("blockers")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    ui.colored_label(crate::ui_theme::error(ui), blocker);
                }
                if let Some(resources) = preflight.get("resources") {
                    ui.small(format!("Ressources RAM/CPU/locks : {resources}"));
                }
            });
        }
        self.render_module_action_shortcuts(ui, "frame-animation");
        self.render_frame_animation_result(ui);
        if let Some(notice) = &self.frame_animation.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(error) = &self.frame_animation.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(module) = crate::tool_catalog::find_module("frame-animation") {
            ui.colored_label(crate::ui_theme::warning(ui), module.native_status);
        }
    }

    fn render_frame_animation_result(&mut self, ui: &mut egui::Ui) {
        if let Some(session) = &self.frame_animation.session {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Session de captures").strong());
                ui.label(format!(
                    "{} · {} · {} / {} image(s)",
                    session
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .unwrap_or("session inconnue"),
                    session
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("état inconnu"),
                    session
                        .get("captures")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len),
                    session
                        .get("captureCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if let Some(error) = session
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
        }
        let images = self
            .frame_animation
            .capture_artifacts
            .iter()
            .filter(|item| item.get("kind").and_then(Value::as_str) == Some("image"))
            .cloned()
            .collect::<Vec<_>>();
        if !images.is_empty() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Captures consultables · {} image(s)",
                        images.len()
                    ))
                    .strong(),
                );
                egui::ScrollArea::horizontal()
                    .max_height(48.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (index, image) in images.iter().enumerate() {
                                let title = image
                                    .pointer("/metadata/sourceTimestamp")
                                    .and_then(Value::as_f64)
                                    .map(|seconds| format!("{seconds:.1} s"))
                                    .unwrap_or_else(|| format!("Image {}", index + 1));
                                if ui
                                    .selectable_label(
                                        self.frame_animation.selected_capture == index,
                                        title,
                                    )
                                    .clicked()
                                {
                                    self.frame_animation.selected_capture = index;
                                    self.frame_animation.preview = None;
                                    self.frame_animation.preview_pending_ref = None;
                                }
                            }
                        });
                    });
                if let Some(item) =
                    images.get(self.frame_animation.selected_capture.min(images.len() - 1))
                {
                    let storage_ref = item
                        .get("storageRef")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    match frame_animation_artifact_record(&self.shell.project_id, item) {
                        Ok(artifact) => self.load_frame_animation_preview(ui.ctx(), &artifact),
                        Err(reason) => self.frame_animation.error = Some(reason),
                    }
                    if let Some((_, texture)) = &self.frame_animation.preview {
                        ui.add(
                            egui::Image::new((texture.id(), texture.size_vec2()))
                                .max_width(800.0)
                                .max_height(520.0),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(storage_ref.clone());
                        }
                        if ui.button("Ouvrir l’image").clicked() {
                            self.open_frame_animation_path(&storage_ref);
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.frame_animation.save_path)
                                .desired_width(400.0)
                                .hint_text("Enregistrer sous… chemin de destination"),
                        );
                        if ui.button("Enregistrer une copie").clicked() {
                            match frame_animation_artifact_record(&self.shell.project_id, item) {
                                Ok(artifact) => self.save_frame_animation_artifact(&artifact),
                                Err(reason) => self.frame_animation.error = Some(reason),
                            }
                        }
                    });
                }
            });
        }
        if let Some(render) = self.frame_animation.render.clone() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Rendu MP4").strong());
                ui.label(format!(
                    "{} · {} · {:.0} %",
                    render
                        .get("renderId")
                        .and_then(Value::as_str)
                        .unwrap_or("rendu inconnu"),
                    render
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("état inconnu"),
                    render
                        .get("progress")
                        .and_then(Value::as_f64)
                        .unwrap_or_default()
                        * 100.0
                ));
                if let Some(error) = render
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                for item in render
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|item| item.get("kind").and_then(Value::as_str) == Some("video"))
                {
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("animation.mp4")
                        .to_owned();
                    let path = item
                        .get("storageRef")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(name);
                        if ui.button("Ouvrir la vidéo").clicked() {
                            self.open_frame_animation_path(&path);
                        }
                        if ui.button("Copier le chemin vidéo").clicked() {
                            ui.ctx().copy_text(path.clone());
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.frame_animation.save_path)
                                .desired_width(350.0)
                                .hint_text("Enregistrer sous…"),
                        );
                        if ui.button("Enregistrer une copie").clicked() {
                            match frame_animation_artifact_record(&self.shell.project_id, item) {
                                Ok(artifact) => self.save_frame_animation_artifact(&artifact),
                                Err(reason) => self.frame_animation.error = Some(reason),
                            }
                        }
                    });
                }
            });
        }
        if let Some(result) = self.frame_animation.insert_result.clone() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Piste ajoutée au brouillon CapCut lié").strong());
                if let Some(target) = result.pointer("/result/target") {
                    ui.label(format!(
                        "{} · draftId {}",
                        result
                            .pointer("/result/audit/appendedTrack")
                            .and_then(Value::as_str)
                            .unwrap_or("Animation des captures"),
                        target.get("draftId").and_then(Value::as_str).unwrap_or("—")
                    ));
                    ui.small(format!("Brouillon exact : {} · pistes existantes conservées : {} · miroirs synchronisés : {}",
                        result.pointer("/result/audit/sameDraft").and_then(Value::as_bool).unwrap_or(false),
                        result.pointer("/result/audit/existingTracksPreserved").and_then(Value::as_bool).unwrap_or(false),
                        result.pointer("/result/audit/mirrorsInSync").and_then(Value::as_bool).unwrap_or(false)));
                    if ui.button("Copier le reçu d’insertion").clicked() {
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(&result).unwrap_or_default());
                    }
                }
            });
        }
        if let Some(report) = &self.frame_animation.report {
            let mut text = serde_json::to_string_pretty(report).unwrap_or_default();
            ui.collapsing("Rapport complet d’inspection", |ui| {
                if ui.button("Copier le rapport JSON").clicked() {
                    ui.ctx().copy_text(text.clone());
                }
                egui::ScrollArea::vertical()
                    .max_height(250.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .interactive(false)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        }
    }

    fn load_frame_animation_preview(&mut self, _ctx: &egui::Context, artifact: &ArtifactRecord) {
        if self
            .frame_animation
            .preview
            .as_ref()
            .is_some_and(|(path, _)| path == &artifact.storage_ref)
            || self.frame_animation.preview_pending_ref.as_deref()
                == Some(artifact.storage_ref.as_str())
            || self.artifacts.jobs.busy()
        {
            return;
        }
        if self.start_artifact_job(artifact, ArtifactAction::Image) {
            self.frame_animation.preview_pending_ref = Some(artifact.storage_ref.clone());
        }
    }

    fn open_frame_animation_path(&mut self, storage_ref: &str) {
        let result = local_desktop_artifact_path(storage_ref).and_then(|path| {
            Command::new("explorer.exe")
                .arg(path)
                .spawn()
                .map(|_| ())
                .map_err(|error| format!("Impossible d’ouvrir le fichier : {error}"))
        });
        if let Err(error) = result {
            self.frame_animation.error = Some(error);
        }
    }

    fn save_frame_animation_artifact(&mut self, artifact: &ArtifactRecord) {
        let destination = PathBuf::from(self.frame_animation.save_path.trim());
        if destination.as_os_str().is_empty() {
            self.frame_animation.error =
                Some("Saisis un chemin de destination pour enregistrer une copie.".into());
            return;
        }
        if let Some(parent) = destination
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            if let Err(error) = std::fs::create_dir_all(parent) {
                self.frame_animation.error =
                    Some(format!("Impossible de préparer le dossier : {error}"));
                return;
            }
        }
        if self.start_artifact_job(artifact, ArtifactAction::Export(destination)) {
            self.frame_animation.error = None;
            self.frame_animation.notice = None;
        }
    }

    pub(super) fn process_frame_animation_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("capcut.frame-animation-") {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.frame_animation.registered_run_id == run_id {
            return;
        }
        self.frame_animation.registered_run_id = run_id.to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let failure = (|| -> Result<(Value, Vec<ArtifactRecord>, PathBuf), String> {
            let summary = run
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
                        .and_then(|text| serde_json::from_str::<Value>(text).ok())
                })
                .ok_or_else(|| {
                    run.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Le run n’a pas produit de reçu JSON natif.")
                        .to_owned()
                })?;
            if summary.get("format").and_then(Value::as_str)
                != Some("track-content-frame-animation-cli-receipt")
                || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || summary.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
            {
                return Err(
                    "Le reçu résumé ne correspond pas au projet Desktop et au brouillon lié."
                        .to_owned(),
                );
            }
            let summary_path = summary
                .get("receiptPath")
                .and_then(Value::as_str)
                .ok_or_else(|| "Le reçu ne fournit pas son chemin Desktop.".to_owned())?;
            let receipt_path = local_desktop_artifact_path(summary_path)?;
            let receipt_bytes = std::fs::read(&receipt_path)
                .map_err(|error| format!("Impossible de lire le reçu complet : {error}"))?;
            let receipt_sha = format!("{:x}", sha2::Sha256::digest(&receipt_bytes));
            if receipt_sha
                != summary
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                || Some(receipt_bytes.len() as u64)
                    != summary.get("sizeBytes").and_then(Value::as_u64)
            {
                return Err(
                    "L’empreinte ou la taille du reçu complet ne correspond pas au reçu résumé."
                        .to_owned(),
                );
            }
            let receipt: Value = serde_json::from_slice(&receipt_bytes)
                .map_err(|error| format!("Le reçu complet est JSON invalide : {error}"))?;
            if receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt
                    .get("draftId")
                    .and_then(Value::as_str)
                    .or_else(|| receipt.get("sourceDraftId").and_then(Value::as_str))
                    != Some(draft_id.as_str())
            {
                return Err("Le reçu complet vise un autre projectId ou draftId.".to_owned());
            }
            let expected_format = match script_id {
                "capcut.frame-animation-inspect" => "track-content-frame-animation-inspect",
                "capcut.frame-animation-preflight" => "track-content-frame-animation-preflight",
                "capcut.frame-animation-capture" => "track-content-frame-animation-session",
                "capcut.frame-animation-render" => "track-content-frame-animation-render",
                "capcut.frame-animation-insert" => "track-content-frame-animation-insert",
                _ => return Err("Commande d’animation frame inconnue.".to_owned()),
            };
            if receipt.get("format").and_then(Value::as_str) != Some(expected_format)
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
            {
                return Err(format!(
                    "Le reçu ne correspond pas au contrat v1 attendu ({expected_format})."
                ));
            }
            let project = self
                .project_catalog
                .projects
                .iter()
                .find(|item| item.project_id == project_id)
                .ok_or_else(|| "Le projet natif n’existe plus dans la bibliothèque.".to_owned())?;
            let expected_title = run
                .pointer("/inputs/projectTitle")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if project.draft_id.as_deref() != Some(draft_id.as_str())
                || project.title != expected_title
                || project.capcut_title.as_deref() != Some(expected_title)
            {
                return Err("Le reçu ne correspond plus à la liaison persistante et aux titres exacts du projet.".to_owned());
            }
            if script_id == "capcut.frame-animation-inspect"
                && (receipt.pointer("/report/draftId").and_then(Value::as_str)
                    != Some(draft_id.as_str())
                    || receipt.pointer("/report/name").and_then(Value::as_str)
                        != Some(expected_title))
            {
                return Err(
                    "Le rapport d’inspection ne correspond pas au brouillon et au titre lié."
                        .to_owned(),
                );
            }
            if script_id == "capcut.frame-animation-insert" {
                let result = receipt
                    .get("result")
                    .ok_or_else(|| "Le reçu d’insertion ne contient aucun résultat.".to_owned())?;
                if receipt.get("status").and_then(Value::as_str) != Some("completed")
                    || result.get("safeAppend").and_then(Value::as_bool) != Some(true)
                    || result.pointer("/audit/sameDraft").and_then(Value::as_bool) != Some(true)
                    || result
                        .pointer("/audit/existingTracksPreserved")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || result
                        .pointer("/audit/mirrorsInSync")
                        .and_then(Value::as_bool)
                        != Some(true)
                {
                    return Err("L’ajout CapCut n’a pas passé le contrôle du brouillon lié et des timelines.".to_owned());
                }
                let target = result
                    .get("target")
                    .ok_or_else(|| "Le résultat ne donne pas le brouillon cible.".to_owned())?;
                if target.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                    || target.get("name").and_then(Value::as_str) != Some(expected_title)
                    || result
                        .pointer("/audit/appendedTrack")
                        .and_then(Value::as_str)
                        != run.pointer("/inputs/outputTitle").and_then(Value::as_str)
                {
                    return Err(
                        "Le résultat ne vise pas le draftId, le titre et la piste attendus."
                            .to_owned(),
                    );
                }
            }
            let mut artifacts = Vec::new();
            for (index, item) in receipt
                .get("artifacts")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let storage_ref =
                    item.get("storageRef")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            format!("L’artefact {} ne donne pas de chemin Desktop.", index + 1)
                        })?;
                let path = local_desktop_artifact_path(storage_ref)?;
                let bytes = std::fs::read(&path).map_err(|error| {
                    format!("Impossible de vérifier {} : {error}", path.display())
                })?;
                let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
                if actual_sha
                    != item
                        .get("sha256")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                    || Some(bytes.len() as u64) != item.get("sizeBytes").and_then(Value::as_u64)
                {
                    return Err(format!(
                        "L’empreinte de l’artefact {} est invalide.",
                        item.get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("sans nom")
                    ));
                }
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("frame-animation-agent-{run_id}-{index}"),
                    project_id: project_id.clone(),
                    tool_id: "frame-animation".to_owned(),
                    kind: item
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or("report")
                        .to_owned(),
                    name: item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Résultat Frame Animation")
                        .to_owned(),
                    mime_type: item
                        .get("mimeType")
                        .and_then(Value::as_str)
                        .unwrap_or("application/json")
                        .to_owned(),
                    storage_ref: path.display().to_string(),
                    sha256: actual_sha,
                    prompt: None,
                    metadata: item
                        .get("metadata")
                        .cloned()
                        .unwrap_or_else(|| json!({"agentRunId": run_id})),
                    created_at_ms,
                    updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                });
            }
            artifacts.push(ArtifactRecord {
                artifact_id: format!("frame-animation-agent-{run_id}-receipt"),
                project_id: project_id.clone(),
                tool_id: "frame-animation".to_owned(),
                kind: "report".to_owned(),
                name: format!("Reçu complet · {script_id}"),
                mime_type: "application/json".to_owned(),
                storage_ref: receipt_path.display().to_string(),
                sha256: receipt_sha,
                prompt: None,
                metadata: json!({"scriptId": script_id, "agentRunId": run_id}),
                created_at_ms,
                updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
            });
            Ok((receipt, artifacts, receipt_path))
        })();

        let (receipt, artifacts) = match failure {
            Ok((receipt, artifacts, _receipt_path)) => (receipt, artifacts),
            Err(reason) => {
                self.record_frame_animation_failure(
                    run,
                    &reason,
                    &project_id,
                    &draft_id,
                    created_at_ms,
                    started_at_ms,
                    completed_at_ms,
                );
                return;
            }
        };
        let receipt_status = receipt
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("completed");
        let operation_status = if status != "completed" || receipt_status == "failed" {
            "failed"
        } else if receipt_status == "blocked" {
            "blocked"
        } else {
            "completed"
        };
        let operation = OperationRecord {
            operation_id: format!("frame-animation-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "frame-animation".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: receipt.clone(),
            error: if operation_status == "failed" {
                receipt
                    .get("error")
                    .and_then(Value::as_str)
                    .or_else(|| run.get("error").and_then(Value::as_str))
                    .map(str::to_owned)
            } else {
                None
            },
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(start, end)| (end - start).max(0)),
        };
        let save_result = Database::open().and_then(|mut database| {
            if artifacts.is_empty() {
                database.save_operation_record(&operation)?;
            } else {
                database.save_operation_and_artifacts(&operation, &artifacts)?;
            }
            Ok((
                database.list_operations(&project_id)?,
                database.list_artifacts(&project_id)?,
            ))
        });
        match save_result {
            Ok((operations, registered_artifacts)) => {
                self.shell.operations = operations; self.shell.artifacts = registered_artifacts;
                self.frame_animation.error = None;
                if project_id == self.shell.project_id {
                    match script_id {
                        "capcut.frame-animation-inspect" => { self.frame_animation.report = receipt.get("report").cloned(); self.frame_animation.preflight = None; }
                        "capcut.frame-animation-preflight" => self.frame_animation.preflight = Some(receipt.clone()),
                        "capcut.frame-animation-capture" => {
                            self.frame_animation.session = Some(receipt.clone());
                            self.frame_animation.capture_artifacts = receipt.get("artifacts").and_then(Value::as_array).cloned().unwrap_or_default();
                            self.frame_animation.render = None;
                            self.frame_animation.selected_capture = 0;
                            self.frame_animation.preview = None;
                        }
                        "capcut.frame-animation-render" => self.frame_animation.render = Some(receipt.clone()),
                        "capcut.frame-animation-insert" => {
                            self.frame_animation.insert_result = Some(receipt.clone());
                        }
                        _ => {}
                    }
                    self.frame_animation.notice = Some(if operation_status == "blocked" { "Précontrôle enregistré; des gardes bloquent cette action.".to_owned() }
                        else if operation_status == "failed" { "L’opération Frame Animation a échoué; consulte son message et ses journaux.".to_owned() }
                        else { "Résultat, fichiers et empreintes enregistrés dans le centre d’opérations Desktop.".to_owned() });
                    if operation_status == "failed" { self.frame_animation.error = operation.error.clone(); }
                }
                self.refresh_operations();
            }
            Err(error) => self.record_frame_animation_failure(run, &format!("Le résultat existe, mais son enregistrement atomique dans SQLite a échoué : {error}"), &project_id, &draft_id, created_at_ms, started_at_ms, completed_at_ms),
        }
    }

    fn record_frame_animation_failure(
        &mut self,
        run: &Value,
        reason: &str,
        project_id: &str,
        draft_id: &str,
        created_at_ms: i64,
        started_at_ms: Option<i64>,
        completed_at_ms: Option<i64>,
    ) {
        self.frame_animation.error = Some(reason.to_owned());
        if project_id.is_empty() || project_id == "desktop-global" {
            return;
        }
        let operation = OperationRecord {
            operation_id: format!(
                "frame-animation-agent-{}",
                run.get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
            ),
            project_id: project_id.to_owned(),
            draft_id: (!draft_id.is_empty()).then(|| draft_id.to_owned()),
            tool_id: "frame-animation".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({"scriptId": run.get("scriptId")}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: Value::Null,
            error: Some(reason.to_owned()),
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => self.refresh_operations(),
            Err(error) => {
                self.frame_animation.error = Some(format!(
                    "{reason} · échec aussi de l’enregistrement dans SQLite : {error}"
                ))
            }
        }
    }
}
