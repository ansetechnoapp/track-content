//! Production plan and operation history screens.

use super::{RunPlan, TrackContentApp, Value, egui, format_duration};

impl TrackContentApp {
    pub(super) fn production_screen(&mut self, ui: &mut egui::Ui) {
        let Some(recipe) = self.selected_recipe() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le catalogue de recettes est indisponible.",
            );
            return;
        };
        if self.shell.current_plan.is_none() && self.shell.production_stage > 1 {
            self.shell.production_stage = 1;
        }
        let active_project_title = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| project.title.clone());
        let project_title_matches = active_project_title
            .as_deref()
            .is_some_and(|title| title == self.shell.project_title);
        let (ready_to_build, blockers) = self.production_readiness(&recipe);

        ui.label(
            egui::RichText::new("ATELIER NATIF · NOUVELLE PRODUCTION")
                .small()
                .strong(),
        );
        ui.heading("Choisir une recette et préparer son plan");
        ui.label("Le plan reste lié au projectId actif. Aucune étape de production ne démarre depuis cette préparation.");
        ui.add_space(10.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(if self.shell.project_id.is_empty() {
                            "CONTEXTE REQUIS"
                        } else {
                            "PROJET ACTIF"
                        })
                        .small()
                        .strong(),
                    );
                    ui.strong(
                        active_project_title
                            .as_deref()
                            .unwrap_or("Aucun projet actif"),
                    );
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.small("projectId");
                    ui.label(if self.shell.project_id.is_empty() {
                        "aucun"
                    } else {
                        self.shell.project_id.as_str()
                    });
                });
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = super::Screen::Projects;
                }
                if !project_title_matches {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Le titre du plan devra correspondre exactement au projet actif.",
                    );
                }
            });
        });
        ui.add_space(10.0);

        let stages = ["Profil", "Brief et sources", "Plan", "Revue humaine"];
        let plan_exists = self.shell.current_plan.is_some();
        ui.columns(stages.len(), |columns| {
            for (index, title) in stages.iter().enumerate() {
                let enabled = index < 2 || plan_exists;
                let step_width = columns[index].available_width();
                if columns[index]
                    .add_enabled(
                        enabled,
                        egui::Button::new(format!("0{}  {title}", index + 1))
                            .selected(index == self.shell.production_stage)
                            .min_size(egui::vec2(step_width, 38.0)),
                    )
                    .clicked()
                {
                    self.shell.production_stage = index;
                }
            }
        });
        ui.add_space(10.0);

        match self.shell.production_stage {
            0 => self.render_recipe_catalog(ui, &recipe),
            1 => self.render_production_brief(
                ui,
                &recipe,
                active_project_title.as_deref(),
                ready_to_build,
                &blockers,
            ),
            2 => {
                if let Some(plan) = self.shell.current_plan.clone() {
                    self.show_plan(ui, &plan);
                } else {
                    ui.label("Enregistre le brief et les sources avant d’afficher le plan.");
                }
            }
            _ => {
                if let Some(plan) = self.shell.current_plan.clone() {
                    self.show_human_review(ui, &plan);
                } else {
                    ui.label("La revue humaine apparaîtra après la préparation d’un plan.");
                }
            }
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }

    fn production_readiness(&self, recipe: &super::RecipeManifest) -> (bool, Vec<String>) {
        let mut blockers = Vec::new();
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        if self.shell.project_id.trim().is_empty()
            || self.shell.project_id == "desktop-global"
            || active_project.is_none()
        {
            blockers.push("Sélectionner un projet actif".to_owned());
        } else if active_project.is_some_and(|project| project.title != self.shell.project_title) {
            blockers.push("Confirmer le titre exact du projet actif".to_owned());
        }
        if self.shell.brief.trim().is_empty() {
            blockers.push("Décrire le résultat attendu".to_owned());
        }
        for input in &recipe.inputs {
            let value = self
                .shell
                .input_values
                .get(&input.id)
                .map(String::as_str)
                .unwrap_or_default()
                .trim();
            if value.is_empty() {
                if input.required {
                    blockers.push(format!("Fournir {}", input.label));
                }
                continue;
            }
        }
        (blockers.is_empty(), blockers)
    }

    fn render_recipe_catalog(&mut self, ui: &mut egui::Ui, selected: &super::RecipeManifest) {
        let recipes = self.shell.recipes.clone();
        let width = ui.available_width();
        if width >= 1120.0 {
            ui.columns(4, |columns| {
                for column_index in 0..3 {
                    columns[column_index].vertical(|ui| {
                        for (index, recipe) in recipes
                            .iter()
                            .enumerate()
                            .filter(|(index, _)| index % 3 == column_index)
                        {
                            self.render_recipe_option(ui, index, recipe);
                        }
                    });
                }
                self.render_recipe_detail(&mut columns[3], selected);
            });
        } else if width >= 720.0 {
            ui.columns(2, |columns| {
                egui::ScrollArea::vertical()
                    .id_salt("production-profile-catalog")
                    .max_height(680.0)
                    .show(&mut columns[0], |ui| {
                        for (index, recipe) in recipes.iter().enumerate() {
                            self.render_recipe_option(ui, index, recipe);
                        }
                    });
                self.render_recipe_detail(&mut columns[1], selected);
            });
        } else {
            egui::ScrollArea::vertical()
                .id_salt("production-profile-catalog-narrow")
                .max_height(420.0)
                .show(ui, |ui| {
                    for (index, recipe) in recipes.iter().enumerate() {
                        self.render_recipe_option(ui, index, recipe);
                    }
                });
            self.render_recipe_detail(ui, selected);
        }
    }

    fn render_recipe_option(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        recipe: &super::RecipeManifest,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            let is_selected = index == self.shell.selected_recipe;
            let label = format!("{}\n\n{}", recipe.title, recipe.summary);
            if ui
                .add_sized(
                    [ui.available_width(), 116.0],
                    egui::Button::new(label).selected(is_selected).wrap(),
                )
                .clicked()
                && !is_selected
            {
                self.shell.selected_recipe = index;
                self.shell.current_plan = None;
                self.shell.production_stage = 0;
                self.shell.error = None;
                self.shell.notice = None;
                self.shell.input_values.clear();
            }
            ui.small(&recipe.content_family);
        });
        ui.add_space(5.0);
    }

    fn render_recipe_detail(&mut self, ui: &mut egui::Ui, selected: &super::RecipeManifest) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("FICHE DU PROFIL").small().strong());
            ui.heading(&selected.title);
            ui.label(format!("Version {}", selected.version));
            ui.label(&selected.summary);
            ui.separator();
            ui.label(egui::RichText::new("APPROCHE").small().strong());
            ui.label(&selected.production_approach);
            ui.add_space(10.0);
            ui.label(egui::RichText::new("RÈGLE DES SOURCES").small().strong());
            ui.label(selected.media_mode.to_string());
            ui.add_space(10.0);
            ui.label(egui::RichText::new("PRÉPARATION").small().strong());
            ui.label(format!(
                "{} étape(s) · {} source(s) requise(s)",
                selected.tasks.len(),
                selected
                    .inputs
                    .iter()
                    .filter(|input| input.required)
                    .count()
            ));
            ui.add_space(12.0);
            if ui
                .add_sized(
                    [ui.available_width(), 42.0],
                    egui::Button::new("Continuer vers le brief"),
                )
                .clicked()
            {
                self.shell.production_stage = 1;
            }
            ui.small("Les profils et leurs règles proviennent du catalogue natif.");
        });
    }

    fn render_production_brief(
        &mut self,
        ui: &mut egui::Ui,
        recipe: &super::RecipeManifest,
        active_project_title: Option<&str>,
        ready_to_build: bool,
        blockers: &[String],
    ) {
        if ui.available_width() >= 760.0 {
            ui.columns(2, |columns| {
                self.render_brief_editor(&mut columns[0], recipe, active_project_title);
                self.render_source_inputs(&mut columns[1], recipe, blockers);
            });
        } else {
            self.render_brief_editor(ui, recipe, active_project_title);
            ui.add_space(8.0);
            self.render_source_inputs(ui, recipe, blockers);
        }
        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(if ready_to_build {
                            "PRÊT À CONSTRUIRE"
                        } else {
                            "PLAN BLOQUÉ"
                        })
                        .small()
                        .strong(),
                    );
                    ui.label(if ready_to_build {
                        "Le contexte exact, le brief et les champs requis sont renseignés; les chemins seront revérifiés."
                    } else {
                        "Complète les éléments signalés avant d’enregistrer le plan."
                    });
                });
                if ui
                    .add_enabled(
                        ready_to_build,
                        egui::Button::new("Construire et enregistrer le plan"),
                    )
                    .clicked()
                {
                    self.create_plan();
                }
            });
        });
    }

    fn render_brief_editor(
        &mut self,
        ui: &mut egui::Ui,
        recipe: &super::RecipeManifest,
        active_project_title: Option<&str>,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "PROFIL SÉLECTIONNÉ · {} v{}",
                    recipe.title, recipe.version
                ))
                .small()
                .strong(),
            );
            ui.heading("Brief de production");
            ui.label(&recipe.summary);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("PROJET ACTIF").small().strong());
                ui.label(active_project_title.unwrap_or("Aucun projet actif"));
                if ui.small_button("Changer…").clicked() {
                    self.shell.screen = super::Screen::Projects;
                }
            });
            ui.small(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    &self.shell.project_id
                }
            ));
            ui.label("Titre exact du projet");
            ui.add(
                egui::TextEdit::singleline(&mut self.shell.project_title)
                    .hint_text("Titre du projet actif"),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("RÉSULTAT ATTENDU · OBLIGATOIRE")
                    .small()
                    .strong(),
            );
            ui.add(
                egui::TextEdit::multiline(&mut self.shell.brief)
                    .desired_rows(7)
                    .desired_width(f32::INFINITY)
                    .hint_text("Décris ce que le public doit apprendre, comprendre ou voir."),
            );
            ui.small("Le brief est enregistré dans le plan natif avec son projectId.");
        });
    }

    fn render_source_inputs(
        &mut self,
        ui: &mut egui::Ui,
        recipe: &super::RecipeManifest,
        blockers: &[String],
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("SOURCES NÉCESSAIRES").small().strong());
            if recipe.inputs.is_empty() {
                ui.heading("Aucune source requise");
                ui.label("Cette recette prépare son plan sans média fourni par l’utilisateur.");
            } else {
                for input in &recipe.inputs {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(&input.label).strong());
                    ui.small(if input.required {
                        "Obligatoire"
                    } else if input.agent_can_create {
                        "Facultative · l’agent peut la créer"
                    } else {
                        "Facultative"
                    });
                    let value = self.shell.input_values.entry(input.id.clone()).or_default();
                    match input.kind {
                        crate::domain::InputKind::Text => {
                            ui.add(
                                egui::TextEdit::multiline(value)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Notes complémentaires"),
                            );
                        }
                        _ => {
                            ui.add(
                                egui::TextEdit::singleline(value)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Chemin complet du fichier ou du dossier"),
                            );
                            ui.small("Le chemin sera vérifié au moment de construire le plan.");
                        }
                    }
                    ui.small(&input.description);
                }
            }
            ui.separator();
            ui.label(egui::RichText::new("CONTRÔLE DES SOURCES").small().strong());
            if blockers.is_empty() {
                ui.colored_label(
                    crate::ui_theme::success(ui),
                    "Projet exact, brief et champs de sources renseignés.",
                );
            } else {
                for blocker in blockers {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        format!("À compléter · {blocker}"),
                    );
                }
            }
        });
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
            if ui.button("Revue humaine").clicked() {
                self.shell.production_stage = 3;
            }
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
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("DÉPENDANCES ET ÉTAT DES ÉTAPES")
                .small()
                .strong(),
        );
        for task in &plan.tasks {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("{:02}", task.sequence)).strong());
                    ui.heading(&task.title);
                    ui.label(&task.status);
                });
                ui.small(format!("{} · {}", task.id, task.executor));
                if task.depends_on.is_empty() {
                    ui.small("Étape initiale du graphe");
                } else {
                    let dependencies = task.depends_on.join(" · ");
                    ui.small(format!("Dépend de : {dependencies}"));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.small(format!(
                        "Verrous : {}",
                        if task.resource_locks.is_empty() {
                            "aucun".to_owned()
                        } else {
                            task.resource_locks.join(", ")
                        }
                    ));
                    if let Some(estimate) = &task.resource_estimate {
                        ui.small(format!(
                            "Budget estimé : {} Mio · {} thread(s)",
                            estimate.memory_mib, estimate.cpu_threads
                        ));
                    }
                    ui.small(format!(
                        "Durée : {}",
                        task.duration_ms
                            .map(format_duration)
                            .unwrap_or_else(|| "—".to_owned())
                    ));
                });
                if let Some(operation) = task.local_operation {
                    ui.small(format!("Contrôle local : {operation}"));
                }
                if let Some(error) = &task.error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if task.result.is_some() {
                    ui.small("Résultat enregistré — détails disponibles ci-dessous");
                }
            });
            ui.add_space(5.0);
        }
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
        ui.small(format!("Identifiant : {}", plan.run_id));
    }

    fn show_human_review(&mut self, ui: &mut egui::Ui, plan: &RunPlan) {
        let plan_matches_active = self.plan_matches_active_project(plan);
        ui.label(
            egui::RichText::new("ATELIER NATIF · 04 · REVUE")
                .small()
                .strong(),
        );
        ui.heading("Revue humaine");
        ui.label("Lis les résultats associés aux étapes du plan. Une décision ne change pas les fichiers de production.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.small("PLAN LIÉ");
                    ui.strong(&plan.project_title);
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.small("ÉTAT");
                    ui.label(&plan.status);
                });
                ui.vertical(|ui| {
                    ui.small("IDENTIFIANT");
                    ui.label(&plan.run_id);
                });
                ui.small("Les chemins et les gardes métier sont revérifiés au moment de l’enregistrement.");
            });
            if !plan_matches_active {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Lecture seule : ce plan n’est pas lié au projectId actif exact.",
                );
            }
        });
        let review_tasks: Vec<_> = plan
            .tasks
            .iter()
            .filter(|task| task.executor == crate::domain::ExecutorKind::HumanReview)
            .cloned()
            .collect();
        if review_tasks.is_empty() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aucune revue humaine dans cette recette");
                ui.label("Le catalogue natif ne déclare pas d’étape de décision pour ce plan.");
            });
        }
        for task in review_tasks {
            let dependencies_ready = task.depends_on.iter().all(|dependency| {
                plan.tasks
                    .iter()
                    .any(|candidate| candidate.id == *dependency && candidate.status == "completed")
            });
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("DÉCISION ATTENDUE").small().strong());
                ui.heading(&task.title);
                ui.label(format!("État : {}", task.status));
                if !dependencies_ready {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "La revue attend la fin de toutes ses dépendances.",
                    );
                    ui.small(format!("Dépend de : {}", task.depends_on.join(" · ")));
                } else if task.status == "awaiting_review" {
                    ui.label("Lis les résultats du plan, puis confirme ou refuse cette version.");
                    let note = self.shell.review_notes.entry(task.id.clone()).or_default();
                    ui.add(
                        egui::TextEdit::multiline(note)
                            .desired_rows(4)
                            .desired_width(ui.available_width())
                            .hint_text(
                                "Note facultative si tu approuves; obligatoire si tu refuses.",
                            ),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                plan_matches_active,
                                egui::Button::new("Approuver le plan"),
                            )
                            .clicked()
                        {
                            self.decide_review(&task.id, true);
                        }
                        if ui
                            .add_enabled(
                                plan_matches_active,
                                egui::Button::new("Refuser cette version"),
                            )
                            .clicked()
                        {
                            self.decide_review(&task.id, false);
                        }
                    });
                } else {
                    ui.label("La décision enregistrée est visible dans l’état du plan.");
                }
            });
        }
        if ui.button("← Retour au plan").clicked() {
            self.shell.production_stage = 2;
        }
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
        self.history_screen_redesigned(ui);
    }
}
