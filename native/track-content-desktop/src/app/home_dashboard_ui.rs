//! Production dashboard and its project-scoped status summaries.

use super::{Screen, TrackContentApp, Value, egui, summarize_task_statuses};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum UnifiedZone {
    Sites,
    #[default]
    Operations,
}

const UNIFIED_ZONE_FOCUS_ID: &str = "production-home-unified-zone-focus";

pub(super) fn request_unified_zone_focus(ctx: &egui::Context, zone: UnifiedZone) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(UNIFIED_ZONE_FOCUS_ID), zone));
}

fn take_unified_zone_focus(ctx: &egui::Context) -> Option<UnifiedZone> {
    ctx.data_mut(|data| data.remove_temp(egui::Id::new(UNIFIED_ZONE_FOCUS_ID)))
}

impl TrackContentApp {
    pub(super) fn home_screen(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(16, 0))
            .show(ui, |ui| self.home_dashboard_contents(ui));
    }

    /// Plan servant à l'Accueil et au compteur Copilote : celui de la session,
    /// sinon le dernier connu, uniquement s'il appartient au projet actif.
    pub(super) fn dashboard_plan(&self) -> Option<crate::domain::RunPlan> {
        self.shell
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
            })
    }

    fn home_dashboard_contents(&mut self, ui: &mut egui::Ui) {
        self.refresh_home_snapshot_if_needed();

        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        // Registry identities can be selected before their business rows are
        // imported; show that selection without unlocking project operations.
        let active_registry_project = self
            .project_catalog
            .registry_projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let is_diagnostic_fixture = active_project.as_ref().is_some_and(|active| {
            active.project_id == "gui-fixture"
                && active.draft_id.as_deref() == Some("GUI-FIXTURE-DRAFT")
        });
        let dashboard_plan = self.dashboard_plan();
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

        let (create_plan, _) = home_header(ui, active_project.is_some());
        if create_plan.clicked() {
            self.navigate_to_primary(Screen::Production);
        }

        ui.add_space(16.0);
        let project_ribbon = egui::Frame::new()
            .fill(ui.visuals().window_fill())
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let project_label = if is_diagnostic_fixture {
                            "DÉMONSTRATION"
                        } else if active_project.is_some() {
                            "PROJET ACTIF"
                        } else if active_registry_project.is_some() {
                            "PROJET SÉLECTIONNÉ"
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
                        } else if let Some(project) = &active_registry_project {
                            ui.label(egui::RichText::new(&project.title).size(19.0).strong());
                            ui.colored_label(
                                crate::ui_theme::warning(ui),
                                "Identité synchronisée · données métier non importées dans Desktop.",
                            );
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
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            if home_action_button(ui, "Projets").clicked() {
                open_projects = true;
            }
            if home_action_button(ui, "Voir les exécutions").clicked() {
                open_history = true;
            }
            if home_action_button(ui, "Actualiser le suivi").clicked() {
                refresh = true;
            }
        });
        if open_projects {
            self.navigate_to_primary(Screen::Projects);
        }
        if open_history {
            request_unified_zone_focus(ui.ctx(), UnifiedZone::Operations);
            self.refresh_operations();
        }
        if refresh {
            self.refresh_home_snapshot();
        }

        ui.add_space(14.0);
        let project_plan_count = recent_plan_runs.len();
        let metrics = [
            (
                "PLANS RÉCENTS",
                project_plan_count.to_string(),
                "liés au projet actif",
            ),
            (
                "EXÉCUTIONS",
                self.scripts.history.len().to_string(),
                "historique de scripts",
            ),
            ("ACTIVES", active_scripts.to_string(), "en cours"),
            (
                "À REPRENDRE",
                issues.len().to_string(),
                "erreurs non résolues",
            ),
        ];
        let metric_columns = if ui.available_width() >= 820.0 {
            4
        } else if ui.available_width() >= 520.0 {
            2
        } else {
            1
        };
        ui.columns(metric_columns, |columns| {
            for (index, (label, value, detail)) in metrics.iter().enumerate() {
                home_metric(&mut columns[index % metric_columns], label, value, detail);
            }
        });
        ui.add_space(16.0);

        let project_id = self.shell.project_id.clone();
        let content_width = ui.available_width();
        let mut sites_response = None;
        let mut operations_response = None;
        if content_width >= 1_500.0 {
            ui.horizontal_top(|row| {
                let gap = row.spacing().item_spacing.x;
                let column_width = ((row.available_width() - gap * 2.0) * 0.24).max(260.0);
                let operations_width =
                    (row.available_width() - gap * 2.0 - column_width * 2.0).max(520.0);
                row.allocate_ui_with_layout(
                    egui::vec2(column_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |column| {
                        home_agents_panel(
                            column,
                            self,
                            active_project.is_some(),
                            dashboard_plan.as_ref(),
                            &recent_plan_runs,
                            active_scripts,
                            &issues,
                            520.0,
                        );
                    },
                );
                row.add_space(gap);
                let sites = row.allocate_ui_with_layout(
                    egui::vec2(column_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |column| home_sites_panel(column, self, &project_id, 520.0),
                );
                sites_response = Some(sites.response);
                row.add_space(gap);
                let operations = row.allocate_ui_with_layout(
                    egui::vec2(operations_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |column| home_operations_panel(column, self, 520.0),
                );
                operations_response = Some(operations.response);
            });
        } else if content_width >= 820.0 {
            ui.horizontal_top(|row| {
                let gap = row.spacing().item_spacing.x;
                let available = row.available_width() - gap;
                let left_width = available * 0.42;
                let operations_width = available - left_width;
                row.allocate_ui_with_layout(
                    egui::vec2(left_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |column| {
                        home_agents_panel(
                            column,
                            self,
                            active_project.is_some(),
                            dashboard_plan.as_ref(),
                            &recent_plan_runs,
                            active_scripts,
                            &issues,
                            360.0,
                        );
                        column.add_space(10.0);
                        sites_response = Some(home_sites_panel(column, self, &project_id, 380.0));
                    },
                );
                row.add_space(gap);
                let operations = row.allocate_ui_with_layout(
                    egui::vec2(operations_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |column| home_operations_panel(column, self, 520.0),
                );
                operations_response = Some(operations.response);
            });
        } else {
            home_agents_panel(
                ui,
                self,
                active_project.is_some(),
                dashboard_plan.as_ref(),
                &recent_plan_runs,
                active_scripts,
                &issues,
                240.0,
            );
            ui.add_space(10.0);
            sites_response = Some(home_sites_panel(ui, self, &project_id, 360.0));
            ui.add_space(10.0);
            operations_response = Some(home_operations_panel(ui, self, 420.0));
        }

        match take_unified_zone_focus(ui.ctx()) {
            Some(UnifiedZone::Sites) => {
                if let Some(response) = sites_response {
                    response.scroll_to_me(Some(egui::Align::Min));
                }
            }
            Some(UnifiedZone::Operations) => {
                if let Some(response) = operations_response {
                    response.scroll_to_me(Some(egui::Align::Min));
                }
            }
            None => {}
        }
    }
}

/// The text column cannot consume the action's width. Small workspaces stack
/// the action below the complete title/help block instead of painting over it.
fn home_header(ui: &mut egui::Ui, has_project: bool) -> (egui::Response, egui::Rect) {
    fn text(ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Espace de production des agents")
                .size(26.0)
                .strong(),
        );
        ui.label(egui::RichText::new("Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.")
            .size(14.0).color(ui.visuals().weak_text_color()));
    }
    fn action(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
        let button = egui::Button::new(
            egui::RichText::new("＋  Créer un plan agent")
                .strong()
                .color(crate::ui_theme::accent_text(ui)),
        )
        .fill(crate::ui_theme::accent(ui))
        .stroke(egui::Stroke::NONE)
        .min_size(egui::vec2(196.0, 42.0));
        ui.add_enabled(enabled, button).on_hover_text(if enabled {
            "Ouvrir Nouvelle production pour préparer un plan lié au projet actif."
        } else {
            "Choisis un projet avant de créer un plan."
        })
    }
    if ui.available_width() < 820.0 {
        let text_rect = ui.vertical(text).response.rect;
        ui.add_space(8.0);
        (action(ui, has_project), text_rect)
    } else {
        let text_width = ui.available_width() - 196.0 - ui.spacing().item_spacing.x;
        ui.horizontal(|ui| {
            let text_rect = ui
                .allocate_ui_with_layout(
                    egui::vec2(text_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_max_width(text_width);
                        ui.set_min_width(text_width);
                        text(ui);
                    },
                )
                .response
                .rect;
            (action(ui, has_project), text_rect)
        })
        .inner
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;
    #[test]
    fn title_help_and_action_do_not_overlap_at_dock_widths() {
        for width in [300.0, 420.0, 640.0, 819.0, 820.0, 899.0, 900.0, 1100.0] {
            for enabled in [false, true] {
                let ctx = egui::Context::default();
                for _ in 0..3 {
                    let _ = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 600.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let available = ui.max_rect();
                                let (button, text) = home_header(ui, enabled);
                                assert!(
                                    !button.rect.intersects(text),
                                    "width {width}: {text:?}, {:?}",
                                    button.rect
                                );
                                assert!(
                                    available.contains_rect(text)
                                        && available.contains_rect(button.rect)
                                );
                                assert_eq!(button.enabled(), enabled);
                            });
                        },
                    );
                }
            }
        }
    }
}

fn home_action_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(label)
            .fill(ui.visuals().window_fill())
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(7)
            .min_size(egui::vec2(0.0, 38.0)),
    )
}

fn home_primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.add_sized(
            egui::vec2(190.0, 38.0),
            egui::Button::new(
                egui::RichText::new(label)
                    .strong()
                    .color(crate::ui_theme::accent_text(ui)),
            )
            .fill(crate::ui_theme::accent(ui))
            .stroke(egui::Stroke::NONE)
            .corner_radius(7),
        )
    })
    .inner
}

fn home_panel(
    ui: &mut egui::Ui,
    min_height: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    egui::Frame::new()
        .fill(ui.visuals().window_fill())
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(12)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(min_height);
            add_contents(ui);
        })
        .response
}

fn home_agents_panel(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    has_active_project: bool,
    dashboard_plan: Option<&crate::domain::RunPlan>,
    recent_plan_runs: &[crate::domain::RunSummary],
    active_scripts: usize,
    issues: &[String],
    min_height: f32,
) -> egui::Response {
    home_panel(ui, min_height, |ui| {
        show_home_plan(ui, app, has_active_project, dashboard_plan);
        ui.add_space(10.0);
        show_home_executions(ui, app, recent_plan_runs, active_scripts);
        ui.add_space(10.0);
        show_home_issues(ui, app, issues);
    })
}

fn home_sites_panel(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    project_id: &str,
    min_height: f32,
) -> egui::Response {
    home_panel(ui, min_height, |ui| {
        ui.heading("Sites et médias");
        ui.label("Recherche de vidéos et d’images pour le projet actif.");
        ui.add_space(8.0);
        app.workspaces
            .sites_workspace
            .unified_panel_ui(ui, project_id);
    })
}

fn home_operations_panel(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    min_height: f32,
) -> egui::Response {
    home_panel(ui, min_height, |ui| {
        app.unified_operations_panel(ui);
    })
}

fn home_metric(ui: &mut egui::Ui, label: &str, value: &str, detail: &str) {
    egui::Frame::new()
        .fill(ui.visuals().window_fill())
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(label)
                            .size(10.0)
                            .strong()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(value).size(24.0).strong());
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(detail)
                                .size(11.0)
                                .color(ui.visuals().weak_text_color()),
                        );
                    });
                });
            });
        });
}

fn show_home_plan(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    has_active_project: bool,
    dashboard_plan: Option<&crate::domain::RunPlan>,
) {
    ui.label(
        egui::RichText::new("PLANIFICATION")
            .size(11.0)
            .strong()
            .color(crate::ui_theme::accent(ui)),
    );
    ui.label(egui::RichText::new("Plan et tâches").size(18.0).strong());
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(12.0);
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
        if home_primary_button(ui, "Ouvrir ce plan ›").clicked() {
            app.open_run(&plan.run_id);
        }
    } else if !has_active_project {
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(9)
            .inner_margin(egui::Margin::symmetric(14, 18))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(70.0);
                ui.label("Choisis un projet actif pour afficher ses plans et tâches.");
            });
        ui.add_space(12.0);
        if home_primary_button(ui, "Ouvrir les projets ›").clicked() {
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
        if home_primary_button(ui, "Ouvrir le dernier plan ›").clicked() {
            app.open_run(&run.run_id);
        }
    } else {
        ui.label(egui::RichText::new("Aucun plan enregistré pour ce projet.").strong());
        ui.small("Les tâches apparaîtront ici après la création d’un plan.");
    }
}

fn show_home_issues(ui: &mut egui::Ui, app: &mut TrackContentApp, issues: &[String]) {
    ui.label(
        egui::RichText::new(format!("À REPRENDRE · {}", issues.len()))
            .size(11.0)
            .strong()
            .color(if issues.is_empty() {
                crate::ui_theme::success(ui)
            } else {
                crate::ui_theme::error(ui)
            }),
    );
    ui.label(
        egui::RichText::new("Échecs et validations à reprendre")
            .size(18.0)
            .strong(),
    );
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(12.0);
    if issues.is_empty() {
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(9)
            .inner_margin(egui::Margin::symmetric(14, 18))
            .show(ui, |ui| {
                let empty_width = ui.available_width();
                ui.allocate_ui_with_layout(
                    egui::vec2(empty_width, 70.0),
                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            egui::RichText::new(
                                "Aucun échec non résolu. Les anciennes tentatives restent dans l’historique.",
                            )
                            .color(ui.visuals().weak_text_color()),
                        );
                    },
                );
            });
    } else {
        egui::ScrollArea::vertical()
            .id_salt("home-unresolved-issues")
            .max_height(270.0)
            .show(ui, |ui| {
                for issue in issues {
                    ui.horizontal_top(|ui| {
                        ui.label(egui::RichText::new("●").color(crate::ui_theme::error(ui)));
                        ui.add(egui::Label::new(issue).truncate());
                    });
                    ui.separator();
                }
            });
    }
    ui.add_space(12.0);
    if ui
        .add(
            egui::Button::new("Consulter tous les résultats ›")
                .fill(ui.visuals().window_fill())
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(7)
                .min_size(egui::vec2(0.0, 38.0)),
        )
        .clicked()
    {
        app.shell.screen = Screen::Home;
        request_unified_zone_focus(ui.ctx(), UnifiedZone::Operations);
        app.refresh_operations();
    }
}

pub(super) fn show_home_executions(
    ui: &mut egui::Ui,
    app: &mut TrackContentApp,
    recent_plan_runs: &[crate::domain::RunSummary],
    active_scripts: usize,
) {
    ui.label(
        egui::RichText::new("ACTIVITÉ LOCALE")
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
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(12.0);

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
        egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(9)
            .inner_margin(egui::Margin::symmetric(12, 26))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let empty_width = ui.available_width();
                ui.allocate_ui_with_layout(
                    egui::vec2(empty_width, 70.0),
                    egui::Layout::centered_and_justified(egui::Direction::TopDown),
                    |ui| {
                        ui.label(
                            egui::RichText::new(
                                "Aucune exécution de script récente dans le périmètre actif.",
                            )
                            .color(ui.visuals().weak_text_color()),
                        );
                    },
                );
            });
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
                        app.open_agent_scripts_for_run(run.clone());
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

pub(super) fn unresolved_home_issues(
    app: &TrackContentApp,
    dashboard_plan: Option<&crate::domain::RunPlan>,
) -> Vec<String> {
    let mut issues = Vec::new();
    if let Some(plan) = dashboard_plan {
        issues.extend(
            plan.tasks
                .iter()
                .filter(|task| plan_task_is_unresolved(task.status.as_str()))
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
            .filter(|operation| operation_is_unresolved(operation.status.as_str()))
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
            .filter(|run| script_run_is_unresolved(run, &app.scripts.history))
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

fn plan_task_is_unresolved(status: &str) -> bool {
    matches!(status, "failed" | "blocked_dependency" | "interrupted")
}

fn operation_is_unresolved(status: &str) -> bool {
    matches!(status, "failed" | "blocked" | "interrupted")
}

fn script_run_is_unresolved(run: &Value, history: &[Value]) -> bool {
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
    !history.iter().any(|candidate| {
        candidate.get("scriptId").and_then(Value::as_str) == Some("project.registry-sync")
            && candidate.get("projectId").and_then(Value::as_str) == Some(project_id)
            && candidate.get("status").and_then(Value::as_str) == Some("completed")
            && candidate
                .get("completedAt")
                .and_then(Value::as_str)
                .is_some_and(|completed_at| completed_at > failed_started_at)
    })
}

/// Nombre entier des reprises en attente, sans le plafond d'affichage de
/// l'Accueil : c'est lui qui alimente le compteur Copilote de la barre de titre.
pub(super) fn unresolved_home_issue_count(
    app: &TrackContentApp,
    dashboard_plan: Option<&crate::domain::RunPlan>,
) -> usize {
    let tasks = dashboard_plan
        .map(|plan| {
            plan.tasks
                .iter()
                .filter(|task| plan_task_is_unresolved(task.status.as_str()))
                .count()
        })
        .unwrap_or_default();
    let operations = app
        .shell
        .operations
        .iter()
        .filter(|operation| operation_is_unresolved(operation.status.as_str()))
        .count();
    let runs = app
        .scripts
        .history
        .iter()
        .filter(|run| script_run_is_unresolved(run, &app.scripts.history))
        .count();
    tasks + operations + runs
}
