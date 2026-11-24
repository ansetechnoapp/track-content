use super::TrackContentApp;
use super::state::{AgentScriptsOrigin, AgentScriptsScope, AgentScriptsTab};
use eframe::egui;
use serde_json::Value;

impl TrackContentApp {
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui, compact: bool, active_only: bool) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(if compact {
                ui.available_height().max(400.0)
            } else {
                ui.available_height().max(440.0)
            });
            ui.horizontal_wrapped(|ui| {
                ui.strong(if active_only {
                    "Exécutions actives"
                } else {
                    "Historique des exécutions"
                });
                ui.weak(format!("{} run(s)", self.agent_scripts.history.len()));
                if ui.button("Actualiser l’historique").clicked() {
                    self.refresh_agent_scripts_history();
                }
                if self.agent_scripts.history_loading {
                    ui.spinner();
                }
            });
            match self.agent_scripts.scope {
                AgentScriptsScope::ProjetActif => ui.weak(format!(
                    "Projet · {}",
                    self.current_agent_script_project_id()
                )),
                AgentScriptsScope::Bureau => ui.weak("Runs du bureau Desktop global."),
                AgentScriptsScope::TousLesProjets => {
                    ui.weak("Runs persistés du compte Desktop, tous projets confondus.")
                }
            };
            ui.horizontal(|ui| {
                ui.label("Rechercher");
                ui.add(
                    egui::TextEdit::singleline(&mut self.agent_scripts.history_search)
                        .hint_text("Date, action, état, projet ou runId…")
                        .desired_width(ui.available_width()),
                );
            });
            let mut statuses = self
                .agent_scripts
                .history
                .iter()
                .filter_map(|run| run.get("status").and_then(Value::as_str).map(str::to_owned))
                .collect::<std::collections::BTreeSet<_>>();
            egui::ComboBox::from_id_salt(("agent-scripts-history-status", compact, active_only))
                .selected_text(if self.agent_scripts.history_status_filter.is_empty() {
                    "Tous les états".to_owned()
                } else {
                    self.agent_scripts.history_status_filter.clone()
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.agent_scripts.history_status_filter.is_empty(),
                            "Tous les états",
                        )
                        .clicked()
                    {
                        self.agent_scripts.history_status_filter.clear();
                    }
                    for status in std::mem::take(&mut statuses) {
                        if ui
                            .selectable_label(
                                self.agent_scripts.history_status_filter == status,
                                &status,
                            )
                            .clicked()
                        {
                            self.agent_scripts.history_status_filter = status;
                        }
                    }
                });
            let query = self.agent_scripts.history_search.trim().to_lowercase();
            let history = self
                .agent_scripts
                .history
                .iter()
                .filter(|run| {
                    let project_matches = match self.agent_scripts.scope {
                        AgentScriptsScope::ProjetActif => {
                            run.get("projectId").and_then(Value::as_str)
                                == Some(self.current_agent_script_project_id())
                        }
                        AgentScriptsScope::Bureau => {
                            run.get("projectId").and_then(Value::as_str) == Some("desktop-global")
                        }
                        AgentScriptsScope::TousLesProjets => true,
                    };
                    let is_active = run
                        .get("status")
                        .and_then(Value::as_str)
                        .is_some_and(|status| matches!(status, "queued" | "running"));
                    let status_matches = self.agent_scripts.history_status_filter.is_empty()
                        || run.get("status").and_then(Value::as_str)
                            == Some(self.agent_scripts.history_status_filter.as_str());
                    ["createdAt", "status", "scriptId", "runId", "projectId"]
                        .iter()
                        .filter_map(|key| run.get(*key).and_then(Value::as_str))
                        .any(|value| query.is_empty() || value.to_lowercase().contains(&query))
                        && project_matches
                        && status_matches
                        && (!active_only || is_active)
                })
                .cloned()
                .collect::<Vec<_>>();
            egui::ScrollArea::vertical()
                .id_salt(match (compact, active_only) {
                    (true, true) => "agent-scripts-active-compact",
                    (false, true) => "agent-scripts-active-wide",
                    (true, false) => "agent-scripts-history-compact",
                    (false, false) => "agent-scripts-history-wide",
                })
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if history.is_empty() {
                        ui.weak(if self.agent_scripts.history_loading {
                            "Chargement des exécutions…"
                        } else if active_only {
                            "Aucune exécution active dans cette portée."
                        } else {
                            "Aucune exécution persistée dans cette portée."
                        });
                    }
                    for run in history {
                        let run_id = run
                            .get("runId")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        let script_id = run
                            .get("scriptId")
                            .and_then(Value::as_str)
                            .unwrap_or("action inconnue")
                            .to_owned();
                        let status = run
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnu")
                            .to_owned();
                        let date = run
                            .get("createdAt")
                            .and_then(Value::as_str)
                            .unwrap_or("date inconnue")
                            .to_owned();
                        let project = run
                            .get("projectId")
                            .and_then(Value::as_str)
                            .unwrap_or("desktop-global")
                            .to_owned();
                        let selected = self.agent_scripts.selected_run_id == run_id;
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .selectable_label(
                                    selected,
                                    format!("{date} · {status} · {script_id}"),
                                )
                                .clicked()
                            {
                                self.agent_scripts.run = Some(run.clone());
                                self.agent_scripts.selected_run_id = run_id.clone();
                                self.agent_scripts.selected_script_id = script_id.clone();
                                self.agent_scripts.selected_project_id = project.clone();
                                self.agent_scripts.tab = AgentScriptsTab::Console;
                                self.agent_scripts.origin = AgentScriptsOrigin::General;
                                self.refresh_agent_scripts_selected_run();
                            }
                            ui.weak(project);
                        });
                    }
                });
        });
    }
}
