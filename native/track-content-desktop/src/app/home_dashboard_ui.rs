//! Production dashboard and its project-scoped status summaries.

use super::{Screen, TrackContentApp, Value, egui, summarize_task_statuses};

impl TrackContentApp {
    pub(super) fn home_screen(&mut self, ui: &mut egui::Ui) {
        self.refresh_home_snapshot_if_needed();

        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let is_diagnostic_fixture = active_project.as_ref().is_some_and(|active| {
            active.project_id == "gui-fixture"
                && active.draft_id.as_deref() == Some("GUI-FIXTURE-DRAFT")
        });
        let dashboard_plan = self
            .shell
            .current_plan
            .as_ref()
            .filter(|plan| self.plan_matches_active_project(plan))
            .cloned()
            .or_else(|| {
                self.shell
                    .home_latest_plan
                    .as_ref()
                    .filter(|plan| self.plan_matches_active_project(plan))
                    .cloned()
            });
        let recent_plan_runs = self
            .shell
            .history
            .iter()
            .filter(|run| run.project_id.as_deref() == Some(self.shell.project_id.as_str()))
            .take(3)
            .cloned()
            .collect::<Vec<_>>();
        let active_scripts = self
            .scripts
            .history
            .iter()
            .filter(|run| {
                run.get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            })
            .count();
        let issues = unresolved_home_issues(self, dashboard_plan.as_ref());

        let mut create_plan = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Espace de production des agents")
                        .size(26.0)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(
                        "Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.",
                    )
                    .size(14.0)
                    .color(ui.visuals().weak_text_color()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = egui::Button::new(
                    egui::RichText::new("＋  Créer un plan agent")
                        .strong()
                        .color(crate::ui_theme::accent_text(ui)),
                )
                .fill(crate::ui_theme::accent(ui))
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(196.0, 42.0));
                create_plan = ui
                    .add_enabled(active_project.is_some(), button)
                    .on_hover_text(if active_project.is_some() {
                        "Ouvrir Nouvelle production pour préparer un plan lié au projet actif."
                    } else {
                        "Choisis un projet avant de créer un plan."
                    })
                    .clicked();
            });
        });
        if create_plan {
            self.navigate_to_primary(Screen::Production);
        }

        ui.add_space(16.0);
        let project_ribbon = egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_ui(egui::vec2(4.0, 56.0), |ui| {
                        ui.painter().rect_filled(
                            ui.max_rect(),
                            egui::CornerRadius::same(2),
                            crate::ui_theme::accent(ui),
                        );
                    });
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        let project_label = if is_diagnostic_fixture {
                            "DÉMONSTRATION"
                        } else if active_project.is_some() {
                            "PROJET ACTIF"
                        } else {
                            "PROJET REQUIS"
                        };
                        ui.label(
                            egui::RichText::new(project_label)
                                .size(10.5)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        if let Some(project) = &active_project {
                            ui.label(egui::RichText::new(&project.title).size(19.0).strong());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "projectId · {}",
                                        project.project_id
                                    ))
                                    .size(11.5)
                                    .color(ui.visuals().weak_text_color()),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "draftId CapCut · {}",
                                        project.draft_id.as_deref().unwrap_or("aucune liaison")
                                    ))
                                    .size(11.5)
                                    .color(ui.visuals().weak_text_color()),
                                );
                            });
                        } else {
                            ui.label(
                                egui::RichText::new("Aucun projet importé ou sélectionné.")
                                    .size(17.0)
                                    .strong(),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "Sélectionne un projet pour associer les plans et les résultats à son projectId.",
                                )
                                .size(13.0)
                                .color(ui.visuals().weak_text_color()),
                            );
                        }
                    });
                });
            });
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                project_ribbon.response.rect.left_top(),
                egui::vec2(4.0, project_ribbon.response.rect.height()),
            ),
            egui::CornerRadius::same(2),
            crate::ui_theme::accent(ui),
        );

        ui.add_space(10.0);
        let mut open_projects = false;
        let mut open_history = false;
        let mut open_reference = false;
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Projets").clicked() {
                open_projects = true;
            }
            if ui.small_button("Voir les exécutions").clicked() {
                open_history = true;
            }
            if ui
                .small_button("Consulter les ressources Stickman")
                .clicked()
            {
                open_reference = true;
            }
            if ui.small_button("Actualiser le suivi").clicked() {
                refresh = true;
            }
        });
        if open_projects {
            self.navigate_to_primary(Screen::Projects);
        }
        if open_history {
            self.shell.screen = Screen::History;
            self.refresh_operations();
        }
        if open_reference {
            self.shell.screen = Screen::Reference;
        }
        if refresh {
            self.refresh_home_snapshot();
        }

        ui.add_space(12.0);
        let project_plan_count = recent_plan_runs.len();
        ui.horizontal(|ui| {
            home_metric(
                ui,
                "PLANS RÉCENTS",
                &project_plan_count.to_string(),
                "liés au projet actif",
            );
            ui.separator();
            home_metric(
                ui,
                "EXÉCUTIONS",
                &self.scripts.history.len().to_string(),
                "historique de scripts",
            );
            ui.separator();
            home_metric(ui, "ACTIVES", &active_scripts.to_string(), "en cours");
            ui.separator();
            home_metric(
                ui,
                "À REPRENDRE",
                &issues.len().to_string(),
                "erreurs non résolues",
            );
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        let content_width = ui.available_width();
        if content_width >= 920.0 {
            ui.columns(2, |columns| {
                show_home_plan(
                    &mut columns[0],
                    self,
                    active_project.is_some(),
                    dashboard_plan.as_ref(),
                );
                show_home_issues(&mut columns[1], self, &issues);
            });
        } else {
            show_home_plan(ui, self, active_project.is_some(), dashboard_plan.as_ref());
            ui.add_space(16.0);
            show_home_issues(ui, self, &issues);
        }

        ui.add_space(18.0);
        show_home_executions(ui, self, &recent_plan_runs, active_scripts);
    }
}

fn home_metric(ui: &mut egui::Ui, label: &str, value: &str, detail: &str) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(label)
                .size(10.0)
                .strong()
                .color(ui.visuals().weak_text_color()),
        );
        ui.label(egui::RichText::new(value).size(23.0).strong());
        ui.small(detail);
    });
}

fn show_home_plan(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    has_active_project: bool,
    dashboard_plan: Option<&crate::domain::RunPlan>,
) {
    ui.label(
        egui::RichText::new("PLAN ET TÂCHES")
            .size(11.0)
            .strong()
            .color(crate::ui_theme::accent(ui)),
    );
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(8.0);
    if let Some(plan) = dashboard_plan {
        let progress = summarize_task_statuses(plan.tasks.iter().map(|task| task.status.as_str()));
        ui.label(
            egui::RichText::new(format!(
                "{} · {} · {}",
                plan.project_title, plan.recipe_id, plan.status
            ))
            .strong(),
        );
        ui.small(format!("{} · {} tâche(s)", plan.run_id, progress.total));
        let fraction = if progress.total == 0 {
            0.0
        } else {
            progress.completed as f32 / progress.total as f32
        };
        ui.add(egui::ProgressBar::new(fraction).text(format!(
            "{} terminée(s) · {} active(s) · {} à valider · {} à reprendre · {} en attente",
            progress.completed,
            progress.running,
            progress.awaiting_review,
            progress.needs_attention,
            progress.waiting
        )));
        if app.shell.worker_active || plan.status == "running_checks" {
            ui.colored_label(crate::ui_theme::warning(ui), "Contrôles locaux en cours…");
        }
        let visible_tasks = plan
            .tasks
            .iter()
            .filter(|task| task.status != "completed")
            .take(4)
            .collect::<Vec<_>>();
        let visible_tasks = if visible_tasks.is_empty() {
            plan.tasks.iter().take(4).collect::<Vec<_>>()
        } else {
            visible_tasks
        };
        for task in visible_tasks {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{}. {} · {}",
                    task.sequence, task.title, task.status
                ));
                if let Some(error) = task.error.as_deref() {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
        }
        if ui.button("Ouvrir ce plan ›").clicked() {
            app.open_run(&plan.run_id);
        }
    } else if !has_active_project {
        ui.label("Choisis un projet actif pour afficher ses plans et tâches.");
        if ui.small_button("Ouvrir les projets ›").clicked() {
            app.navigate_to_primary(Screen::Projects);
        }
    } else if let Some(run) = app
        .shell
        .history
        .iter()
        .find(|run| run.project_id.as_deref() == Some(app.shell.project_id.as_str()))
        .cloned()
    {
        ui.label(format!(
            "{} · {} · {}",
            run.recipe_id, run.project_title, run.status
        ));
        ui.small("Le détail des tâches n’a pas pu être chargé.");
        if ui.button("Ouvrir le dernier plan ›").clicked() {
            app.open_run(&run.run_id);
        }
    } else {
        ui.label(egui::RichText::new("Aucun plan enregistré pour ce projet.").strong());
        ui.small("Les tâches apparaîtront ici après la création d’un plan.");
    }
}

fn show_home_issues(ui: &mut egui::Ui, app: &mut TrackContentApp, issues: &[String]) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!("À REPRENDRE · {}", issues.len()))
                    .size(10.0)
                    .strong()
                    .color(if issues.is_empty() {
                        crate::ui_theme::success(ui)
                    } else {
                        crate::ui_theme::error(ui)
                    }),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Échecs et validations à reprendre").size(17.0).strong());
            ui.separator();
            if issues.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "Aucun échec non résolu. Les anciennes tentatives restent dans l’historique.",
                    )
                    .color(ui.visuals().weak_text_color()),
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("home-unresolved-issues")
                    .max_height(270.0)
                    .show(ui, |ui| {
                        for issue in issues {
                            ui.horizontal_top(|ui| {
                                ui.label(
                                    egui::RichText::new("●")
                                        .color(crate::ui_theme::error(ui)),
                                );
                                ui.label(issue);
                            });
                            ui.separator();
                        }
                    });
            }
            if ui.small_button("Consulter tous les résultats ›").clicked() {
                app.shell.screen = Screen::History;
                app.refresh_operations();
            }
        });
}

fn show_home_executions(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    recent_plan_runs: &[crate::domain::RunSummary],
    active_scripts: usize,
) {
    ui.label(
        egui::RichText::new("EXÉCUTIONS RÉCENTES")
            .size(11.0)
            .strong()
            .color(crate::ui_theme::accent(ui)),
    );
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Exécutions récentes")
                .size(18.0)
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(format!(
                "{} exécution(s) de scripts · {} active(s)",
                app.scripts.history.len(),
                active_scripts
            ));
        });
    });
    ui.separator();

    for run in recent_plan_runs {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} · {} · {}",
                run.recipe_id, run.status, run.project_title
            ));
            if ui.small_button("Ouvrir").clicked() {
                app.open_run(&run.run_id);
            }
        });
    }

    if app.scripts.bridge.is_none() {
        ui.colored_label(
            crate::ui_theme::warning(ui),
            "Le registre de scripts agents n’est pas disponible.",
        );
    } else if app.scripts.history.is_empty() {
        ui.small("Aucune exécution de script récente dans le périmètre actif.");
    } else {
        let recent_scripts = app
            .scripts
            .history
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>();
        for run in recent_scripts {
            let script_id = run
                .get("scriptId")
                .and_then(Value::as_str)
                .unwrap_or("script inconnu");
            let status = run
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("état inconnu");
            let run_id = run.get("runId").and_then(Value::as_str).unwrap_or("");
            ui.horizontal(|ui| {
                ui.label(script_id);
                ui.colored_label(status_color(ui, status), status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !run_id.is_empty() && ui.small_button("Détails").clicked() {
                        app.scripts.run = Some(run.clone());
                        app.shell.screen = Screen::History;
                    }
                });
            });
            ui.separator();
        }
    }

    if recent_plan_runs.is_empty() {
        ui.small(if app.shell.project_id.trim().is_empty() {
            "Choisis un projet pour afficher ses plans récents."
        } else {
            "Aucun plan récent lié à ce projectId."
        });
    }
}

fn status_color(ui: &egui::Ui, status: &str) -> egui::Color32 {
    match status {
        "completed" => crate::ui_theme::success(ui),
        "failed" | "blocked" | "interrupted" => crate::ui_theme::error(ui),
        "running" | "queued" => crate::ui_theme::warning(ui),
        _ => ui.visuals().weak_text_color(),
    }
}

fn unresolved_home_issues(
    app: &TrackContentApp,
    dashboard_plan: Option<&crate::domain::RunPlan>,
) -> Vec<String> {
    let mut issues = Vec::new();
    if let Some(plan) = dashboard_plan {
        issues.extend(
            plan.tasks
                .iter()
                .filter(|task| {
                    matches!(
                        task.status.as_str(),
                        "failed" | "blocked_dependency" | "interrupted"
                    )
                })
                .take(5)
                .map(|task| {
                    format!(
                        "{} · {}{}",
                        task.title,
                        task.status,
                        task.error
                            .as_deref()
                            .map(|error| format!(" · {error}"))
                            .unwrap_or_default()
                    )
                }),
        );
    }
    issues.extend(
        app.shell
            .operations
            .iter()
            .filter(|operation| {
                matches!(
                    operation.status.as_str(),
                    "failed" | "blocked" | "interrupted"
                )
            })
            .take(5usize.saturating_sub(issues.len()))
            .map(|operation| {
                format!(
                    "{} · {} · {}",
                    operation.tool_id,
                    operation.status,
                    operation
                        .error
                        .as_deref()
                        .unwrap_or("consulter l’opération")
                )
            }),
    );
    issues.extend(
        app.scripts
            .history
            .iter()
            .filter(|run| {
                let is_failed = run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "failed" | "blocked"));
                if !is_failed {
                    return false;
                }
                if run.get("scriptId").and_then(Value::as_str) != Some("project.registry-sync") {
                    return true;
                }
                let (Some(project_id), Some(failed_started_at)) = (
                    run.get("projectId").and_then(Value::as_str),
                    run.get("startedAt").and_then(Value::as_str),
                ) else {
                    return true;
                };
                !app.scripts.history.iter().any(|candidate| {
                    candidate.get("scriptId").and_then(Value::as_str)
                        == Some("project.registry-sync")
                        && candidate.get("projectId").and_then(Value::as_str) == Some(project_id)
                        && candidate.get("status").and_then(Value::as_str) == Some("completed")
                        && candidate
                            .get("completedAt")
                            .and_then(Value::as_str)
                            .is_some_and(|completed_at| completed_at > failed_started_at)
                })
            })
            .take(5usize.saturating_sub(issues.len()))
            .map(|run| {
                format!(
                    "{} · {}",
                    run.get("scriptId")
                        .and_then(Value::as_str)
                        .unwrap_or("script inconnu"),
                    run.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("validation en échec")
                )
            }),
    );
    issues
}
