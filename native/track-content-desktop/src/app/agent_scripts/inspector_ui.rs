use super::TrackContentApp;
use super::state::AgentScriptsOrigin;
use eframe::egui;
use serde_json::Value;

impl TrackContentApp {
    pub(super) fn inspector_panel(&mut self, ui: &mut egui::Ui, compact: bool) {
        let selected = self
            .agent_scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str)
                    == Some(self.agent_scripts.selected_script_id.as_str())
            })
            .cloned();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(ui.available_height().max(440.0));
            let Some(script) = selected else {
                ui.heading("Aucune action sélectionnée");
                ui.weak("Choisis une action dans le catalogue pour afficher son inspecteur.");
                return;
            };
            let script_id = script
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let name = script
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&script_id)
                .to_owned();
            let family = script
                .get("family")
                .and_then(Value::as_str)
                .unwrap_or("Autre")
                .to_owned();
            let description = script
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("Aucune description fournie par le registre.")
                .to_owned();
            let risk = script
                .get("risk")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned();
            let duration = script
                .get("estimatedDurationSeconds")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            let inputs = script
                .get("inputs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let outputs = script
                .get("outputs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let is_template = script.get("type").and_then(Value::as_str) == Some("template");
            ui.horizontal_wrapped(|ui| {
                ui.small(format!(
                    "{} · {} · {script_id}",
                    script
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or("ACTION")
                        .to_uppercase(),
                    family
                ));
                ui.weak(format!(
                    "Projet · {}",
                    self.current_agent_script_project_id()
                ));
                ui.add_space(ui.available_width().max(0.0));
                ui.colored_label(risk_color(ui, &risk), risk.to_uppercase());
            });
            ui.heading(&name);
            ui.label(&description);
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!(
                    "Rôle · {}",
                    script
                        .get("agentRole")
                        .and_then(Value::as_str)
                        .unwrap_or("agent")
                ));
                ui.weak(format!("Durée · {} s", duration));
                if let Some(resources) = script.get("resources") {
                    ui.weak(format!(
                        "Ressources · {} Mio · {} thread(s)",
                        resources
                            .get("memoryMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or_default(),
                        resources
                            .get("cpuThreads")
                            .and_then(Value::as_u64)
                            .unwrap_or(1)
                    ));
                    let locks = resources
                        .get("locks")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>();
                    if !locks.is_empty() {
                        ui.weak(format!("Verrous · {}", locks.join(" · ")));
                    }
                }
            });
            if let Some(error) = script
                .get("executionDisabledReason")
                .and_then(Value::as_str)
            {
                ui.colored_label(crate::ui_theme::warning(ui), error);
            }
            ui.separator();
            ui.strong("Paramètres d’entrée");
            let mut missing = Vec::new();
            let mut invalid_numbers = Vec::new();
            if inputs.is_empty() {
                ui.weak("Aucun paramètre à renseigner.");
            }
            for definition in inputs {
                let id = definition
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                if id.is_empty() {
                    continue;
                }
                let label = definition
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or(&id)
                    .to_owned();
                let required = definition
                    .get("required")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let hidden = definition
                    .get("hidden")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let input_type = definition
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("text")
                    .to_owned();
                let placeholder = definition
                    .get("placeholder")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let locked_value = if id == "projectId" {
                    Some(self.current_agent_script_project_id().to_owned())
                } else if id == "draftId"
                    && matches!(
                        script_id.as_str(),
                        "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
                    )
                {
                    Some(self.shell.draft_id.clone())
                } else if id == "requestPath"
                    && matches!(
                        script_id.as_str(),
                        "video.motion-template-preflight" | "video.motion-template-render"
                    )
                {
                    self.workspaces
                        .motion_template_workspace
                        .request_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                } else {
                    None
                };
                let initial = locked_value.clone().unwrap_or_default();
                self.agent_scripts
                    .inputs
                    .entry(id.clone())
                    .or_insert(initial);
                if hidden {
                    if let Some(value) = locked_value {
                        let changed = self.agent_scripts.inputs.get(&id) != Some(&value);
                        self.agent_scripts.inputs.insert(id.clone(), value.clone());
                        if changed {
                            self.agent_scripts.clear_plan();
                        }
                    }
                    let value = self
                        .agent_scripts
                        .inputs
                        .get(&id)
                        .cloned()
                        .unwrap_or_default();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} · lié par Desktop", label));
                        if value.trim().is_empty() {
                            ui.weak("Aucune valeur de projet active.");
                        } else {
                            ui.monospace(value);
                        }
                    });
                    if required
                        && self
                            .agent_scripts
                            .inputs
                            .get(&id)
                            .is_none_or(|value| value.trim().is_empty())
                    {
                        missing.push(label);
                    }
                    continue;
                }
                let before = self
                    .agent_scripts
                    .inputs
                    .get(&id)
                    .cloned()
                    .unwrap_or_default();
                let mut value = before.clone();
                ui.push_id(("agent-scripts-input", &script_id, &id), |ui| {
                    ui.label(format!("{}{}", label, if required { " *" } else { "" }));
                    if let Some(locked) = locked_value.as_ref() {
                        ui.monospace(if id == "draftId" && locked.is_empty() {
                            "Aucune liaison CapCut"
                        } else {
                            locked
                        });
                        ui.weak(if id == "draftId" {
                            "Valeur liée au draftId CapCut du projet actif."
                        } else {
                            "Valeur liée à la demande native active."
                        });
                    } else if let Some(choices) =
                        definition.get("choices").and_then(Value::as_array)
                    {
                        egui::ComboBox::from_id_salt(("agent-scripts-choice", &script_id, &id))
                            .selected_text(if value.is_empty() {
                                "Choisir une valeur…"
                            } else {
                                &value
                            })
                            .show_ui(ui, |ui| {
                                for choice in choices.iter().filter_map(Value::as_str) {
                                    ui.selectable_value(&mut value, choice.to_owned(), choice);
                                }
                            });
                    } else if input_type == "number" {
                        let minimum = definition.get("minimum").and_then(Value::as_f64);
                        let step = definition.get("step").and_then(Value::as_f64).unwrap_or(
                            if definition.get("integer").and_then(Value::as_bool) == Some(true) {
                                1.0
                            } else {
                                0.1
                            },
                        );
                        let mut number = value
                            .parse::<f64>()
                            .unwrap_or_else(|_| minimum.unwrap_or(0.0));
                        if ui
                            .add(egui::DragValue::new(&mut number).speed(step))
                            .changed()
                        {
                            value = number.to_string();
                        }
                        if value.is_empty() && !placeholder.is_empty() {
                            ui.weak(format!("Valeur suggérée · {placeholder}"));
                        }
                    } else if input_type == "textarea" || input_type == "multiline" {
                        ui.add(
                            egui::TextEdit::multiline(&mut value)
                                .hint_text(&placeholder)
                                .desired_rows(3)
                                .desired_width(ui.available_width()),
                        );
                    } else {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut value)
                                    .hint_text(&placeholder)
                                    .desired_width((ui.available_width() - 96.0).max(120.0)),
                            );
                            if is_path_input(&id, &input_type)
                                && ui
                                    .button(
                                        if input_type == "directory" || input_type == "folder" {
                                            "Parcourir…"
                                        } else {
                                            "Parcourir…"
                                        },
                                    )
                                    .clicked()
                            {
                                self.begin_agent_scripts_file_picker(
                                    id.clone(),
                                    input_type == "directory" || input_type == "folder",
                                    ui.ctx(),
                                );
                            }
                        });
                    }
                    if let Some(minimum) = definition.get("minimum") {
                        ui.small(format!("Minimum · {minimum}"));
                    }
                    if let Some(maximum) = definition.get("maximum") {
                        ui.small(format!("Maximum · {maximum}"));
                    }
                });
                if let Some(locked) = locked_value {
                    value = locked;
                }
                if value != before {
                    self.agent_scripts.inputs.insert(id.clone(), value.clone());
                    self.agent_scripts.clear_plan();
                    self.agent_scripts.origin = match self.agent_scripts.origin {
                        AgentScriptsOrigin::Vectorize if script_id.starts_with("vectorize.") => {
                            AgentScriptsOrigin::Vectorize
                        }
                        AgentScriptsOrigin::OpenToonz if script_id.starts_with("opentoonz.") => {
                            AgentScriptsOrigin::OpenToonz
                        }
                        _ => AgentScriptsOrigin::General,
                    };
                }
                if input_type == "number" && !value.trim().is_empty() {
                    let parsed = value
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|number| number.is_finite());
                    let minimum = definition.get("minimum").and_then(Value::as_f64);
                    let maximum = definition.get("maximum").and_then(Value::as_f64);
                    let integer_required =
                        definition.get("integer").and_then(Value::as_bool) == Some(true);
                    let number_invalid = parsed.is_none_or(|number| {
                        minimum.is_some_and(|minimum| number < minimum)
                            || maximum.is_some_and(|maximum| number > maximum)
                            || (integer_required && number.fract().abs() > f64::EPSILON)
                    });
                    if number_invalid {
                        let range = match (minimum, maximum) {
                            (Some(minimum), Some(maximum)) => {
                                format!("entre {minimum} et {maximum}")
                            }
                            (Some(minimum), None) => format!("au moins {minimum}"),
                            (None, Some(maximum)) => format!("au plus {maximum}"),
                            (None, None) => "un nombre valide".to_owned(),
                        };
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            if integer_required {
                                format!("{label} doit être un entier {range}.")
                            } else {
                                format!("{label} doit être {range}.")
                            },
                        );
                        invalid_numbers.push(label.clone());
                    }
                }
                if required && value.trim().is_empty() {
                    missing.push(label);
                }
            }

            ui.separator();
            if !outputs.is_empty() {
                if compact {
                    ui.collapsing(format!("Sorties déclarées · {}", outputs.len()), |ui| {
                        for output in outputs.iter().filter_map(Value::as_str) {
                            ui.label(format!("•  {output}"));
                        }
                    });
                } else {
                    ui.strong("Sorties déclarées");
                    for output in outputs.iter().filter_map(Value::as_str) {
                        ui.label(format!("•  {output}"));
                    }
                    ui.separator();
                }
            }
            if !missing.is_empty() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    format!("À renseigner · {}", missing.join(" · ")),
                );
            }
            if !invalid_numbers.is_empty() {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    format!(
                        "Valeurs numériques invalides · {}",
                        invalid_numbers.join(" · ")
                    ),
                );
            }
            let plan_matches = self.agent_scripts_plan_matches_selection();
            let can_preflight = !missing.is_empty()
                || !invalid_numbers.is_empty()
                || self.agent_scripts.plan_pending;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !can_preflight,
                        egui::Button::new(if self.agent_scripts.plan.is_some() {
                            "Refaire le précontrôle"
                        } else {
                            "Précontrôler le plan"
                        }),
                    )
                    .clicked()
                {
                    self.start_agent_scripts_plan();
                }
                if self.agent_scripts.plan_pending {
                    ui.spinner();
                    ui.weak("Précontrôle en cours…");
                }
            });
            if let Some(plan) = self.agent_scripts.plan.clone() {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Plan résolu");
                    ui.weak(if plan_matches {
                        "Paramètres et projet concordent"
                    } else {
                        "Plan à refaire"
                    });
                    if plan.get("requires_human_approval").and_then(Value::as_bool) == Some(true) {
                        ui.colored_label(
                            crate::ui_theme::warning(ui),
                            "Approbation humaine requise",
                        );
                    } else {
                        ui.colored_label(
                            crate::ui_theme::success(ui),
                            "Lecture ou simulation directe",
                        );
                    }
                });
                if let Some(commands) = plan.get("resolved_commands") {
                    let mut command_text = serde_json::to_string_pretty(commands)
                        .unwrap_or_else(|_| commands.to_string());
                    if compact {
                        let preview = commands
                            .as_array()
                            .map(|commands| {
                                commands
                                    .iter()
                                    .map(|command| {
                                        let executable = command
                                            .get("executable")
                                            .and_then(Value::as_str)
                                            .unwrap_or("commande");
                                        let args = command
                                            .get("args")
                                            .and_then(Value::as_array)
                                            .into_iter()
                                            .flatten()
                                            .map(|value| {
                                                value
                                                    .as_str()
                                                    .map(str::to_owned)
                                                    .unwrap_or_else(|| value.to_string())
                                            })
                                            .collect::<Vec<_>>()
                                            .join(" ");
                                        format!("{executable} {args}").trim().to_owned()
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            })
                            .unwrap_or_else(|| commands.to_string());
                        ui.small(format!("Commande · {preview}"));
                        ui.collapsing("Commande exacte", |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut command_text)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_rows(4)
                                    .desired_width(ui.available_width())
                                    .interactive(false),
                            );
                        });
                    } else {
                        ui.add(
                            egui::TextEdit::multiline(&mut command_text)
                                .font(egui::TextStyle::Monospace)
                                .desired_rows(5)
                                .desired_width(ui.available_width())
                                .interactive(false),
                        );
                    }
                }
                let requires_approval = plan
                    .get("requires_human_approval")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if compact && requires_approval {
                    ui.checkbox(
                        &mut self.agent_scripts.write_confirmed,
                        "J’autorise cette écriture ou ce rendu",
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                plan_matches
                                    && self.agent_scripts.write_confirmed
                                    && !self.agent_scripts.run_pending
                                    && !self.agent_scripts.approval_pending,
                                egui::Button::new("Confirmer et exécuter"),
                            )
                            .clicked()
                        {
                            self.start_agent_scripts_run(false);
                        }
                        if ui
                            .add_enabled(
                                plan_matches
                                    && !self.agent_scripts.run_pending
                                    && !self.agent_scripts.approval_pending,
                                egui::Button::new("Simuler (Dry-run)"),
                            )
                            .clicked()
                        {
                            self.start_agent_scripts_run(true);
                        }
                        if self.agent_scripts.approval_pending || self.agent_scripts.run_pending {
                            ui.spinner();
                        }
                    });
                    ui.small(
                        "Exécution réelle confirmée une fois; le dry-run ne lance aucune commande.",
                    );
                }
                if let Some(resolved_inputs) = plan.get("resolved_inputs") {
                    ui.collapsing("Paramètres exacts transmis au précontrôle", |ui| {
                        let mut text = serde_json::to_string_pretty(resolved_inputs)
                            .unwrap_or_else(|_| resolved_inputs.to_string());
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .font(egui::TextStyle::Monospace)
                                .desired_rows(3)
                                .desired_width(ui.available_width())
                                .interactive(false),
                        );
                    });
                }
                if let Some(checks) = plan
                    .get("checks")
                    .and_then(Value::as_array)
                    .filter(|checks| !checks.is_empty())
                {
                    ui.collapsing(format!("Contrôles · {}", checks.len()), |ui| {
                        for check in checks {
                            let status = check
                                .get("status")
                                .and_then(Value::as_str)
                                .unwrap_or("inconnu");
                            ui.horizontal_wrapped(|ui| {
                                ui.colored_label(
                                    risk_color(
                                        ui,
                                        if matches!(status, "passed" | "ok" | "ready") {
                                            "read"
                                        } else {
                                            "write"
                                        },
                                    ),
                                    status,
                                );
                                ui.label(
                                    check
                                        .get("label")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Contrôle"),
                                );
                                if let Some(detail) = check
                                    .get("detail")
                                    .or_else(|| check.get("message"))
                                    .and_then(Value::as_str)
                                {
                                    ui.weak(detail);
                                }
                            });
                        }
                    });
                }
                if let Some(actions) = plan
                    .get("actions")
                    .and_then(Value::as_array)
                    .filter(|actions| !actions.is_empty())
                {
                    ui.collapsing("Actions prévues", |ui| {
                        for action in actions {
                            ui.label(
                                action
                                    .get("label")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Action"),
                            );
                            if let Some(detail) = action.get("detail").and_then(Value::as_str) {
                                ui.weak(detail);
                            }
                        }
                    });
                }
                if requires_approval {
                    if !compact {
                        ui.checkbox(
                            &mut self.agent_scripts.write_confirmed,
                            "J’autorise cette écriture ou ce rendu dans Track Content Desktop",
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    plan_matches
                                        && self.agent_scripts.write_confirmed
                                        && !self.agent_scripts.run_pending
                                        && !self.agent_scripts.approval_pending,
                                    egui::Button::new("Confirmer et exécuter"),
                                )
                                .clicked()
                            {
                                self.start_agent_scripts_run(false);
                            }
                            if ui
                                .add_enabled(
                                    plan_matches
                                        && !self.agent_scripts.run_pending
                                        && !self.agent_scripts.approval_pending,
                                    egui::Button::new("Simuler (Dry-run)"),
                                )
                                .clicked()
                            {
                                self.start_agent_scripts_run(true);
                            }
                            if self.agent_scripts.approval_pending || self.agent_scripts.run_pending
                            {
                                ui.spinner();
                            }
                        });
                        ui.small("L’exécution réelle exige cette confirmation ponctuelle. Le dry-run journalise un run sans lancer la commande.");
                    }
                } else if is_template {
                    ui.small("Ce modèle est un plan consultatif; ses étapes ne seront jamais lancées automatiquement.");
                    if ui
                        .add_enabled(
                            plan_matches && !self.agent_scripts.run_pending,
                            egui::Button::new("Simuler le plan (Dry-run)"),
                        )
                        .clicked()
                    {
                        self.start_agent_scripts_run(true);
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                plan_matches && !self.agent_scripts.run_pending,
                                egui::Button::new("Exécuter cette action"),
                            )
                            .clicked()
                        {
                            self.start_agent_scripts_run(false);
                        }
                        if ui
                            .add_enabled(
                                plan_matches && !self.agent_scripts.run_pending,
                                egui::Button::new("Simuler (Dry-run)"),
                            )
                            .clicked()
                        {
                            self.start_agent_scripts_run(true);
                        }
                        if self.agent_scripts.run_pending {
                            ui.spinner();
                        }
                    });
                }
            }
        });
    }
}

fn risk_color(ui: &egui::Ui, risk: &str) -> egui::Color32 {
    match risk {
        "read" => crate::ui_theme::success(ui),
        "write" => crate::ui_theme::warning(ui),
        "render" => crate::ui_theme::accent(ui),
        _ => ui.visuals().weak_text_color(),
    }
}

fn is_path_input(id: &str, input_type: &str) -> bool {
    let normalized = id.to_ascii_lowercase();
    matches!(input_type, "file" | "path" | "directory" | "folder")
        || normalized.ends_with("path")
        || normalized.ends_with("folder")
        || normalized.ends_with("directory")
}
