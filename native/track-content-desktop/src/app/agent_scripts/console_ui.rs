use super::TrackContentApp;
use super::state::AgentScriptsOrigin;
use eframe::egui;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

impl TrackContentApp {
    pub(super) fn console_panel(&mut self, ui: &mut egui::Ui) {
        self.poll_agent_script_artifact_open(ui.ctx());
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(ui.available_height().max(440.0));
            let Some(run) = self.agent_scripts.run.clone() else {
                ui.heading("Console Live");
                ui.weak(
                    "Choisis un run dans l’historique ou démarre une action depuis l’inspecteur.",
                );
                return;
            };
            let script_id = run
                .get("scriptId")
                .and_then(Value::as_str)
                .unwrap_or("action inconnue");
            let run_id = run
                .get("runId")
                .and_then(Value::as_str)
                .unwrap_or("identifiant indisponible");
            let status = run
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("inconnu");
            let project_id = run
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or("desktop-global");
            ui.horizontal_wrapped(|ui| {
                ui.heading(script_id);
                ui.colored_label(status_color(ui, status), status);
                ui.weak(format!("{run_id} · {project_id}"));
                if run.get("dryRun").and_then(Value::as_bool) == Some(true) {
                    ui.weak("DRY-RUN · SIMULATION");
                }
                if ui.small_button("Actualiser").clicked() {
                    self.refresh_agent_scripts_selected_run();
                }
                if ui.small_button("Relancer · précontrôler").clicked() {
                    self.agent_scripts.save_selected_inputs();
                    self.agent_scripts.selected_script_id = script_id.to_owned();
                    self.agent_scripts.inputs = run.get("inputs")
                        .and_then(Value::as_object)
                        .map(|inputs| inputs.iter().map(|(key, value)| {
                            (key.clone(), value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string()))
                        }).collect())
                        .unwrap_or_default();
                    let inputs = self.agent_scripts.inputs.clone();
                    self.agent_scripts.inputs_by_script.insert(script_id.to_owned(), inputs);
                    self.agent_scripts.clear_plan();
                    self.agent_scripts.run = None;
                    self.agent_scripts.selected_run_id.clear();
                    self.agent_scripts.tab = super::state::AgentScriptsTab::Inspecteur;
                    self.agent_scripts.origin = AgentScriptsOrigin::General;
                    self.agent_scripts.notice = Some("Run précédent chargé dans l’inspecteur. Refais le précontrôle avant de lancer.".to_owned());
                }
                if matches!(status, "queued" | "running") && ui.small_button("Annuler").clicked() {
                    self.cancel_agent_scripts_run();
                }
            });
            let duration = run_duration_label(&run);
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Durée · {duration}"));
                for (label, key) in [
                    ("Créé", "createdAt"),
                    ("Démarré", "startedAt"),
                    ("Terminé", "completedAt"),
                ] {
                    if let Some(value) = run.get(key).and_then(Value::as_str) {
                        ui.weak(format!("{label} · {}", truncate(value, 24)));
                    }
                }
            });
            if let Some(error) = run.get("error").and_then(Value::as_str) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(approval) = run.get("humanApproval") {
                ui.small(format!(
                    "Approbation · {} · {}",
                    approval
                        .get("approvedBy")
                        .and_then(Value::as_str)
                        .unwrap_or("utilisateur Desktop"),
                    approval
                        .get("approvedAt")
                        .and_then(Value::as_str)
                        .unwrap_or("heure inconnue")
                ));
            }
            if let Some(resources) = run.get("resources") {
                ui.small(format!(
                    "Ressources · {} Mio · {} thread(s) · verrous {}",
                    resources
                        .get("memoryMiB")
                        .and_then(Value::as_u64)
                        .unwrap_or_default(),
                    resources
                        .get("cpuThreads")
                        .and_then(Value::as_u64)
                        .unwrap_or_default(),
                    resources
                        .get("locks")
                        .and_then(Value::as_array)
                        .map(|locks| locks
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" · "))
                        .filter(|locks| !locks.is_empty())
                        .unwrap_or_else(|| "aucun".to_owned())
                ));
            }

            if let Some(steps) = run
                .get("steps")
                .and_then(Value::as_array)
                .filter(|steps| !steps.is_empty())
            {
                ui.collapsing(format!("Étapes du workflow · {}", steps.len()), |ui| {
                    for step in steps {
                        let label = step
                            .get("label")
                            .and_then(Value::as_str)
                            .or_else(|| step.get("stepId").and_then(Value::as_str))
                            .unwrap_or("Étape");
                        let step_status = step
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnue");
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(status_color(ui, step_status), step_status);
                            ui.label(label);
                            if let Some(error) = step.get("error").and_then(Value::as_str) {
                                ui.colored_label(crate::ui_theme::error(ui), error);
                            }
                        });
                    }
                });
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong("Journal de cette exécution");
                ui.checkbox(
                    &mut self.agent_scripts.auto_scroll,
                    "Suivre les nouvelles lignes",
                );
            });
            let logs = run
                .get("logs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if run.get("logsTruncated").and_then(Value::as_bool) == Some(true) {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    format!(
                        "Journal tronqué par le moteur · {} ligne(s) et {} caractère(s) omis.",
                        run.get("droppedLogLines")
                            .and_then(Value::as_u64)
                            .unwrap_or_default(),
                        run.get("droppedLogCharacters")
                            .and_then(Value::as_u64)
                            .unwrap_or_default()
                    ),
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Flux");
                for (stream, label) in [
                    ("all", "Tous"),
                    ("stdout", "stdout"),
                    ("stderr", "stderr"),
                    ("system", "system"),
                ] {
                    if ui
                        .selectable_label(self.agent_scripts.log_stream_filter == stream, label)
                        .clicked()
                    {
                        self.agent_scripts.log_stream_filter = stream.to_owned();
                    }
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.agent_scripts.log_search)
                        .hint_text("Filtrer le journal…")
                        .desired_width(180.0),
                );
                if ui.small_button("Copier tout").clicked() {
                    ui.ctx().copy_text(format_logs(&logs, None));
                }
                if ui.small_button("Copier erreurs").clicked() {
                    ui.ctx().copy_text(format_errors(&run, &logs));
                }
            });
            let query = self.agent_scripts.log_search.trim().to_lowercase();
            let stream_filter = self.agent_scripts.log_stream_filter.clone();
            let visible_logs = logs
                .iter()
                .filter(|entry| {
                    let stream = entry
                        .get("stream")
                        .and_then(Value::as_str)
                        .unwrap_or("system");
                    let message = entry
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    (stream_filter == "all" || stream == stream_filter)
                        && (query.is_empty() || message.to_lowercase().contains(&query))
                })
                .collect::<Vec<_>>();
            egui::ScrollArea::vertical()
                .id_salt("agent-scripts-live-logs")
                .max_height((ui.available_height() * 0.48).clamp(160.0, 360.0))
                .stick_to_bottom(self.agent_scripts.auto_scroll)
                .show(ui, |ui| {
                    for (index, entry) in visible_logs.iter().rev().take(500).rev().enumerate() {
                        let timestamp =
                            entry.get("timestamp").and_then(Value::as_str).unwrap_or("");
                        let stream = entry
                            .get("stream")
                            .and_then(Value::as_str)
                            .unwrap_or("system");
                        let message = entry.get("message").and_then(Value::as_str).unwrap_or("");
                        ui.push_id(("agent-scripts-log", index), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(timestamp);
                                ui.colored_label(stream_color(ui, stream), stream);
                                ui.monospace(message);
                                if !message.is_empty() && ui.small_button("Copier").clicked() {
                                    ui.ctx().copy_text(message.to_owned());
                                }
                            });
                        });
                        ui.separator();
                    }
                    if visible_logs.is_empty() {
                        ui.weak(if logs.is_empty() {
                            "Le moteur n’a pas encore fourni de lignes de journal."
                        } else {
                            "Aucune ligne ne correspond aux filtres."
                        });
                    }
                    if visible_logs.len() > 500 {
                        ui.weak(format!(
                            "{} lignes correspondent; seules les 500 plus récentes sont affichées.",
                            visible_logs.len()
                        ));
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong("Sorties et artefacts");
                if let Some(message) = &self.agent_scripts.artifact_open_status {
                    ui.weak(message);
                }
            });
            let outputs = run.get("outputs");
            let mut artifact_paths = Vec::new();
            if let Some(outputs) = outputs {
                collect_artifact_paths(outputs, &mut artifact_paths);
            }
            for entry in &logs {
                if entry.get("stream").and_then(Value::as_str) == Some("stdout") {
                    if let Some(message) = entry.get("message").and_then(Value::as_str) {
                        if let Ok(receipt) = serde_json::from_str::<Value>(message) {
                            collect_artifact_paths(&receipt, &mut artifact_paths);
                        }
                    }
                }
            }
            artifact_paths.sort();
            artifact_paths.dedup();
            if let Some(outputs) = outputs {
                let mut output_text =
                    serde_json::to_string_pretty(outputs).unwrap_or_else(|_| outputs.to_string());
                ui.add(
                    egui::TextEdit::multiline(&mut output_text)
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(5)
                        .desired_width(ui.available_width())
                        .interactive(false),
                );
            }
            if artifact_paths.is_empty() {
                ui.weak(
                    "Aucun chemin local exploitable n’a été trouvé dans les sorties de ce run.",
                );
            }
            for path in artifact_paths {
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(path.display().to_string());
                    let exists = path.exists();
                    if ui
                        .add_enabled(
                            exists && self.agent_scripts.artifact_open_rx.is_none(),
                            egui::Button::new("Ouvrir"),
                        )
                        .clicked()
                    {
                        self.start_agent_script_artifact_action(path.clone(), false, ui.ctx());
                    }
                    if ui
                        .add_enabled(
                            exists && self.agent_scripts.artifact_open_rx.is_none(),
                            egui::Button::new("Afficher dans le dossier"),
                        )
                        .clicked()
                    {
                        self.start_agent_script_artifact_action(path.clone(), true, ui.ctx());
                    }
                    if !exists {
                        ui.weak("introuvable");
                    }
                });
            }
            if script_id.starts_with("vectorize.")
                && self.agent_scripts.origin == AgentScriptsOrigin::Vectorize
            {
                self.render_vectorize_status(ui);
            }
            if script_id.starts_with("hyperframes.") {
                self.render_hyperframes_status(ui);
            }
        });
    }

    fn start_agent_script_artifact_action(
        &mut self,
        path: PathBuf,
        reveal: bool,
        ctx: &egui::Context,
    ) {
        if self.agent_scripts.artifact_open_rx.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let worker_ctx = ctx.clone();
        let worker_path = path.clone();
        match std::thread::Builder::new()
            .name("agent-script-artifact-open".to_owned())
            .spawn(move || {
                let result = launch_artifact_path(worker_path, reveal);
                let _ = sender.send(result);
                worker_ctx.request_repaint();
            }) {
            Ok(_) => {
                self.agent_scripts.artifact_open_rx = Some(receiver);
                self.agent_scripts.artifact_open_status =
                    Some(format!("Ouverture en cours · {}", path.display()));
            }
            Err(error) => {
                self.agent_scripts.artifact_open_status =
                    Some(format!("Impossible de démarrer l’ouverture : {error}"));
            }
        }
    }

    fn poll_agent_script_artifact_open(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.agent_scripts.artifact_open_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(())) => {
                self.agent_scripts.artifact_open_status =
                    Some("Ouverture transmise au système.".to_owned())
            }
            Ok(Err(error)) => {
                self.agent_scripts.artifact_open_status =
                    Some(format!("Impossible d’ouvrir cet artefact : {error}"))
            }
            Err(TryRecvError::Empty) => {
                self.agent_scripts.artifact_open_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                self.agent_scripts.artifact_open_status =
                    Some("Le worker d’ouverture s’est interrompu.".to_owned());
            }
        }
    }
}

fn run_duration_label(run: &Value) -> String {
    if let Some(milliseconds) = run.get("durationMs").and_then(Value::as_i64) {
        return format_duration(milliseconds.max(0) as u64);
    }
    let Some(started) = run
        .get("startedAt")
        .and_then(Value::as_str)
        .or_else(|| run.get("createdAt").and_then(Value::as_str))
    else {
        return "inconnue".to_owned();
    };
    let Some(started) = parse_timestamp(started) else {
        return "inconnue".to_owned();
    };
    let end = run
        .get("completedAt")
        .and_then(Value::as_str)
        .and_then(parse_timestamp)
        .unwrap_or_else(time::OffsetDateTime::now_utc);
    let seconds = (end - started).whole_seconds().max(0) as u64;
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {:02} s", seconds / 60, seconds % 60)
    }
}

fn parse_timestamp(value: &str) -> Option<time::OffsetDateTime> {
    time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339).ok()
}

fn format_duration(milliseconds: u64) -> String {
    let seconds = milliseconds / 1_000;
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {:02} s", seconds / 60, seconds % 60)
    }
}

fn status_color(ui: &egui::Ui, status: &str) -> egui::Color32 {
    match status {
        "completed" => crate::ui_theme::success(ui),
        "failed" | "blocked" | "interrupted" | "blocked_dependency" => crate::ui_theme::error(ui),
        "running" | "queued" => crate::ui_theme::warning(ui),
        _ => ui.visuals().weak_text_color(),
    }
}

fn stream_color(ui: &egui::Ui, stream: &str) -> egui::Color32 {
    match stream {
        "stderr" => crate::ui_theme::error(ui),
        "stdout" => crate::ui_theme::accent(ui),
        _ => ui.visuals().weak_text_color(),
    }
}

fn format_logs(logs: &[Value], stream_filter: Option<&str>) -> String {
    logs.iter()
        .filter(|entry| {
            stream_filter
                .is_none_or(|filter| entry.get("stream").and_then(Value::as_str) == Some(filter))
        })
        .map(|entry| {
            format!(
                "{} [{}] {}",
                entry.get("timestamp").and_then(Value::as_str).unwrap_or(""),
                entry
                    .get("stream")
                    .and_then(Value::as_str)
                    .unwrap_or("system"),
                entry.get("message").and_then(Value::as_str).unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_errors(run: &Value, logs: &[Value]) -> String {
    let mut entries = Vec::new();
    if let Some(error) = run.get("error").and_then(Value::as_str) {
        entries.push(format!("Erreur du run · {error}"));
    }
    let stderr = format_logs(logs, Some("stderr"));
    if !stderr.is_empty() {
        entries.push(stderr);
    }
    entries.join("\n")
}

fn collect_artifact_paths(value: &Value, paths: &mut Vec<PathBuf>) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                if let Some(candidate) = value.as_str() {
                    let looks_like_path = key.to_ascii_lowercase().contains("path")
                        || key.to_ascii_lowercase().contains("file")
                        || Path::new(candidate).is_absolute();
                    if looks_like_path && Path::new(candidate).is_absolute() {
                        paths.push(PathBuf::from(candidate));
                    }
                }
                collect_artifact_paths(value, paths);
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_artifact_paths(value, paths);
            }
        }
        _ => {}
    }
}

fn launch_artifact_path(path: PathBuf, reveal: bool) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        if reveal {
            command.arg("/select,");
        }
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        if reveal {
            command.arg("-R");
        }
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        if reveal {
            command.arg(path.parent().unwrap_or(&path));
            return command
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string());
        }
        command
    };
    command
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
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
