//! Media catalog and media module UI.

use super::{
    ArtifactRecord, Database, OperationRecord, Screen, TrackContentApp, TryRecvError, Value, egui,
    json, media_detail_label, media_filter_combo, mpsc,
};

pub(super) enum MediaLoadMessage {
    Finished {
        project_id: String,
        result: Result<
            (
                i64,
                Vec<crate::media::ContentMediaRecord>,
                Vec<OperationRecord>,
            ),
            String,
        >,
    },
}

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
            self.media.records.clear();
            self.media.loaded_project_id.clear();
            self.media.loaded_revision = 0;
            self.media.load_rx = None;
            self.media.loading_project_id = None;
            self.media.load_failed_project_id = None;
            self.media.error =
                Some("Sélectionne un projet natif avant de classifier ses médias.".to_owned());
            return;
        }
        if self.media.loaded_project_id == self.shell.project_id {
            return;
        }
        if self.media.dirty && !self.media.loaded_project_id.is_empty() {
            self.media.error = Some(format!(
                "Le catalogue non enregistré appartient à {}; enregistre-le ou recharge explicitement ce projet avant d’en changer.",
                self.media.loaded_project_id
            ));
            return;
        }
        let project_id = self.shell.project_id.clone();
        if self.media.loading_project_id.as_deref() == Some(&project_id)
            || self.media.load_failed_project_id.as_deref() == Some(&project_id)
        {
            return;
        }
        self.media.records.clear();
        self.media.loaded_project_id.clear();
        self.media.loaded_revision = 0;
        self.media.dirty = false;
        let (sender, receiver) = mpsc::channel();
        self.media.loading_project_id = Some(project_id.clone());
        self.media.load_failed_project_id = None;
        self.media.load_rx = Some(receiver);
        self.media.error = None;
        self.media.notice = Some(format!("Chargement du catalogue du projet {project_id}…"));
        std::thread::spawn(move || {
            let result = Database::open().and_then(|database| {
                let (revision, content) = database.load_project_revision(&project_id)?;
                let artifacts: Vec<ArtifactRecord> = database.list_artifacts(&project_id)?;
                let desktop_assets = database.list_project_media_assets(&project_id)?;
                let operations = database.list_operations(&project_id)?;
                let artifact_values = crate::media::artifact_values(&artifacts);
                let desktop_asset_values = crate::media::media_asset_values(&desktop_assets);
                let records = crate::media::reconcile_catalog(
                    &content,
                    &artifact_values,
                    &desktop_asset_values,
                    None,
                    &crate::media::now_iso8601(),
                );
                Ok((revision, records, operations))
            });
            let _ = sender.send(MediaLoadMessage::Finished { project_id, result });
        });
    }

    pub(super) fn poll_media_catalog_load(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.media.load_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(MediaLoadMessage::Finished { project_id, result }) => {
                self.media.loading_project_id = None;
                if project_id != self.shell.project_id {
                    return;
                }
                match result {
                    Ok((revision, records, operations)) => {
                        self.media.records = records;
                        self.media.loaded_revision = revision;
                        self.media.loaded_project_id = project_id;
                        self.media.dirty = false;
                        self.media.load_failed_project_id = None;
                        self.shell.operations = operations;
                        self.media.error = None;
                        self.media.notice = Some(format!(
                            "Catalogue chargé depuis la révision {revision} du projet."
                        ));
                    }
                    Err(error) => {
                        self.media.load_failed_project_id = Some(project_id);
                        self.media.error = Some(error);
                        self.media.notice = None;
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.media.load_rx = Some(receiver);
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                if let Some(project_id) = self.media.loading_project_id.take()
                    && project_id == self.shell.project_id
                {
                    self.media.load_failed_project_id = Some(project_id);
                    self.media.error = Some(
                        "Le chargement du catalogue s’est interrompu avant son résultat."
                            .to_owned(),
                    );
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
        if !self.media.dirty {
            self.media.notice = Some(format!(
                "Aucune modification à enregistrer · révision {}.",
                self.media.loaded_revision
            ));
            return;
        }
        let project_id = self.shell.project_id.clone();
        let started_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let summary = crate::media::summarize(&self.media.records);
        let operation = OperationRecord {
            operation_id: format!("media-catalog-{}", uuid::Uuid::new_v4().simple()),
            project_id: project_id.clone(),
            draft_id: None,
            tool_id: "media".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"catalogVersion": 4}),
            inputs: json!({"expectedRevision": self.media.loaded_revision, "mediaCount": summary.media_count}),
            outputs: json!({"localRevision": self.media.loaded_revision + 1, "classification": summary.classification, "classifiedCount": summary.classified_count, "unclassifiedCount": summary.unclassified_count}),
            error: None,
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(started_at_ms),
            duration_ms: Some(0),
        };
        let result = Database::open().and_then(|mut database| {
            let (current_revision, mut content) = database.load_project_revision(&project_id)?;
            if current_revision != self.media.loaded_revision {
                return Err(format!("Le projet est maintenant à la révision {current_revision}; tes modifications restent en mémoire. Recharge avant de les enregistrer."));
            }
            let object = content.as_object_mut().ok_or_else(|| "Le contenu actif du projet n’est pas un objet JSON.".to_owned())?;
            object.insert("media".to_owned(), serde_json::to_value(&self.media.records)
                .map_err(|error| format!("Impossible de préparer le catalogue à sauvegarder : {error}"))?);
            database.save_project_revision_and_operation(&project_id, current_revision, &content, &operation)
        });
        match result {
            Ok(revision) => {
                self.media.loaded_revision = revision;
                self.media.dirty = false;
                self.media.notice = Some(format!(
                    "Catalogue enregistré dans la révision locale {revision}."
                ));
                self.refresh_projects();
                self.refresh_operations();
            }
            Err(error) => {
                let mut failed = operation;
                failed.status = "failed".to_owned();
                failed.error = Some(error.clone());
                failed.completed_at_ms = Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
                        .unwrap_or_default(),
                );
                let journal_error = Database::open()
                    .and_then(|mut database| database.save_operation_record(&failed))
                    .err();
                self.media.error = Some(if let Some(journal_error) = journal_error {
                    format!(
                        "{error} · l’échec du journal local est aussi visible : {journal_error}"
                    )
                } else {
                    error
                });
                self.refresh_operations();
            }
        }
    }

    fn import_capcut_media_report(&mut self) {
        if self.shell.draft_id.is_empty() {
            self.media.error = Some("Le projet actif n’a pas de liaison CapCut.".to_owned());
            return;
        }
        let Some(report) = self
            .visual_variation
            .report
            .as_ref()
            .filter(|report| {
                report.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
            })
            .cloned()
        else {
            self.media.error = Some("Aucun rapport d’inspection du draft actif n’est chargé. Inspecte d’abord le brouillon dans Variations visuelles.".to_owned());
            return;
        };
        let serialized = match serde_json::to_value(&self.media.records) {
            Ok(value) => value,
            Err(error) => {
                self.media.error = Some(format!("Impossible de fusionner le catalogue : {error}"));
                return;
            }
        };
        let content = serde_json::json!({"media": serialized});
        let next = crate::media::reconcile_catalog(
            &content,
            &[],
            &[],
            Some(&report),
            &crate::media::now_iso8601(),
        );
        let imported = next.len().saturating_sub(self.media.records.len());
        if next == self.media.records {
            self.media.notice = Some(
                "L’inventaire inspecté ne contient aucun nouveau média à importer.".to_owned(),
            );
            return;
        }
        self.media.records = next;
        self.media.dirty = true;
        self.media.error = None;
        self.media.notice = Some(format!(
            "Inventaire CapCut fusionné · {imported} nouveau(x) média(s). Enregistre la révision pour le conserver."
        ));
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
        if self.media.loading_project_id.as_deref() == Some(self.shell.project_id.as_str()) {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.spinner();
                ui.label("Chargement des révisions, médias et opérations du projet…");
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
                    self.ensure_media_catalog_loaded();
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
            if ui.button("Enregistrer la révision locale").clicked() {
                self.save_media_catalog();
            }
            if ui
                .add_enabled(
                    !self.media.dirty,
                    egui::Button::new("Recharger la révision"),
                )
                .clicked()
            {
                self.media.loaded_project_id.clear();
                self.media.load_failed_project_id = None;
                self.media.error = None;
                self.ensure_media_catalog_loaded();
            }
            let has_capcut_report = self.visual_variation.report.as_ref().is_some_and(|report| {
                !self.shell.draft_id.is_empty()
                    && report.get("draftId").and_then(Value::as_str)
                        == Some(self.shell.draft_id.as_str())
            });
            if ui
                .add_enabled(
                    has_capcut_report,
                    egui::Button::new("Importer l’inventaire CapCut inspecté"),
                )
                .clicked()
            {
                self.import_capcut_media_report();
            }
            let snapshot = serde_json::to_string_pretty(&self.media.records).unwrap_or_default();
            if ui.button("Copier le catalogue JSON").clicked() {
                ui.ctx().copy_text(snapshot);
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
                                    let _ = crate::media::add_origin_segment(
                                        &mut record,
                                        "source-existante",
                                        detail,
                                        &crate::media::now_iso8601(),
                                    );
                                }
                            }
                            for detail in ["trouvee-ailleurs", "creee-par-toi"] {
                                if ui
                                    .small_button(format!("+ IA {}", media_detail_label(detail)))
                                    .clicked()
                                {
                                    let _ = crate::media::add_origin_segment(
                                        &mut record,
                                        "source-ia",
                                        detail,
                                        &crate::media::now_iso8601(),
                                    );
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
                                    let _ = crate::media::add_treatment(
                                        &mut record,
                                        treatment,
                                        &crate::media::now_iso8601(),
                                    );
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
                                    if let Ok(derived) = crate::media::derive_media(
                                        &record,
                                        treatment,
                                        &crate::media::now_iso8601(),
                                    ) {
                                        derived_records.push(derived);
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
}
