use super::TrackContentApp;
use super::state::{AgentScriptsOrigin, AgentScriptsTab};
use eframe::egui;
use serde_json::Value;
use std::collections::BTreeSet;

impl TrackContentApp {
    pub(super) fn catalog_panel(&mut self, ui: &mut egui::Ui) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(ui.available_height().max(350.0));
            ui.horizontal_wrapped(|ui| {
                ui.strong("Catalogue");
                ui.weak(format!("{} action(s)", self.agent_scripts.catalog.len()));
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.agent_scripts.search)
                    .hint_text("Nom, identifiant, description…")
                    .desired_width(ui.available_width()),
            );
            ui.horizontal_wrapped(|ui| {
                for (filter, label) in [
                    ("all", "Tous"),
                    ("task", "Tâche"),
                    ("workflow", "Workflow"),
                    ("utility", "Utilitaire"),
                    ("template", "Modèle"),
                ] {
                    if ui
                        .selectable_label(self.agent_scripts.type_filter == filter, label)
                        .clicked()
                    {
                        self.agent_scripts.type_filter = if filter == "all" {
                            String::new()
                        } else {
                            filter.to_owned()
                        };
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (filter, label) in [
                    ("all", "Tous les risques"),
                    ("read", "Lecture"),
                    ("write", "Écriture"),
                    ("render", "Rendu"),
                    ("favorites", "★ Favoris"),
                ] {
                    let selected = if filter == "favorites" {
                        self.agent_scripts.risk_filter == filter
                    } else if filter == "all" {
                        self.agent_scripts.risk_filter.is_empty()
                    } else {
                        self.agent_scripts.risk_filter == filter
                    };
                    if ui.selectable_label(selected, label).clicked() {
                        self.agent_scripts.risk_filter = if selected {
                            String::new()
                        } else {
                            filter.to_owned()
                        };
                    }
                }
            });
            let families = self
                .agent_scripts
                .catalog
                .iter()
                .filter_map(|script| script.get("family").and_then(Value::as_str))
                .map(str::to_owned)
                .collect::<BTreeSet<_>>();
            egui::ComboBox::from_id_salt("agent-scripts-family-filter")
                .selected_text(if self.agent_scripts.family_filter.is_empty() {
                    format!("Famille · toutes les {} familles", families.len())
                } else {
                    format!("Famille · {}", self.agent_scripts.family_filter)
                })
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.agent_scripts.family_filter.is_empty(),
                            "Toutes les familles",
                        )
                        .clicked()
                    {
                        self.agent_scripts.family_filter.clear();
                    }
                    for family in families {
                        if ui
                            .selectable_label(self.agent_scripts.family_filter == family, &family)
                            .clicked()
                        {
                            self.agent_scripts.family_filter = family;
                        }
                    }
                });

            let query = self.agent_scripts.search.trim().to_lowercase();
            let scripts = self
                .agent_scripts
                .catalog
                .iter()
                .filter(|script| {
                    let family = script
                        .get("family")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let script_type = script
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let risk = script
                        .get("risk")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let id = script.get("id").and_then(Value::as_str).unwrap_or_default();
                    let text_matches = query.is_empty()
                        || ["id", "name", "family", "description"]
                            .iter()
                            .filter_map(|key| script.get(*key).and_then(Value::as_str))
                            .any(|value| value.to_lowercase().contains(&query));
                    let type_matches = self.agent_scripts.type_filter.is_empty()
                        || script_type == self.agent_scripts.type_filter;
                    let risk_matches = match self.agent_scripts.risk_filter.as_str() {
                        "favorites" => self.agent_scripts.favorites.contains(id),
                        "" => true,
                        filter => risk == filter,
                    };
                    text_matches
                        && type_matches
                        && risk_matches
                        && (self.agent_scripts.family_filter.is_empty()
                            || family == self.agent_scripts.family_filter)
                })
                .cloned()
                .collect::<Vec<_>>();
            ui.small(format!("{} résultat(s)", scripts.len()));
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("agent-scripts-catalog-list")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for script in scripts {
                        let id = script
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();
                        let name = script
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(&id)
                            .to_owned();
                        let family = script
                            .get("family")
                            .and_then(Value::as_str)
                            .unwrap_or("Autre")
                            .to_owned();
                        let risk = script
                            .get("risk")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnu")
                            .to_owned();
                        let selected = self.agent_scripts.selected_script_id == id;
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    selected,
                                    format!(
                                        "{}  {name}",
                                        if self.agent_scripts.favorites.contains(&id) {
                                            "★"
                                        } else {
                                            "☆"
                                        }
                                    ),
                                )
                                .clicked()
                            {
                                self.select_agent_script(&id);
                            }
                            if ui
                                .small_button(if self.agent_scripts.favorites.contains(&id) {
                                    "★"
                                } else {
                                    "☆"
                                })
                                .clicked()
                            {
                                if !self.agent_scripts.favorites.remove(&id) {
                                    self.agent_scripts.favorites.insert(id.clone());
                                }
                            }
                        });
                        ui.indent(("agent-scripts-row", &id), |ui| {
                            ui.small(format!("{family} · risque {risk}"));
                            ui.weak(&id);
                        });
                        ui.separator();
                    }
                    if self.agent_scripts.catalog_loading
                        && scripts_is_empty(&self.agent_scripts.catalog)
                    {
                        ui.spinner();
                    } else if self.agent_scripts.catalog.is_empty() {
                        ui.weak("Le registre n’a retourné aucune action activée.");
                    }
                });
        });
    }

    fn select_agent_script(&mut self, script_id: &str) {
        if self.agent_scripts.selected_script_id == script_id {
            self.agent_scripts.tab = AgentScriptsTab::Inspecteur;
            return;
        }
        self.agent_scripts.save_selected_inputs();
        self.agent_scripts.selected_script_id = script_id.to_owned();
        self.agent_scripts.inputs = self
            .agent_scripts
            .inputs_by_script
            .get(script_id)
            .cloned()
            .unwrap_or_default();
        self.agent_scripts.clear_plan();
        self.agent_scripts.run = None;
        self.agent_scripts.selected_run_id.clear();
        self.agent_scripts.tab = AgentScriptsTab::Inspecteur;
        if !script_id.starts_with("vectorize.") && !script_id.starts_with("opentoonz.") {
            self.agent_scripts.origin = AgentScriptsOrigin::General;
        }
    }
}

fn scripts_is_empty(scripts: &[Value]) -> bool {
    scripts.is_empty()
}
