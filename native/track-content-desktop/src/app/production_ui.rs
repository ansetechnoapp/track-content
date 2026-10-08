//! Production plan and operation history screens.

use super::{
    ArtifactAction, ArtifactRecord, Command, RunPlan, RunSummary, TrackContentApp, Value, egui,
    format_duration, format_timestamp, local_desktop_artifact_path,
};

impl TrackContentApp {
    pub(super) fn production_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Préparer une production");
        ui.label(
            "Choisis un profil éditorial et ses règles de ressources avant de construire le plan.",
        );
        ui.add_space(16.0);
        let choices: Vec<(usize, String)> = self
            .shell
            .recipes
            .iter()
            .enumerate()
            .map(|(index, recipe)| (index, recipe.title.clone()))
            .collect();
        let selected_label = choices
            .iter()
            .find(|(index, _)| *index == self.shell.selected_recipe)
            .map(|(_, title)| title.as_str())
            .unwrap_or("Aucune recette");
        egui::ComboBox::from_label("Profil de production")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                for (index, title) in choices {
                    if ui
                        .selectable_value(&mut self.shell.selected_recipe, index, title)
                        .changed()
                    {
                        self.shell.current_plan = None;
                        self.shell.error = None;
                    }
                }
            });
        let Some(recipe) = self.selected_recipe() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le catalogue de recettes est indisponible.",
            );
            return;
        };
        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new(&recipe.content_family).strong());
            ui.label(format!("Approche : {}", recipe.production_approach));
            ui.label(format!("Règle des ressources : {}", recipe.media_mode));
            ui.label(&recipe.summary);
        });
        ui.add_space(16.0);
        ui.label(egui::RichText::new("Projet").strong());
        ui.add(
            egui::TextEdit::singleline(&mut self.shell.project_title).hint_text("Titre du projet"),
        );
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Résultat attendu").strong());
        ui.add(
            egui::TextEdit::multiline(&mut self.shell.brief)
                .desired_rows(4)
                .hint_text("Décris ce que le public doit apprendre, comprendre ou voir."),
        );

        if !recipe.inputs.is_empty() {
            ui.add_space(16.0);
            ui.label(egui::RichText::new("Sources nécessaires").strong());
            for input in &recipe.inputs {
                ui.add_space(5.0);
                let value = self.shell.input_values.entry(input.id.clone()).or_default();
                ui.horizontal(|ui| {
                    let requirement = if input.required {
                        "À fournir"
                    } else if input.agent_can_create {
                        "Facultative · l’agent peut la créer"
                    } else {
                        "Facultative"
                    };
                    ui.label(requirement);
                    ui.vertical(|ui| {
                        ui.label(&input.label);
                        match input.kind {
                            crate::domain::InputKind::Text => {
                                ui.add(
                                    egui::TextEdit::multiline(value)
                                        .desired_rows(3)
                                        .desired_width(ui.available_width())
                                        .hint_text("Notes complémentaires"),
                                );
                            }
                            _ => {
                                ui.add(
                                    egui::TextEdit::singleline(value)
                                        .desired_width(ui.available_width())
                                        .hint_text("Chemin complet du fichier ou du dossier"),
                                );
                            }
                        }
                        ui.small(&input.description);
                    });
                });
            }
        } else {
            ui.add_space(16.0);
            ui.label("Aucun média source n’est requis pour préparer cette recette.");
        }
        ui.add_space(14.0);
        if ui.button("Construire et enregistrer le plan").clicked() {
            self.create_plan();
        }
        if let Some(error) = &self.shell.error {
            ui.add_space(8.0);
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.add_space(8.0);
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(plan) = self.shell.current_plan.clone() {
            ui.add_space(20.0);
            self.show_plan(ui, &plan);
        }
    }

    fn show_plan(&mut self, ui: &mut egui::Ui, plan: &RunPlan) {
        ui.separator();
        ui.heading("Plan de production");
        let plan_matches_active = self.plan_matches_active_project(plan);
        if !plan_matches_active {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Lecture seule : ce plan n’est pas lié au projectId actif. Les anciens plans sans projectId ne sont jamais rattachés par titre.",
            );
        }
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} · recette v{}",
                plan.recipe_id, plan.recipe_version
            ));
            ui.label("·");
            ui.label(&plan.production_approach);
            ui.label("·");
            ui.label(plan.media_mode.to_string());
            ui.label("·");
            ui.label(format!("{} tâches", plan.tasks.len()));
        });
        ui.horizontal(|ui| {
            ui.label(format!("État : {}", plan.status));
            if ui.button("Recharger le plan").clicked() {
                self.reload_current_run(&plan.run_id);
            }
            let has_local = plan.tasks.iter().any(|task| task.local_operation.is_some());
            if ui
                .add_enabled(
                    plan_matches_active && has_local && !self.shell.worker_active,
                    egui::Button::new(if self.shell.worker_active {
                        "Contrôles en cours…"
                    } else {
                        "Exécuter / reprendre les contrôles locaux"
                    }),
                )
                .clicked()
            {
                self.start_checks();
            }
            if ui.button("Copier le plan JSON").clicked() {
                match serde_json::to_string_pretty(plan) {
                    Ok(json) => ui.ctx().copy_text(json),
                    Err(error) => {
                        self.shell.error =
                            Some(format!("Impossible de sérialiser le plan : {error}"))
                    }
                }
            }
        });
        egui::Grid::new("planned-tasks")
            .striped(true)
            .num_columns(7)
            .show(ui, |ui| {
                ui.strong("Ordre");
                ui.strong("Étape");
                ui.strong("Traitement");
                ui.strong("État");
                ui.strong("Verrous");
                ui.strong("Budget déclaré");
                ui.strong("Durée");
                ui.end_row();
                for task in &plan.tasks {
                    ui.label(task.sequence.to_string());
                    ui.vertical(|ui| {
                        ui.label(&task.title);
                        ui.small(&task.id);
                        if let Some(operation) = task.local_operation {
                            ui.small(operation.to_string());
                        }
                        if task.result.is_some() {
                            ui.small("Résultat enregistré — détails disponibles ci-dessous");
                        }
                        if let Some(error) = &task.error {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                    });
                    ui.label(task.executor.to_string());
                    ui.label(&task.status);
                    ui.label(if task.resource_locks.is_empty() {
                        "—".to_owned()
                    } else {
                        task.resource_locks.join(", ")
                    });
                    ui.label(
                        task.resource_estimate
                            .as_ref()
                            .map(|estimate| {
                                format!(
                                    "{} Mio · {} thread(s)",
                                    estimate.memory_mib, estimate.cpu_threads
                                )
                            })
                            .unwrap_or_else(|| "—".to_owned()),
                    );
                    ui.label(
                        task.duration_ms
                            .map(format_duration)
                            .unwrap_or_else(|| "—".to_owned()),
                    );
                    ui.end_row();
                }
            });
        let measured_operations: Vec<u64> = plan
            .tasks
            .iter()
            .filter(|task| task.local_operation.is_some())
            .filter_map(|task| task.duration_ms)
            .collect();
        if !measured_operations.is_empty() {
            let total_ms = measured_operations.iter().copied().sum::<u64>();
            ui.small(format!(
                "Durée cumulée des opérations locales mesurées : {} sur {} étape(s).",
                format_duration(total_ms),
                measured_operations.len()
            ));
        }
        if plan
            .tasks
            .iter()
            .any(|task| task.resource_estimate.is_some())
        {
            ui.small("Les budgets RAM/CPU sont des estimations d’admission provisoires, pas des pics mesurés.");
        }
        for task in plan.tasks.iter().filter(|task| task.result.is_some()) {
            if let Some(result) = &task.result {
                egui::CollapsingHeader::new(format!("Résultat enregistré — {}", task.title))
                    .id_salt(("agent-result", &plan.run_id, &task.id))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("Copier le résultat").clicked() {
                                ui.ctx().copy_text(result.clone());
                            }
                        });
                        ui.add(
                            egui::TextEdit::multiline(&mut result.as_str())
                                .desired_rows(8)
                                .desired_width(ui.available_width())
                                .interactive(false),
                        );
                        if let Ok(result_value) = serde_json::from_str::<Value>(result) {
                            self.show_sound_effect_cues(ui, &result_value);
                        }
                    });
            }
        }
        for task in plan.tasks.iter().filter(|task| {
            task.executor == crate::domain::ExecutorKind::HumanReview
                && task.status == "awaiting_review"
        }) {
            let dependencies_ready = task.depends_on.iter().all(|dependency| {
                plan.tasks
                    .iter()
                    .any(|candidate| candidate.id == *dependency && candidate.status == "completed")
            });
            if !dependencies_ready {
                continue;
            }
            ui.add_space(10.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Revue humaine requise");
                ui.label("Lis les résultats agent ci-dessus, puis décide si ce plan peut être conservé pour la suite.");
                let note = self.shell.review_notes.entry(task.id.clone()).or_default();
                ui.add(egui::TextEdit::multiline(note)
                    .desired_rows(3)
                    .desired_width(ui.available_width())
                    .hint_text("Note facultative si tu approuves; obligatoire si tu refuses."));
                ui.horizontal(|ui| {
                    if ui.add_enabled(plan_matches_active, egui::Button::new("Approuver le plan")).clicked() { self.decide_review(&task.id, true); }
                    if ui.add_enabled(plan_matches_active, egui::Button::new("Refuser cette version")).clicked() { self.decide_review(&task.id, false); }
                });
            });
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        ui.small(format!("Identifiant : {}", plan.run_id));
    }

    fn show_sound_effect_cues(&self, ui: &mut egui::Ui, result: &Value) {
        let Some(segments) = result.get("segments").and_then(Value::as_array) else {
            return;
        };
        let cue_count = segments
            .iter()
            .filter_map(|segment| segment.get("sound_effects").and_then(Value::as_array))
            .map(Vec::len)
            .sum::<usize>();
        let has_sound_design = segments
            .iter()
            .any(|segment| segment.get("sound_effects").is_some());
        if !has_sound_design {
            return;
        }

        ui.add_space(8.0);
        ui.collapsing(format!("Repères d’effets sonores · {cue_count}"), |ui| {
            ui.small("Ces repères préparent la recherche et le placement dans CapCut. Ils ne modifient pas la timeline.");
            if cue_count == 0 {
                ui.label("Aucun effet sonore n’est recommandé pour ces scènes.");
            }
            for segment in segments {
                let cues = segment.get("sound_effects").and_then(Value::as_array).cloned().unwrap_or_default();
                if cues.is_empty() { continue; }
                let segment_id = segment.get("id").and_then(Value::as_str).unwrap_or("Scène");
                ui.add_space(6.0);
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(format!("Scène {segment_id}"));
                    for cue in &cues {
                        let cue_id = cue.get("id").and_then(Value::as_str).unwrap_or("cue");
                        let category = cue.get("category").and_then(Value::as_str).unwrap_or("effet");
                        let offset_ms = cue.get("offset_ms").and_then(Value::as_u64).unwrap_or(0);
                        let position = format!("{:02}:{:02}.{:03}", offset_ms / 60_000, (offset_ms / 1000) % 60, offset_ms % 1000);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(format!("{position} · {category}")).strong());
                            ui.label(format!("({cue_id})"));
                        });
                        if let Some(description) = cue.get("description").and_then(Value::as_str) {
                            ui.label(description);
                        }
                        if let Some(purpose) = cue.get("purpose").and_then(Value::as_str) {
                            ui.small(format!("Intention : {purpose}"));
                        }
                        let source = match cue.get("source").and_then(Value::as_str) {
                            Some("capcut_library") => "Bibliothèque d’effets sonores CapCut".to_owned(),
                            Some("project_asset") => format!("Audio fourni · {} · entrée {}", cue.get("source_asset").and_then(Value::as_str).unwrap_or("fichier inconnu"), cue.get("source_input_id").and_then(Value::as_str).unwrap_or("inconnue")),
                            _ => "Source à préciser".to_owned(),
                        };
                        let level = cue.get("mix_level").and_then(Value::as_str).unwrap_or("balanced");
                        let duration_ms = cue.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);
                        let fade_in_ms = cue.get("fade_in_ms").and_then(Value::as_u64).unwrap_or(0);
                        let fade_out_ms = cue.get("fade_out_ms").and_then(Value::as_u64).unwrap_or(0);
                        ui.small(format!("Source : {source} · niveau : {level} · durée indicative : {duration_ms} ms · fondus entrée/sortie : {fade_in_ms}/{fade_out_ms} ms"));
                        let terms = cue.get("search_terms").and_then(Value::as_array).into_iter().flatten()
                            .filter_map(Value::as_str).collect::<Vec<_>>();
                        if !terms.is_empty() {
                            let search = terms.join(" ");
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("À rechercher : {search}"));
                                if ui.small_button("Copier les mots-clés").clicked() { ui.ctx().copy_text(search); }
                            });
                        }
                        ui.separator();
                    }
                });
            }
        });
    }

    pub(super) fn history_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Opérations et résultats");
        ui.label(format!(
            "Plans natifs sur cet ordinateur et exécutions de scripts du projet actif ({})",
            if self.shell.project_id.is_empty() {
                "desktop-global"
            } else {
                self.shell.project_id.as_str()
            }
        ));
        ui.label("Les plans et les scripts sont conservés par leurs stockages existants. Les sorties média restent sur disque; seuls les chemins déclarés par un moteur peuvent être consultés ici.");
        ui.add_space(8.0);
        let mut available_statuses = vec!["Tous".to_owned()];
        available_statuses.extend(self.shell.history.iter().map(|run| run.status.clone()));
        available_statuses.extend(
            self.scripts
                .history
                .iter()
                .filter_map(|run| run.get("status").and_then(Value::as_str).map(str::to_owned)),
        );
        available_statuses.extend(
            self.shell
                .operations
                .iter()
                .map(|operation| operation.status.clone()),
        );
        available_statuses.sort();
        available_statuses.dedup();
        if !available_statuses
            .iter()
            .any(|status| status == &self.shell.operations_status)
        {
            self.shell.operations_status = "Tous".to_owned();
        }
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.shell.operations_search)
                    .hint_text("projet, recette, script ou identifiant…")
                    .desired_width(360.0),
            );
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
            if ui.button("Actualiser").clicked() {
                self.refresh_operations();
            }
        });
        ui.small(format!(
            "{} plan(s) natif(s) chargés · {} exécution(s) de script dans le périmètre actif",
            self.shell.history.len(),
            self.scripts.history.len()
        ));
        ui.add_space(10.0);

        let query = self.shell.operations_search.trim().to_lowercase();
        let status_filter = self.shell.operations_status.clone();
        let mut artifact_action_error = None;
        let mut artifact_action_notice = None;
        let mut requested_artifact_job: Option<(ArtifactRecord, ArtifactAction)> = None;
        let mut requested_audio_preview: Option<(String, String, String)> = None;
        let native_runs: Vec<RunSummary> = self
            .shell
            .history
            .iter()
            .filter(|run| {
                (status_filter == "Tous" || run.status == status_filter)
                    && (query.is_empty()
                        || run.project_title.to_lowercase().contains(&query)
                        || run.recipe_id.to_lowercase().contains(&query)
                        || run.run_id.to_lowercase().contains(&query)
                        || run.status.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        let script_runs: Vec<(usize, String, String)> = self
            .scripts
            .history
            .iter()
            .enumerate()
            .filter_map(|(index, run)| {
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
                (matches_status && matches_query)
                    .then(|| (index, run_id.to_owned(), script_id.to_owned()))
            })
            .collect();

        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new(format!("Plans natifs · {}", native_runs.len())).strong());
                if native_runs.is_empty() { ui.small("Aucun plan ne correspond aux filtres."); }
                egui::ScrollArea::vertical().id_salt("history-native-plans").max_height(370.0).show(ui, |ui| {
                    for run in &native_runs {
                        crate::ui_theme::workspace_panel(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(&run.project_title);
                                ui.label(format!("{} · v{}", run.recipe_id, run.recipe_version));
                                ui.label(&run.status);
                                if ui.button("Ouvrir le plan").clicked() { self.open_run(&run.run_id); }
                            });
                            ui.small(format!("{} · {}", run.run_id, format_timestamp(run.created_at_ms)));
                        });
                        ui.add_space(5.0);
                    }
                });
            });
            columns[1].group(|ui| {
                ui.label(egui::RichText::new(format!("Scripts agents · {}", script_runs.len())).strong());
                if self.scripts.bridge.is_none() {
                    ui.colored_label(crate::ui_theme::warning(ui), "Le registre Node n’est pas disponible dans cette installation.");
                } else if self.scripts.history.is_empty() {
                    ui.small("Aucune exécution de script dans le périmètre actif, ou l’historique est encore en chargement.");
                }
                let mut selected_script_id = None;
                egui::ScrollArea::vertical().id_salt("history-agent-scripts").max_height(370.0).show(ui, |ui| {
                    for (index, run_id, script_id) in &script_runs {
                        let run = &self.scripts.history[*index];
                        let status = run.get("status").and_then(Value::as_str).unwrap_or("unknown");
                        let created = run.get("createdAt").and_then(Value::as_str).unwrap_or("date inconnue");
                        crate::ui_theme::workspace_panel(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.strong(script_id);
                                ui.label(status);
                                if ui.selectable_label(self.scripts.run.as_ref().and_then(|item| item.get("runId")).and_then(Value::as_str) == Some(run_id.as_str()), "Détails").clicked() {
                                    selected_script_id = Some(run_id.clone());
                                }
                            });
                            ui.small(format!("{created} · {run_id}"));
                            if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(crate::ui_theme::error(ui), error); }
                        });
                        ui.add_space(5.0);
                    }
                });
                if let Some(run_id) = selected_script_id {
                    if let Some(run) = self.scripts.history.iter().find(|item| item.get("runId").and_then(Value::as_str) == Some(run_id.as_str())) {
                        self.scripts.run = Some(run.clone());
                    }
                }
            });
        });

        if !self.shell.project_id.trim().is_empty() {
            ui.add_space(10.0);
            ui.columns(2, |columns| {
                columns[0].group(|ui| {
                    ui.label(egui::RichText::new(format!("Opérations persistées · {}", self.shell.operations.iter().filter(|operation| {
                        (status_filter == "Tous" || operation.status == status_filter)
                            && (query.is_empty() || operation.tool_id.to_lowercase().contains(&query)
                                || operation.operation_id.to_lowercase().contains(&query)
                                || operation.status.to_lowercase().contains(&query)
                                || operation.error.as_deref().unwrap_or("").to_lowercase().contains(&query))
                    }).count())).strong());
                    if self.shell.operations.is_empty() { ui.small("Aucune opération n’est enregistrée pour ce projet."); }
                    egui::ScrollArea::vertical().id_salt("history-project-operations").max_height(330.0).show(ui, |ui| {
                        for operation in self.shell.operations.iter().filter(|operation| {
                            (status_filter == "Tous" || operation.status == status_filter)
                                && (query.is_empty() || operation.tool_id.to_lowercase().contains(&query)
                                    || operation.operation_id.to_lowercase().contains(&query)
                                    || operation.status.to_lowercase().contains(&query)
                                    || operation.error.as_deref().unwrap_or("").to_lowercase().contains(&query))
                        }) {
                            crate::ui_theme::workspace_panel(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(&operation.tool_id);
                                    ui.label(&operation.status);
                                    if ui.small_button("Copier les sorties JSON").clicked() {
                                        ui.ctx().copy_text(serde_json::to_string_pretty(&operation.outputs).unwrap_or_default());
                                    }
                                });
                                ui.small(format!("{} · {}", operation.operation_id, format_timestamp(operation.created_at_ms)));
                                if let Some(error) = &operation.error { ui.colored_label(crate::ui_theme::error(ui), error); }
                                ui.monospace(serde_json::to_string_pretty(&operation.outputs).unwrap_or_default());
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
                columns[1].group(|ui| {
                    ui.label(egui::RichText::new(format!("Artefacts persistés · {}", self.shell.artifacts.iter().filter(|artifact| {
                        query.is_empty() || artifact.name.to_lowercase().contains(&query)
                            || artifact.tool_id.to_lowercase().contains(&query)
                            || artifact.artifact_id.to_lowercase().contains(&query)
                            || artifact.kind.to_lowercase().contains(&query)
                            || artifact.storage_ref.to_lowercase().contains(&query)
                            || artifact.sha256.to_lowercase().contains(&query)
                    }).count())).strong());
                    if self.shell.artifacts.is_empty() { ui.small("Aucun artefact n’est enregistré pour ce projet."); }
                    egui::ScrollArea::vertical().id_salt("history-project-artifacts").max_height(330.0).show(ui, |ui| {
                        for artifact in self.shell.artifacts.iter().filter(|artifact| {
                            query.is_empty() || artifact.name.to_lowercase().contains(&query)
                                || artifact.tool_id.to_lowercase().contains(&query)
                                || artifact.artifact_id.to_lowercase().contains(&query)
                                || artifact.kind.to_lowercase().contains(&query)
                                || artifact.storage_ref.to_lowercase().contains(&query)
                                || artifact.sha256.to_lowercase().contains(&query)
                        }) {
                            crate::ui_theme::workspace_panel(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.strong(&artifact.name);
                                    ui.label(format!("{} · {}", artifact.kind, artifact.mime_type));
                                    if ui.small_button("Copier la référence").clicked() { ui.ctx().copy_text(artifact.storage_ref.clone()); }
                                    if ui.small_button("Enregistrer une copie…").clicked() {
                                        if let Some(destination) = rfd::FileDialog::new().set_title("Enregistrer le résultat")
                                            .set_file_name(&artifact.name).save_file() {
                                            requested_artifact_job = Some((artifact.clone(), ArtifactAction::Export(destination)));
                                        }
                                    }
                                    if ui.small_button("Ouvrir").clicked() {
                                        match local_desktop_artifact_path(&artifact.storage_ref) {
                                            Ok(path) => match Command::new("explorer.exe").arg(path).spawn() {
                                                Ok(_) => artifact_action_notice = Some(format!("Ouverture demandée : {}", artifact.name)),
                                                Err(error) => artifact_action_error = Some(format!("Impossible d’ouvrir l’artefact : {error}")),
                                            },
                                            Err(error) => artifact_action_error = Some(error),
                                        }
                                    }
                                    if ui.small_button("Afficher le dossier").clicked() {
                                        match local_desktop_artifact_path(&artifact.storage_ref) {
                                            Ok(path) => match Command::new("explorer.exe").arg("/select,").arg(path).spawn() {
                                                Ok(_) => artifact_action_notice = Some(format!("Dossier de « {} » affiché.", artifact.name)),
                                                Err(error) => artifact_action_error = Some(format!("Impossible d’afficher le dossier de l’artefact : {error}")),
                                            },
                                            Err(error) => artifact_action_error = Some(error),
                                        }
                                    }
                                    let is_video = artifact.kind.eq_ignore_ascii_case("video")
                                        || artifact.mime_type.to_ascii_lowercase().starts_with("video/")
                                        || std::path::Path::new(&artifact.storage_ref).extension().and_then(|extension| extension.to_str())
                                            .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "mp4" | "webm" | "mov" | "mkv" | "avi"));
                                    if is_video && ui.small_button("Aperçu intégré").clicked() {
                                        requested_artifact_job = Some((artifact.clone(), ArtifactAction::Video));
                                    }
                                    let is_image = artifact.kind.eq_ignore_ascii_case("image")
                                        || artifact.mime_type.to_ascii_lowercase().starts_with("image/");
                                    if is_image && ui.small_button("Aperçu image").clicked() {
                                        requested_artifact_job = Some((artifact.clone(), ArtifactAction::Image));
                                    }
                                    let is_audio = artifact.kind.eq_ignore_ascii_case("audio")
                                        || artifact.mime_type.to_ascii_lowercase().starts_with("audio/")
                                        || std::path::Path::new(&artifact.storage_ref).extension().and_then(|extension| extension.to_str())
                                            .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "opus" | "wma"));
                                    if is_audio && ui.small_button("Écouter dans Desktop").clicked() {
                                        requested_audio_preview = Some((artifact.name.clone(), artifact.storage_ref.clone(), artifact.sha256.clone()));
                                    }
                                    let text_extension = std::path::Path::new(&artifact.storage_ref)
                                        .extension().and_then(|extension| extension.to_str())
                                        .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "json" | "txt" | "md" | "srt" | "vtt" | "csv"));
                                    if text_extension && ui.small_button("Copier le contenu").clicked() {
                                        requested_artifact_job = Some((artifact.clone(), ArtifactAction::Text { copy: true }));
                                    }
                                });
                                ui.small(format!("{} · {} · SHA-256 {}", artifact.tool_id, artifact.artifact_id, artifact.sha256));
                                ui.monospace(&artifact.storage_ref);
                                if let Some(prompt) = &artifact.prompt {
                                    ui.horizontal(|ui| {
                                        ui.label("Prompt enregistré");
                                        if ui.small_button("Copier le prompt").clicked() { ui.ctx().copy_text(prompt.clone()); }
                                    });
                                    ui.monospace(prompt);
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
        }
        if let Some((artifact, action)) = requested_artifact_job {
            self.start_artifact_job(&artifact, action);
        }
        if let Some((name, storage_ref, expected_sha256)) = requested_audio_preview {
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
        if let Some(error) = artifact_action_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = artifact_action_notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }

        if let Some(run) = &self.scripts.run {
            ui.add_space(10.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Détail du script sélectionné").strong());
                    ui.label(format!("{} · {} · {}", run.get("scriptId").and_then(Value::as_str).unwrap_or("—"), run.get("status").and_then(Value::as_str).unwrap_or("—"), run.get("runId").and_then(Value::as_str).unwrap_or("—")));
                });
                if let Some(error) = run.get("error").and_then(Value::as_str) { ui.colored_label(crate::ui_theme::error(ui), error); }
                if let Some(steps) = run.get("steps").and_then(Value::as_array) {
                    ui.label("Étapes");
                    for step in steps {
                        ui.small(format!("{} · {}", step.get("label").and_then(Value::as_str).or_else(|| step.get("stepId").and_then(Value::as_str)).unwrap_or("étape"), step.get("status").and_then(Value::as_str).unwrap_or("—")));
                    }
                }
                if let Some(outputs) = run.get("outputs") {
                    ui.label("Sorties déclarées par le moteur");
                    ui.monospace(serde_json::to_string_pretty(outputs).unwrap_or_default());
                } else {
                    ui.small("Ce moteur n’a pas enregistré de références d’artefacts pour cette exécution.");
                }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    ui.horizontal(|ui| {
                        ui.label(format!("Journaux · {} ligne(s)", logs.len()));
                        if ui.button("Copier les journaux").clicked() {
                            let text = logs.iter().map(|entry| format!("{} [{}] {}", entry.get("timestamp").and_then(Value::as_str).unwrap_or(""), entry.get("stream").and_then(Value::as_str).unwrap_or(""), entry.get("message").and_then(Value::as_str).unwrap_or(""))).collect::<Vec<_>>().join("\n");
                            ui.ctx().copy_text(text);
                        }
                    });
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for entry in logs.iter().rev().take(100).rev() {
                            let message = entry.get("message").and_then(Value::as_str).unwrap_or("");
                            ui.horizontal(|ui| {
                                ui.monospace(message);
                                if !message.is_empty() && ui.small_button("Copier").clicked() { ui.ctx().copy_text(message.to_owned()); }
                            });
                        }
                    });
                }
            });
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }
}
