//! Unified native operation journal and contextual record inspector.

use super::{
    ArtifactAction, ArtifactRecord, Command, TrackContentApp, Value, egui, format_duration,
    format_timestamp, local_desktop_artifact_path, parse_run_timestamp_ms,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistorySource {
    Plan,
    Script,
    Operation,
    Artifact,
}

impl HistorySource {
    fn label(self) -> &'static str {
        match self {
            Self::Plan => "Plan natif",
            Self::Script => "Script agent",
            Self::Operation => "Opération",
            Self::Artifact => "Artefact",
        }
    }

    fn filter_label(self) -> &'static str {
        match self {
            Self::Plan => "Plans natifs",
            Self::Script => "Scripts agents",
            Self::Operation => "Opérations",
            Self::Artifact => "Artefacts",
        }
    }
}

#[derive(Clone)]
struct HistoryRow {
    source: HistorySource,
    key: String,
    record_id: String,
    title: String,
    detail: String,
    status: String,
    timestamp_ms: i64,
}

#[derive(Default)]
struct HistoryEffects {
    open_plan: Option<String>,
    artifact_job: Option<(ArtifactRecord, ArtifactAction)>,
    audio_preview: Option<(String, String, String)>,
    action_error: Option<String>,
    action_notice: Option<String>,
}

fn script_timestamp_ms(run: &Value) -> Option<i64> {
    let created = run.get("createdAt").and_then(Value::as_str)?;
    created
        .strip_prefix("unix-ms:")
        .and_then(|value| value.parse::<i64>().ok())
        .or_else(|| parse_run_timestamp_ms(&Value::String(created.to_owned())))
}

fn status_color(ui: &egui::Ui, status: &str) -> egui::Color32 {
    match status {
        "completed" => crate::ui_theme::success(ui),
        "failed" | "blocked" | "interrupted" | "blocked_dependency" => crate::ui_theme::error(ui),
        "running" | "queued" => crate::ui_theme::warning(ui),
        _ => ui.visuals().weak_text_color(),
    }
}

impl TrackContentApp {
    pub(super) fn history_screen_redesigned(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.heading("Opérations et résultats");
                ui.label(
                    egui::RichText::new(
                        "Le journal rassemble plans, scripts, opérations et sorties du projet.",
                    )
                    .color(ui.visuals().weak_text_color()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Actualiser").clicked() {
                    self.refresh_operations();
                }
            });
        });

        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(if active_project.is_some() {
                            "PROJET ACTIF"
                        } else {
                            "PÉRIMÈTRE GLOBAL"
                        })
                        .size(10.0)
                        .strong()
                        .color(crate::ui_theme::accent(ui)),
                    );
                    if let Some(project) = active_project {
                        ui.label(egui::RichText::new(&project.title).size(17.0).strong());
                        ui.small(format!("projectId · {}", project.project_id));
                    } else {
                        ui.label(egui::RichText::new("Aucun projet actif").size(17.0).strong());
                        ui.small("Les plans natifs et les scripts globaux restent consultables.");
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label("Portée des données");
                    ui.small(format!(
                        "Plans natifs sur cet ordinateur · scripts agents ({})",
                        if self.shell.project_id.trim().is_empty() {
                            "desktop-global"
                        } else {
                            self.shell.project_id.as_str()
                        }
                    ));
                    ui.small(
                        "Opérations et artefacts sont limités au projectId actif; les fichiers restent sur disque.",
                    );
                });
            });
        });

        let mut available_statuses = vec!["Tous".to_owned()];
        available_statuses.extend(self.shell.history.iter().map(|run| run.status.clone()));
        available_statuses.extend(
            self.scripts
                .history
                .iter()
                .filter_map(|run| run.get("status").and_then(Value::as_str).map(str::to_owned)),
        );
        available_statuses.extend(self.shell.operations.iter().map(|item| item.status.clone()));
        available_statuses.sort();
        available_statuses.dedup();
        if !available_statuses
            .iter()
            .any(|status| status == &self.shell.operations_status)
        {
            self.shell.operations_status = "Tous".to_owned();
        }

        if ![
            "Tout",
            "Plans natifs",
            "Scripts agents",
            "Opérations",
            "Artefacts",
        ]
        .contains(&self.shell.operations_source.as_str())
        {
            self.shell.operations_source = "Tout".to_owned();
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.shell.operations_search)
                    .hint_text("projet, recette, script ou identifiant…")
                    .desired_width(350.0),
            );
            ui.label("Source");
            egui::ComboBox::from_id_salt("operations-source-filter")
                .selected_text(&self.shell.operations_source)
                .show_ui(ui, |ui| {
                    for source in [
                        "Tout",
                        "Plans natifs",
                        "Scripts agents",
                        "Opérations",
                        "Artefacts",
                    ] {
                        ui.selectable_value(
                            &mut self.shell.operations_source,
                            source.to_owned(),
                            source,
                        );
                    }
                });
            ui.label("Statut");
            egui::ComboBox::from_id_salt("operations-status-filter")
                .selected_text(&self.shell.operations_status)
                .show_ui(ui, |ui| {
                    for status in &available_statuses {
                        ui.selectable_value(
                            &mut self.shell.operations_status,
                            status.clone(),
                            status,
                        );
                    }
                });
        });

        let query = self.shell.operations_search.trim().to_lowercase();
        let status_filter = self.shell.operations_status.clone();
        let source_filter = self.shell.operations_source.clone();
        let show_source = |source: HistorySource| {
            source_filter == "Tout" || source_filter == source.filter_label()
        };
        let mut rows = Vec::new();

        if show_source(HistorySource::Plan) {
            rows.extend(self.shell.history.iter().filter_map(|run| {
                let matches_status = status_filter == "Tous" || run.status == status_filter;
                let matches_query = query.is_empty()
                    || run.project_title.to_lowercase().contains(&query)
                    || run.recipe_id.to_lowercase().contains(&query)
                    || run.run_id.to_lowercase().contains(&query)
                    || run.status.to_lowercase().contains(&query);
                (matches_status && matches_query).then(|| HistoryRow {
                    source: HistorySource::Plan,
                    key: format!("plan:{}", run.run_id),
                    record_id: run.run_id.clone(),
                    title: run.project_title.clone(),
                    detail: format!(
                        "{} · v{} · {}",
                        run.recipe_id,
                        run.recipe_version,
                        format_timestamp(run.created_at_ms)
                    ),
                    status: run.status.clone(),
                    timestamp_ms: run.created_at_ms,
                })
            }));
        }

        if show_source(HistorySource::Script) {
            rows.extend(self.scripts.history.iter().filter_map(|run| {
                let run_status = run
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
                let script_id = run
                    .get("scriptId")
                    .and_then(Value::as_str)
                    .unwrap_or("script inconnu");
                let error = run.get("error").and_then(Value::as_str).unwrap_or("");
                let matches_status = status_filter == "Tous" || run_status == status_filter;
                let matches_query = query.is_empty()
                    || script_id.to_lowercase().contains(&query)
                    || run_id.to_lowercase().contains(&query)
                    || run_status.to_lowercase().contains(&query)
                    || error.to_lowercase().contains(&query);
                (matches_status && matches_query).then(|| {
                    let timestamp_ms = script_timestamp_ms(run).unwrap_or_default();
                    let created = run
                        .get("createdAt")
                        .and_then(Value::as_str)
                        .unwrap_or("date inconnue");
                    let formatted_date = if timestamp_ms > 0 {
                        format_timestamp(timestamp_ms)
                    } else {
                        created.to_owned()
                    };
                    HistoryRow {
                        source: HistorySource::Script,
                        key: format!("script:{run_id}"),
                        record_id: run_id.to_owned(),
                        title: script_id.to_owned(),
                        detail: format!("{formatted_date} · {run_id}"),
                        status: run_status.to_owned(),
                        timestamp_ms,
                    }
                })
            }));
        }

        if show_source(HistorySource::Operation) {
            rows.extend(self.shell.operations.iter().filter_map(|operation| {
                let matches_status = status_filter == "Tous" || operation.status == status_filter;
                let matches_query = query.is_empty()
                    || operation.tool_id.to_lowercase().contains(&query)
                    || operation.operation_id.to_lowercase().contains(&query)
                    || operation.status.to_lowercase().contains(&query)
                    || operation
                        .error
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&query);
                (matches_status && matches_query).then(|| HistoryRow {
                    source: HistorySource::Operation,
                    key: format!("operation:{}", operation.operation_id),
                    record_id: operation.operation_id.clone(),
                    title: operation.tool_id.clone(),
                    detail: format!(
                        "{} · {}",
                        operation.operation_id,
                        format_timestamp(operation.created_at_ms)
                    ),
                    status: operation.status.clone(),
                    timestamp_ms: operation.created_at_ms,
                })
            }));
        }

        if show_source(HistorySource::Artifact) {
            rows.extend(self.shell.artifacts.iter().filter_map(|artifact| {
                let matches_query = query.is_empty()
                    || artifact.name.to_lowercase().contains(&query)
                    || artifact.tool_id.to_lowercase().contains(&query)
                    || artifact.artifact_id.to_lowercase().contains(&query)
                    || artifact.kind.to_lowercase().contains(&query)
                    || artifact.storage_ref.to_lowercase().contains(&query)
                    || artifact.sha256.to_lowercase().contains(&query);
                matches_query.then(|| HistoryRow {
                    source: HistorySource::Artifact,
                    key: format!("artifact:{}", artifact.artifact_id),
                    record_id: artifact.artifact_id.clone(),
                    title: artifact.name.clone(),
                    detail: format!(
                        "{} · {} · {}",
                        artifact.tool_id,
                        artifact.kind,
                        format_timestamp(artifact.created_at_ms)
                    ),
                    status: "Artefact".to_owned(),
                    timestamp_ms: artifact.created_at_ms,
                })
            }));
        }

        rows.sort_by(|left: &HistoryRow, right: &HistoryRow| {
            right.timestamp_ms.cmp(&left.timestamp_ms)
        });

        if self.shell.operations_selection.is_empty() {
            if let Some(run_id) = self
                .scripts
                .run
                .as_ref()
                .and_then(|run| run.get("runId"))
                .and_then(Value::as_str)
            {
                self.shell.operations_selection = format!("script:{run_id}");
            }
        }

        ui.small(format!(
            "{} entrée(s) affichée(s) · {} plan(s) natif(s) · {} script(s) dans le périmètre actif",
            rows.len(),
            self.shell.history.len(),
            self.scripts.history.len()
        ));
        ui.add_space(8.0);

        let min_panel_height = if ui.available_width() >= 1_000.0 {
            610.0
        } else {
            390.0
        };
        let mut effects = HistoryEffects::default();
        if ui.available_width() >= 1_000.0 {
            ui.columns(2, |columns| {
                self.history_journal_panel(&mut columns[0], &rows, min_panel_height);
                effects = self.history_inspector_panel(&mut columns[1], &rows, min_panel_height);
            });
        } else {
            self.history_journal_panel(ui, &rows, min_panel_height);
            ui.add_space(12.0);
            effects = self.history_inspector_panel(ui, &rows, min_panel_height);
        }

        if let Some(run_id) = effects.open_plan {
            self.open_run(&run_id);
        }
        if let Some((artifact, action)) = effects.artifact_job {
            self.start_artifact_job(&artifact, action);
        }
        if let Some((name, storage_ref, expected_sha256)) = effects.audio_preview {
            self.start_artifact_audio_preview(name, storage_ref, expected_sha256);
        }
        self.artifact_audio_preview_screen(ui);
        if let Some((name, texture)) = &self.artifacts.image_preview {
            ui.add_space(12.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading(format!("Aperçu intégré · {name}"));
                ui.add(
                    egui::Image::new((texture.id(), texture.size_vec2()))
                        .max_width(900.0)
                        .max_height(620.0),
                );
                ui.small("Image décodée dans Desktop · limite 20 Mio et 24 mégapixels.");
            });
        }
        if let Some(error) = effects.action_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = effects.action_notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }

    fn history_journal_panel(&mut self, ui: &mut egui::Ui, rows: &[HistoryRow], min_height: f32) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(min_height);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("JOURNAL")
                            .size(10.0)
                            .strong()
                            .color(crate::ui_theme::accent(ui)),
                    );
                    ui.label(
                        egui::RichText::new(format!("{} enregistrement(s)", rows.len()))
                            .size(18.0)
                            .strong(),
                    );
                });
            });
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("history-unified-journal")
                .max_height((min_height - 76.0).max(260.0))
                .show(ui, |ui| {
                    if rows.is_empty() {
                        egui::Frame::new()
                            .fill(ui.visuals().faint_bg_color)
                            .corner_radius(9)
                            .inner_margin(egui::Margin::symmetric(14, 18))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("Aucun enregistrement ne correspond aux filtres.")
                                        .color(ui.visuals().weak_text_color()),
                                );
                                if self.scripts.bridge.is_none() {
                                    ui.colored_label(
                                        crate::ui_theme::warning(ui),
                                        "Le registre Node n’est pas disponible dans cette installation.",
                                    );
                                }
                            });
                    }

                    for row in rows {
                        let selected = self.shell.operations_selection == row.key;
                        let mut was_clicked = false;
                        egui::Frame::new()
                            .fill(if selected {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().window_fill()
                            })
                            .stroke(if selected {
                                egui::Stroke::new(1.0, crate::ui_theme::accent(ui))
                            } else {
                                ui.visuals().widgets.noninteractive.bg_stroke
                            })
                            .corner_radius(8)
                            .inner_margin(egui::Margin::symmetric(11, 9))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(row.source.label())
                                                    .size(10.0)
                                                    .strong()
                                                    .color(crate::ui_theme::accent(ui)),
                                            );
                                            ui.colored_label(
                                                status_color(ui, &row.status),
                                                &row.status,
                                            );
                                        });
                                        was_clicked = ui
                                            .selectable_label(
                                                selected,
                                                egui::RichText::new(&row.title).strong(),
                                            )
                                            .clicked();
                                        ui.small(
                                            egui::RichText::new(&row.detail)
                                                .color(ui.visuals().weak_text_color()),
                                        );
                                    });
                                });
                            });
                        if was_clicked {
                            self.shell.operations_selection = row.key.clone();
                            if row.source == HistorySource::Script {
                                self.scripts.run = self
                                    .scripts
                                    .history
                                    .iter()
                                    .find(|run| {
                                        run.get("runId").and_then(Value::as_str)
                                            == Some(row.record_id.as_str())
                                    })
                                    .cloned();
                            }
                        }
                        ui.add_space(6.0);
                    }
                });
        });
    }

    fn history_inspector_panel(
        &mut self,
        ui: &mut egui::Ui,
        rows: &[HistoryRow],
        min_height: f32,
    ) -> HistoryEffects {
        let mut effects = HistoryEffects::default();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(min_height);
            ui.label(
                egui::RichText::new("INSPECTEUR")
                    .size(10.0)
                    .strong()
                    .color(crate::ui_theme::accent(ui)),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(10.0);

            let selected = rows
                .iter()
                .find(|row| row.key == self.shell.operations_selection)
                .cloned();
            let Some(row) = selected else {
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(9)
                    .inner_margin(egui::Margin::symmetric(16, 24))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(if rows.is_empty() {
                                "Le journal est vide"
                            } else {
                                "Choisis un enregistrement"
                            })
                            .size(18.0)
                            .strong(),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Les détails, erreurs, journaux et sorties restent associés à leur entrée.",
                            )
                            .color(ui.visuals().weak_text_color()),
                        );
                    });
                return;
            };

            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(row.source.label().to_uppercase())
                        .size(10.0)
                        .strong()
                        .color(crate::ui_theme::accent(ui)),
                );
                ui.colored_label(status_color(ui, &row.status), &row.status);
            });
            ui.label(egui::RichText::new(&row.title).size(21.0).strong());
            ui.label(egui::RichText::new(&row.detail).color(ui.visuals().weak_text_color()));
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .id_salt("history-inspector-details")
                .max_height((min_height - 140.0).max(220.0))
                .show(ui, |ui| match row.source {
                    HistorySource::Plan => {
                        if let Some(run) = self
                            .shell
                            .history
                            .iter()
                            .find(|run| run.run_id == row.record_id)
                            .cloned()
                        {
                            ui.label("Projet");
                            ui.strong(&run.project_title);
                            ui.label(format!("Recette · {} · version {}", run.recipe_id, run.recipe_version));
                            ui.small(format!("Run ID · {}", run.run_id));
                            ui.small(format!("Créé le · {}", format_timestamp(run.created_at_ms)));
                            ui.add_space(12.0);
                            if ui.button("Ouvrir le plan").clicked() {
                                effects.open_plan = Some(run.run_id);
                            }
                        } else {
                            ui.label("Ce plan n’est plus présent dans l’historique chargé.");
                        }
                    }
                    HistorySource::Script => {
                        if let Some(run) = self
                            .scripts
                            .history
                            .iter()
                            .find(|run| {
                                run.get("runId").and_then(Value::as_str)
                                    == Some(row.record_id.as_str())
                            })
                            .cloned()
                        {
                            if let Some(error) = run.get("error").and_then(Value::as_str) {
                                ui.colored_label(crate::ui_theme::error(ui), error);
                            }
                            if let Some(steps) = run.get("steps").and_then(Value::as_array) {
                                ui.label("Étapes");
                                for step in steps {
                                    ui.label(format!(
                                        "{} · {}",
                                        step.get("label")
                                            .and_then(Value::as_str)
                                            .or_else(|| step.get("stepId").and_then(Value::as_str))
                                            .unwrap_or("étape"),
                                        step.get("status")
                                            .and_then(Value::as_str)
                                            .unwrap_or("—")
                                    ));
                                }
                            }
                            if let Some(outputs) = run.get("outputs") {
                                ui.add_space(8.0);
                                ui.label("Sorties déclarées par le moteur");
                                ui.monospace(
                                    serde_json::to_string_pretty(outputs).unwrap_or_default(),
                                );
                            } else {
                                ui.small("Ce moteur n’a pas enregistré de références d’artefacts pour cette exécution.");
                            }
                            if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("Journaux · {} ligne(s)", logs.len()));
                                    if ui.button("Copier les journaux").clicked() {
                                        let text = logs
                                            .iter()
                                            .map(|entry| {
                                                format!(
                                                    "{} [{}] {}",
                                                    entry.get("timestamp")
                                                        .and_then(Value::as_str)
                                                        .unwrap_or(""),
                                                    entry.get("stream")
                                                        .and_then(Value::as_str)
                                                        .unwrap_or(""),
                                                    entry.get("message")
                                                        .and_then(Value::as_str)
                                                        .unwrap_or("")
                                                )
                                            })
                                            .collect::<Vec<_>>()
                                            .join("\n");
                                        ui.ctx().copy_text(text);
                                    }
                                });
                                egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                                    for entry in logs.iter().rev().take(100).rev() {
                                        let message = entry
                                            .get("message")
                                            .and_then(Value::as_str)
                                            .unwrap_or("");
                                        ui.horizontal(|ui| {
                                            ui.monospace(message);
                                            if !message.is_empty()
                                                && ui.small_button("Copier").clicked()
                                            {
                                                ui.ctx().copy_text(message.to_owned());
                                            }
                                        });
                                    }
                                });
                            }
                        } else {
                            ui.label("Cette exécution de script n’est plus présente dans l’historique chargé.");
                        }
                    }
                    HistorySource::Operation => {
                        if let Some(operation) = self
                            .shell
                            .operations
                            .iter()
                            .find(|operation| operation.operation_id == row.record_id)
                            .cloned()
                        {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("Opération · {}", operation.tool_id));
                                ui.label(format!("ID · {}", operation.operation_id));
                                if ui.button("Copier les sorties JSON").clicked() {
                                    ui.ctx().copy_text(
                                        serde_json::to_string_pretty(&operation.outputs)
                                            .unwrap_or_default(),
                                    );
                                }
                            });
                            if let Some(draft_id) = operation.draft_id.as_deref() {
                                ui.small(format!("draftId · {draft_id}"));
                            }
                            if let Some(error) = operation.error.as_deref() {
                                ui.colored_label(crate::ui_theme::error(ui), error);
                            }
                            ui.collapsing("Entrées et réglages", |ui| {
                                ui.label("Entrées");
                                ui.monospace(
                                    serde_json::to_string_pretty(&operation.inputs)
                                        .unwrap_or_default(),
                                );
                                ui.label("Réglages");
                                ui.monospace(
                                    serde_json::to_string_pretty(&operation.settings)
                                        .unwrap_or_default(),
                                );
                            });
                            ui.label("Sorties déclarées");
                            ui.monospace(
                                serde_json::to_string_pretty(&operation.outputs)
                                    .unwrap_or_default(),
                            );
                            if let Some(duration) = operation.duration_ms {
                                ui.small(format!(
                                    "Durée · {}",
                                    format_duration(duration.max(0) as u64)
                                ));
                            }
                        } else {
                            ui.label("Cette opération n’est plus présente dans le projet actif.");
                        }
                    }
                    HistorySource::Artifact => {
                        if let Some(artifact) = self
                            .shell
                            .artifacts
                            .iter()
                            .find(|artifact| artifact.artifact_id == row.record_id)
                            .cloned()
                        {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("{} · {}", artifact.kind, artifact.mime_type));
                                if ui.button("Copier la référence").clicked() {
                                    ui.ctx().copy_text(artifact.storage_ref.clone());
                                }
                                if ui.button("Enregistrer une copie…").clicked() {
                                    if let Some(destination) = rfd::FileDialog::new()
                                        .set_title("Enregistrer le résultat")
                                        .set_file_name(&artifact.name)
                                        .save_file()
                                    {
                                        effects.artifact_job = Some((
                                            artifact.clone(),
                                            ArtifactAction::Export(destination),
                                        ));
                                    }
                                }
                                if ui.button("Ouvrir").clicked() {
                                    match local_desktop_artifact_path(&artifact.storage_ref) {
                                        Ok(path) => match Command::new("explorer.exe").arg(path).spawn() {
                                            Ok(_) => effects.action_notice = Some(format!(
                                                "Ouverture demandée : {}",
                                                artifact.name
                                            )),
                                            Err(error) => effects.action_error = Some(format!(
                                                "Impossible d’ouvrir l’artefact : {error}"
                                            )),
                                        },
                                        Err(error) => effects.action_error = Some(error),
                                    }
                                }
                                if ui.button("Afficher le dossier").clicked() {
                                    match local_desktop_artifact_path(&artifact.storage_ref) {
                                        Ok(path) => match Command::new("explorer.exe")
                                            .arg("/select,")
                                            .arg(path)
                                            .spawn()
                                        {
                                            Ok(_) => effects.action_notice = Some(format!(
                                                "Dossier de « {} » affiché.",
                                                artifact.name
                                            )),
                                            Err(error) => effects.action_error = Some(format!(
                                                "Impossible d’afficher le dossier de l’artefact : {error}"
                                            )),
                                        },
                                        Err(error) => effects.action_error = Some(error),
                                    }
                                }
                                let extension = std::path::Path::new(&artifact.storage_ref)
                                    .extension()
                                    .and_then(|extension| extension.to_str())
                                    .unwrap_or_default()
                                    .to_ascii_lowercase();
                                let is_video = artifact.kind.eq_ignore_ascii_case("video")
                                    || artifact.mime_type.to_ascii_lowercase().starts_with("video/")
                                    || matches!(extension.as_str(), "mp4" | "webm" | "mov" | "mkv" | "avi");
                                if is_video && ui.button("Aperçu intégré").clicked() {
                                    effects.artifact_job =
                                        Some((artifact.clone(), ArtifactAction::Video));
                                }
                                let is_image = artifact.kind.eq_ignore_ascii_case("image")
                                    || artifact.mime_type.to_ascii_lowercase().starts_with("image/");
                                if is_image && ui.button("Aperçu image").clicked() {
                                    effects.artifact_job =
                                        Some((artifact.clone(), ArtifactAction::Image));
                                }
                                let is_audio = artifact.kind.eq_ignore_ascii_case("audio")
                                    || artifact.mime_type.to_ascii_lowercase().starts_with("audio/")
                                    || matches!(extension.as_str(), "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma");
                                if is_audio && ui.button("Écouter dans Desktop").clicked() {
                                    effects.audio_preview = Some((
                                        artifact.name.clone(),
                                        artifact.storage_ref.clone(),
                                        artifact.sha256.clone(),
                                    ));
                                }
                                if matches!(extension.as_str(), "json" | "txt" | "md" | "srt" | "vtt" | "csv")
                                    && ui.button("Copier le contenu").clicked()
                                {
                                    effects.artifact_job = Some((
                                        artifact.clone(),
                                        ArtifactAction::Text { copy: true },
                                    ));
                                }
                            });
                            ui.small(format!(
                                "{} · {} · SHA-256 {}",
                                artifact.tool_id, artifact.artifact_id, artifact.sha256
                            ));
                            ui.monospace(&artifact.storage_ref);
                            if let Some(prompt) = &artifact.prompt {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Prompt enregistré");
                                    if ui.button("Copier le prompt").clicked() {
                                        ui.ctx().copy_text(prompt.clone());
                                    }
                                });
                                ui.monospace(prompt);
                            }
                        } else {
                            ui.label("Cet artefact n’est plus présent dans le projet actif.");
                        }
                    }
                });
        });
        effects
    }
}
