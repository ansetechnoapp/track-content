use super::TrackContentApp;
use super::state::AgentScriptsScope;
use eframe::egui;
use serde_json::Value;
use std::collections::BTreeSet;

impl TrackContentApp {
    pub(super) fn header(&mut self, ui: &mut egui::Ui, compact: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.heading("Scripts agents");
                ui.weak(if compact {
                    "Catalogue · runs · scheduler"
                } else {
                    "Catalogue local · exécutions · console · scheduler partagé"
                });
            });
            if !compact {
                ui.add_space(ui.available_width().max(0.0));
            }
            ui.label(if compact {
                "Portée"
            } else {
                "Portée de l’historique"
            });
            let scope_before = self.agent_scripts.scope;
            egui::ComboBox::from_id_salt("agent-scripts-run-scope")
                .selected_text(match self.agent_scripts.scope {
                    AgentScriptsScope::ProjetActif => {
                        if self.shell.project_id.is_empty() {
                            "Projet actif · Desktop global"
                        } else {
                            "Projet actif"
                        }
                    }
                    AgentScriptsScope::Bureau => "Bureau · Desktop global",
                    AgentScriptsScope::TousLesProjets => "Tous les projets",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.agent_scripts.scope,
                        AgentScriptsScope::ProjetActif,
                        "Projet actif",
                    );
                    ui.selectable_value(
                        &mut self.agent_scripts.scope,
                        AgentScriptsScope::Bureau,
                        "Bureau · Desktop global",
                    );
                    ui.selectable_value(
                        &mut self.agent_scripts.scope,
                        AgentScriptsScope::TousLesProjets,
                        "Tous les projets",
                    );
                });
            if scope_before != self.agent_scripts.scope {
                self.agent_scripts.history_requested = false;
                self.refresh_agent_scripts_history();
            }
            if ui.button("Actualiser").clicked() {
                self.agent_scripts.catalog_requested = false;
                self.agent_scripts.history_requested = false;
                self.agent_scripts.next_scheduler_refresh = None;
                self.agent_scripts.request_error = None;
                self.ensure_agent_scripts_data();
            }
            if ui
                .add_enabled(
                    !self.agent_scripts.diagnostics_loading,
                    egui::Button::new(if compact {
                        "Diagnostiquer"
                    } else {
                        "Diagnostiquer l’environnement"
                    }),
                )
                .clicked()
            {
                self.refresh_agent_scripts_runtime_diagnostics();
            }
        });
        if self.agent_scripts.catalog_loading || self.agent_scripts.history_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("Actualisation du registre local…");
            });
        }
        if let Some(error) = &self.agent_scripts.request_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.agent_scripts.notice {
            ui.colored_label(crate::ui_theme::accent(ui), notice);
        }
    }

    pub(super) fn summary_cards(&mut self, ui: &mut egui::Ui, available_width: f32) {
        let total = self.agent_scripts.catalog.len();
        let count_type = |kind: &str| {
            self.agent_scripts
                .catalog
                .iter()
                .filter(|script| script.get("type").and_then(Value::as_str) == Some(kind))
                .count()
        };
        let runs_in_scope = self
            .agent_scripts
            .history
            .iter()
            .filter(|run| match self.agent_scripts.scope {
                AgentScriptsScope::ProjetActif => {
                    run.get("projectId").and_then(Value::as_str)
                        == Some(self.current_agent_script_project_id())
                }
                AgentScriptsScope::Bureau => {
                    run.get("projectId").and_then(Value::as_str) == Some("desktop-global")
                }
                AgentScriptsScope::TousLesProjets => true,
            })
            .collect::<Vec<_>>();
        let active = runs_in_scope
            .iter()
            .filter(|run| {
                run.get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            })
            .count();
        let available = self
            .agent_scripts
            .scheduler
            .as_ref()
            .and_then(|status| status.get("availableMemoryMiB"))
            .and_then(Value::as_u64)
            .map(format_memory)
            .unwrap_or_else(|| "En attente".to_owned());
        let cards = [
            (
                "ACTIONS ACTIVÉES",
                total.to_string(),
                format!(
                    "{} tâches · {} utilitaires",
                    count_type("task"),
                    count_type("utility")
                ),
            ),
            (
                "WORKFLOWS & MODÈLES",
                format!("{} · {}", count_type("workflow"), count_type("template")),
                "workflows · modèles".to_owned(),
            ),
            (
                "EXÉCUTIONS ACTIVES",
                active.to_string(),
                format!(
                    "{} runs chargés · {}",
                    runs_in_scope.len(),
                    match self.agent_scripts.scope {
                        AgentScriptsScope::TousLesProjets => "multi-projets",
                        AgentScriptsScope::Bureau => "bureau global",
                        AgentScriptsScope::ProjetActif => "projet actif",
                    }
                ),
            ),
            (
                "BUDGET PARTAGÉ",
                format!("{available} libres"),
                scheduler_cpu_summary(self.agent_scripts.scheduler.as_ref()),
            ),
        ];
        if available_width < 1100.0 {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Actions · {total}"));
                ui.small(format!(
                    "Workflows / modèles · {} / {}",
                    count_type("workflow"),
                    count_type("template")
                ));
                ui.small(format!("Runs actifs · {active} / {}", runs_in_scope.len()));
                ui.small(format!(
                    "Budget · {available} · {}",
                    scheduler_cpu_summary(self.agent_scripts.scheduler.as_ref())
                ));
            });
            return;
        }
        let columns = 4;
        ui.columns(columns, |columns_ui| {
            for (index, (label, value, hint)) in cards.iter().enumerate() {
                let column = index % columns;
                crate::ui_theme::workspace_panel(&mut columns_ui[column], |ui| {
                    ui.set_min_height(60.0);
                    ui.small(*label);
                    ui.heading(value);
                    ui.weak(hint);
                });
            }
        });
    }

    pub(super) fn runtime_and_scheduler(&mut self, ui: &mut egui::Ui, compact: bool) {
        let runtimes = self
            .agent_scripts
            .diagnostics
            .as_ref()
            .and_then(|value| value.get("runtimes"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.small("RUNTIMES");
            for (id, label) in [
                ("runtime.node-version", "Node.js"),
                ("runtime.python-version", "Python"),
                ("video.ffmpeg-version", "FFmpeg"),
                ("video.tools-check", "Outils vidéo"),
            ] {
                let runtime = runtimes
                    .iter()
                    .find(|runtime| runtime.get("id").and_then(Value::as_str) == Some(id));
                let available = runtime
                    .and_then(|runtime| runtime.get("available"))
                    .and_then(Value::as_bool);
                let (status, color) = match available {
                    Some(true) => (
                        runtime
                            .and_then(|runtime| runtime.get("version"))
                            .and_then(Value::as_str)
                            .unwrap_or("Disponible")
                            .to_owned(),
                        crate::ui_theme::success(ui),
                    ),
                    Some(false) => (
                        runtime
                            .and_then(|runtime| runtime.get("error"))
                            .and_then(Value::as_str)
                            .map(|error| format!("Erreur · {}", truncate(error, 28)))
                            .unwrap_or_else(|| "Indisponible".to_owned()),
                        crate::ui_theme::error(ui),
                    ),
                    None => ("Non vérifié".to_owned(), ui.visuals().weak_text_color()),
                };
                if compact {
                    let mark = match available {
                        Some(true) => "✓",
                        Some(false) => "!",
                        None => "?",
                    };
                    ui.label(
                        egui::RichText::new(format!("{label} {mark}"))
                            .size(11.0)
                            .color(color),
                    );
                } else {
                    ui.label(egui::RichText::new(format!("● {label} · {status}")).color(color));
                }
            }
            if self.agent_scripts.diagnostics_loading {
                ui.spinner();
            }
            if !compact {
                ui.add_space(ui.available_width().max(0.0));
            }
            if let Some(scheduler) = &self.agent_scripts.scheduler {
                let active = scheduler.get("active").and_then(Value::as_array);
                let lock_names = active
                    .into_iter()
                    .flatten()
                    .flat_map(|entry| {
                        entry
                            .pointer("/resources/locks")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                    })
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<BTreeSet<_>>();
                ui.weak(if compact {
                    format!(
                        "Verrous · {}",
                        if lock_names.is_empty() {
                            "aucun".to_owned()
                        } else {
                            lock_names.into_iter().collect::<Vec<_>>().join(" · ")
                        }
                    )
                } else if lock_names.is_empty() {
                    "Scheduler · aucun verrou actif".to_owned()
                } else {
                    format!(
                        "Verrous actifs · {}",
                        lock_names.into_iter().collect::<Vec<_>>().join(" · ")
                    )
                });
                let available = scheduler
                    .get("availableMemoryMiB")
                    .and_then(Value::as_u64)
                    .unwrap_or_default() as f32;
                let total = scheduler
                    .pointer("/limits/totalMemoryMiB")
                    .and_then(Value::as_u64)
                    .unwrap_or_default() as f32;
                if total > 0.0 {
                    ui.add(
                        egui::ProgressBar::new((1.0 - available / total).clamp(0.0, 1.0))
                            .desired_width(if compact { 95.0 } else { 150.0 })
                            .text(if compact {
                                format!(
                                    "RAM {:.1}/{:.1} Gio",
                                    (total - available).max(0.0) / 1024.0,
                                    total / 1024.0
                                )
                            } else {
                                format!(
                                    "RAM · {:.1} / {:.1} Gio",
                                    (total - available).max(0.0) / 1024.0,
                                    total / 1024.0
                                )
                            }),
                    );
                }
                let cpu_limit = scheduler
                    .pointer("/limits/cpuThreads")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                let cpu_used = active
                    .into_iter()
                    .flatten()
                    .map(|entry| {
                        entry
                            .pointer("/resources/cpuThreads")
                            .and_then(Value::as_u64)
                            .unwrap_or_default()
                    })
                    .sum::<u64>();
                if cpu_limit > 0 {
                    ui.add(
                        egui::ProgressBar::new(
                            (cpu_used as f32 / cpu_limit as f32).clamp(0.0, 1.0),
                        )
                        .desired_width(if compact { 85.0 } else { 130.0 })
                        .text(if compact {
                            format!("CPU {cpu_used}/{cpu_limit}")
                        } else {
                            format!("CPU · {cpu_used} / {cpu_limit}")
                        }),
                    );
                }
            }
        });
    }
}

fn format_memory(memory_mib: u64) -> String {
    format!("{:.1} Gio", memory_mib as f64 / 1024.0)
}

fn scheduler_cpu_summary(scheduler: Option<&Value>) -> String {
    let Some(scheduler) = scheduler else {
        return "Budget en attente".to_owned();
    };
    let limit = scheduler
        .pointer("/limits/cpuThreads")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    let used = scheduler
        .get("active")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|entry| {
            entry
                .pointer("/resources/cpuThreads")
                .and_then(Value::as_u64)
                .unwrap_or_default()
        })
        .sum::<u64>();
    format!("CPU réservé · {used} / {limit} thread(s)")
}

fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.to_owned()
    } else {
        format!(
            "{}…",
            value
                .chars()
                .take(limit.saturating_sub(1))
                .collect::<String>()
        )
    }
}
