//! HyperFrames rendering progress and result UI.

use super::{
    egui, json, local_desktop_artifact_path, parse_run_timestamp_ms, ArtifactAction,
    ArtifactRecord, Database, Digest, Duration, Instant, OperationRecord, PathBuf, Screen,
    TrackContentApp, Value,
};

impl TrackContentApp {
    pub(super) fn process_hyperframes_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(script_id, "hyperframes.preflight" | "hyperframes.render") {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.hyperframes.registered_run_id == run_id {
            return;
        }
        self.hyperframes.registered_run_id = run_id.to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let registration = (|| -> Result<(Value, Vec<ArtifactRecord>, String, String), String> {
            if project_id.is_empty()
                || !self
                    .project_catalog
                    .projects
                    .iter()
                    .any(|project| project.project_id == project_id)
            {
                return Err(
                    "Le projectId HyperFrames n’existe plus dans la bibliothèque Desktop."
                        .to_owned(),
                );
            }
            if run.pointer("/inputs/projectId").and_then(Value::as_str) != Some(project_id.as_str())
            {
                return Err(
                    "Les entrées du run et son projectId de portée ne correspondent pas."
                        .to_owned(),
                );
            }
            let quality = run
                .pointer("/inputs/quality")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !matches!(quality, "preview" | "final") {
                return Err("La qualité dans le reçu HyperFrames est inconnue.".to_owned());
            }
            let summary = run
                .get("logs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .rev()
                .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                .find_map(|entry| {
                    entry
                        .get("message")
                        .and_then(Value::as_str)
                        .and_then(|line| {
                            line.lines()
                                .rev()
                                .find_map(|line| serde_json::from_str::<Value>(line).ok())
                        })
                });
            let mut artifacts = Vec::new();
            let operation_status;
            let output;
            let failure;
            if script_id == "hyperframes.preflight" {
                let Some(summary) = summary else {
                    if status == "failed" || status == "cancelled" {
                        operation_status = if status == "cancelled" {
                            "cancelled"
                        } else {
                            "failed"
                        };
                        output = json!({ "scriptId": script_id, "status": operation_status, "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])) });
                        failure = run.get("error").and_then(Value::as_str).map(str::to_owned);
                        return Ok((
                            output,
                            artifacts,
                            operation_status.to_owned(),
                            failure.unwrap_or_default(),
                        ));
                    }
                    return Err(
                        "Le précontrôle HyperFrames n’a pas produit son rapport JSON v1."
                            .to_owned(),
                    );
                };
                if summary.get("format").and_then(Value::as_str)
                    != Some("track-content-hyperframes-preflight")
                    || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || summary.get("quality").and_then(Value::as_str) != Some(quality)
                {
                    return Err("Le rapport de précontrôle HyperFrames ne correspond pas au projectId, à la qualité ou au schéma v1.".to_owned());
                }
                let ready = summary
                    .get("ready")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                operation_status = if ready { "completed" } else { "blocked" };
                output = summary;
                failure = if ready {
                    None
                } else {
                    Some(
                        output
                            .get("blockers")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("; "),
                    )
                };
            } else {
                let Some(summary) = summary else {
                    if status == "failed" || status == "cancelled" {
                        operation_status = if status == "cancelled" {
                            "cancelled"
                        } else {
                            "failed"
                        };
                        output = json!({ "scriptId": script_id, "status": operation_status, "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])) });
                        failure = run.get("error").and_then(Value::as_str).map(str::to_owned);
                        return Ok((
                            output,
                            artifacts,
                            operation_status.to_owned(),
                            failure.unwrap_or_default(),
                        ));
                    }
                    return Err("Le rendu HyperFrames n’a pas produit son reçu JSON v1.".to_owned());
                };
                if summary.get("format").and_then(Value::as_str)
                    != Some("track-content-hyperframes-cli-receipt")
                    || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || summary.get("quality").and_then(Value::as_str) != Some(quality)
                    || summary.get("status").and_then(Value::as_str) != Some("completed")
                {
                    return Err("Le reçu HyperFrames ne correspond pas au projet, à la qualité ou au statut terminé.".to_owned());
                }
                let report_path = summary
                    .get("reportPath")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        "Le reçu HyperFrames ne donne pas le rapport Desktop.".to_owned()
                    })?;
                let report_path = local_desktop_artifact_path(report_path)?;
                let report_bytes = std::fs::read(&report_path).map_err(|error| {
                    format!("Impossible de lire le rapport HyperFrames : {error}")
                })?;
                let report_sha = format!("{:x}", sha2::Sha256::digest(&report_bytes));
                if report_sha
                    != summary
                        .get("sha256")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                    || Some(report_bytes.len() as u64)
                        != summary.get("sizeBytes").and_then(Value::as_u64)
                {
                    return Err("L’empreinte ou la taille du rapport HyperFrames ne correspond pas au reçu.".to_owned());
                }
                let report: Value = serde_json::from_slice(&report_bytes).map_err(|error| {
                    format!("Le rapport HyperFrames est un JSON invalide : {error}")
                })?;
                if report.get("format").and_then(Value::as_str)
                    != Some("track-content-hyperframes-render")
                    || report.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || report.get("quality").and_then(Value::as_str) != Some(quality)
                {
                    return Err("Le rapport complet HyperFrames vise un autre projet, une autre qualité ou un schéma inconnu.".to_owned());
                }
                for (index, item) in summary
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let storage_ref =
                        item.get("storageRef")
                            .and_then(Value::as_str)
                            .ok_or_else(|| {
                                format!(
                                    "L’artefact HyperFrames {} ne donne aucun chemin.",
                                    index + 1
                                )
                            })?;
                    let file_path = local_desktop_artifact_path(storage_ref)?;
                    let bytes = std::fs::read(&file_path).map_err(|error| {
                        format!("Impossible de vérifier l’artefact HyperFrames : {error}")
                    })?;
                    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
                    if digest
                        != item
                            .get("sha256")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                        || Some(bytes.len() as u64) != item.get("sizeBytes").and_then(Value::as_u64)
                    {
                        return Err(format!(
                            "L’empreinte ou la taille de l’artefact {} est invalide.",
                            item.get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("inconnu")
                        ));
                    }
                    artifacts.push(ArtifactRecord {
                        artifact_id: format!("hyperframes-agent-{run_id}-{index}"),
                        project_id: project_id.clone(),
                        tool_id: "hyperframes".to_owned(),
                        kind: item
                            .get("kind")
                            .and_then(Value::as_str)
                            .unwrap_or("report")
                            .to_owned(),
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Résultat HyperFrames")
                            .to_owned(),
                        mime_type: item
                            .get("mimeType")
                            .and_then(Value::as_str)
                            .unwrap_or("application/octet-stream")
                            .to_owned(),
                        storage_ref: file_path.display().to_string(),
                        sha256: digest,
                        prompt: None,
                        metadata: json!({ "quality": quality, "agentRunId": run_id }),
                        created_at_ms,
                        updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                    });
                }
                operation_status = "completed";
                output = report;
                failure = None;
            }
            Ok((
                output,
                artifacts,
                operation_status.to_owned(),
                failure.unwrap_or_default(),
            ))
        })();

        let (output, artifacts, operation_status, failure_message) = match registration {
            Ok((output, artifacts, status, failure)) => (output, artifacts, status, failure),
            Err(error) => (
                json!({ "scriptId": script_id, "status": "failed", "registrationError": error, "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])) }),
                Vec::new(),
                "failed".to_owned(),
                error,
            ),
        };
        let error = (!failure_message.is_empty()).then_some(failure_message);
        let operation = OperationRecord {
            operation_id: format!("hyperframes-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id: None,
            tool_id: "hyperframes".to_owned(),
            status: operation_status.clone(),
            settings: json!({ "scriptId": script_id }),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: output.clone(),
            error: error.clone(),
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(start, end)| (end - start).max(0)),
        };
        let saved = Database::open().and_then(|mut database| {
            if artifacts.is_empty() {
                database.save_operation_record(&operation)?;
            } else {
                database.save_operation_and_artifacts(&operation, &artifacts)?;
            }
            Ok((
                database.list_operations(&project_id)?,
                database.list_artifacts(&project_id)?,
            ))
        });
        match saved {
            Ok((operations, all_artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = all_artifacts;
                self.hyperframes.error = error;
                self.hyperframes.notice = Some(match operation_status.as_str() {
                    "completed" if script_id == "hyperframes.preflight" => "Précontrôle HyperFrames enregistré dans l’historique.".to_owned(),
                    "completed" => format!("Rendu HyperFrames enregistré : {} artefact(s) vérifié(s).", artifacts.len()),
                    "blocked" => "Le précontrôle HyperFrames a relevé des blocages; consulte le rapport avant de continuer.".to_owned(),
                    _ => "L’exécution HyperFrames est enregistrée avec son état et son erreur.".to_owned(),
                });
                if script_id == "hyperframes.render" && operation_status == "completed" {
                    if let Some(artifact) =
                        self.hyperframes_mp4_artifact_for_run(&project_id, run_id)
                    {
                        self.start_artifact_job(&artifact, ArtifactAction::Video);
                    }
                }
            }
            Err(save_error) => {
                let visible = format!(
                    "Le résultat HyperFrames n’a pas été enregistré dans SQLite : {save_error}"
                );
                self.hyperframes.error = Some(visible.clone());
                self.shell.error = Some(visible);
            }
        }
    }

    fn refresh_hyperframes_progress(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.as_ref() else {
            return;
        };
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run.get("scriptId").and_then(Value::as_str) != Some("hyperframes.render")
            || !matches!(status, "queued" | "running")
            || !run_id.starts_with("agent-run-")
            || project_id != self.shell.project_id
        {
            return;
        }
        if Instant::now() < self.hyperframes.progress_poll_at {
            return;
        }
        self.hyperframes.progress_poll_at = Instant::now() + Duration::from_millis(400);
        ctx.request_repaint_after(Duration::from_millis(400));
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            return;
        };
        let desktop_root = local_app_data.join("TrackContent").join("Desktop");
        let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
        let progress_path = desktop_root
            .join("agent-progress")
            .join("hyperframes")
            .join(format!("{}-{run_id}.json", &project_hash[..24]));
        let Ok(file_info) = std::fs::symlink_metadata(&progress_path) else {
            return;
        };
        if !file_info.is_file() || file_info.file_type().is_symlink() || file_info.len() > 16 * 1024
        {
            return;
        }
        let (Ok(root), Ok(file)) = (desktop_root.canonicalize(), progress_path.canonicalize())
        else {
            return;
        };
        if !file.starts_with(root) {
            return;
        }
        let Ok(contents) = std::fs::read_to_string(file) else {
            return;
        };
        let Ok(value) = serde_json::from_str::<Value>(&contents) else {
            return;
        };
        if value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
            && value.get("toolId").and_then(Value::as_str) == Some("hyperframes")
            && value.get("projectId").and_then(Value::as_str) == Some(project_id)
            && value.get("runId").and_then(Value::as_str) == Some(run_id)
        {
            self.hyperframes.progress = Some(value);
        }
    }

    pub(super) fn hyperframes_module_screen(&mut self, ui: &mut egui::Ui) {
        self.refresh_hyperframes_progress(ui.ctx());
        ui.heading("HyperFrames");
        ui.label("Rend la composition du dossier canonique du projet actif · piste audio conservée quand elle existe · aucun téléchargement au lancement.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Démo de référence").strong());
            ui.small("Ressource fournie avec le module · 10 s · 1080 × 1920 · 30 fps");
            ui.label(
                    "La démo est indépendante du projet actif. Tu peux la lire ou exporter ses fichiers d’origine.",
                );
            ui.horizontal_wrapped(|ui| {
                    if ui.button("Lire la démo de référence").clicked() {
                        let desktop = crate::desktop_data::local_root_os()
                            .map(PathBuf::from)
                            .map(|root| root.join("TrackContent/Desktop"));
                        match desktop
                            .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())
                            .and_then(|root| {
                                crate::hyperframes_resources::preview(&self.shell.project_id, &root)
                            }) {
                            Ok(artifact) => {
                                self.start_artifact_job(&artifact, ArtifactAction::Video);
                            }
                            Err(error) => self.hyperframes.error = Some(error),
                        }
                    }
                    for (id, label) in [
                        ("mp4", "Enregistrer le MP4 original…"),
                        ("webm", "Enregistrer le WebM original…"),
                        ("captions", "Enregistrer les sous-titres VTT…"),
                    ] {
                        if ui.button(label).clicked() {
                            if let Some(root) = rfd::FileDialog::new()
                                .set_title("Enregistrer la ressource HyperFrames")
                                .pick_folder()
                            {
                                match crate::hyperframes_resources::export(id, &root) {
                                    Ok(result) => {
                                        self.hyperframes.notice = Some(format!(
                                            "Ressource enregistrée : {}",
                                            result["path"].as_str().unwrap_or("")
                                        ));
                                        self.hyperframes.error = None;
                                    }
                                    Err(error) => self.hyperframes.error = Some(error),
                                }
                            }
                        }
                    }
                });
        });
        let mut quality = self
            .scripts
            .inputs
            .get("quality")
            .cloned()
            .unwrap_or_else(|| "preview".to_owned());
        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                ui.label(egui::RichText::new("Projet Desktop actif").strong());
                if let Some(project) = self
                    .project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == self.shell.project_id)
                {
                    ui.heading(&project.title);
                    ui.small(format!(
                        "projectId · {} · révision {} · source {}",
                        project.project_id, project.current_revision, project.source
                    ));
                } else {
                    ui.label("Aucun projet sélectionné");
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Choisis un projet Desktop avant le précontrôle HyperFrames.",
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Changer de projet…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                });
            });
            crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                ui.label(egui::RichText::new("Sortie du rendu").strong());
                ui.horizontal_wrapped(|ui| {
                    ui.label("Qualité");
                    egui::ComboBox::from_id_salt("native-hyperframes-quality")
                        .selected_text(if quality == "final" {
                            "Standard"
                        } else {
                            "Aperçu rapide"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut quality,
                                "preview".to_owned(),
                                "Aperçu rapide",
                            );
                            ui.selectable_value(&mut quality, "final".to_owned(), "Standard");
                        });
                });
                ui.small("production/hyperframes · 1080 × 1920 · 30 fps");
                ui.small("L’audio du projet est conservé lorsqu’il existe.");
            });
        });
        let quality_changed = self
            .scripts
            .inputs
            .get("quality")
            .is_some_and(|value| value != &quality);
        if quality_changed {
            self.scripts
                .inputs
                .insert("quality".to_owned(), quality.clone());
            self.scripts.plan = None;
        }
        if self.shell.module_action_id.starts_with("hyperframes.") {
            let project_changed = self
                .scripts
                .inputs
                .get("projectId")
                .is_some_and(|value| value != &self.shell.project_id);
            self.scripts
                .inputs
                .insert("projectId".to_owned(), self.shell.project_id.clone());
            self.scripts
                .inputs
                .insert("quality".to_owned(), quality.clone());
            if project_changed {
                self.scripts.plan = None;
            }
        }

        if let Some(run) = self.scripts.run.as_ref().filter(|run| {
            run.get("scriptId")
                .and_then(Value::as_str)
                .is_some_and(|id| id.starts_with("hyperframes."))
        }) {
            let status = run
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("inconnu");
            let script = run
                .get("scriptId")
                .and_then(Value::as_str)
                .unwrap_or("HyperFrames");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Dernière exécution").strong());
                ui.label(format!(
                    "{script} · {status} · projet {}",
                    run.get("projectId").and_then(Value::as_str).unwrap_or("—")
                ));
                if let Some(error) = run.get("error").and_then(Value::as_str) {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if script == "hyperframes.render" && matches!(status, "queued" | "running") {
                    if let Some(progress) = self.hyperframes.progress.as_ref().filter(|progress| {
                        progress.get("runId").and_then(Value::as_str)
                            == run.get("runId").and_then(Value::as_str)
                    }) {
                        let fraction = progress
                            .get("progress")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                            .clamp(0.0, 1.0) as f32;
                        ui.add(egui::ProgressBar::new(fraction).show_percentage());
                        ui.small(
                            progress
                                .get("phase")
                                .and_then(Value::as_str)
                                .unwrap_or("Rendu en cours…"),
                        );
                    } else {
                        ui.small("Préparation du rendu HyperFrames…");
                    }
                }
                if let Some(logs) = run.get("logs").and_then(Value::as_array) {
                    if let Some(last) = logs
                        .last()
                        .and_then(|entry| entry.get("message"))
                        .and_then(Value::as_str)
                    {
                        ui.small(last.chars().take(240).collect::<String>());
                    }
                }
            });
        }
        if self.hyperframes.notice.is_some() || self.hyperframes.error.is_some() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                if let Some(notice) = &self.hyperframes.notice {
                    ui.colored_label(crate::ui_theme::success(ui), notice);
                }
                if let Some(error) = &self.hyperframes.error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
        }
        let action = if self.shell.module_action_id == "hyperframes.render" {
            "hyperframes.render"
        } else {
            "hyperframes.preflight"
        };
        let agent_request = json!({
            "schema_version": 1,
            "script_id": action,
            "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
            "inputs": { "projectId": self.shell.project_id, "quality": quality },
        });
        let agent_request_text = serde_json::to_string_pretty(&agent_request).unwrap_or_default();
        let current_artifacts: Vec<ArtifactRecord> = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id && artifact.tool_id == "hyperframes"
            })
            .cloned()
            .collect();
        ui.columns(2, |columns| {
            columns[0].heading("Actions du module");
            self.render_module_action_shortcuts(&mut columns[0], "hyperframes");
            columns[0].horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !self.shell.project_id.is_empty(),
                        egui::Button::new("Copier la requête agent v1"),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(agent_request_text.clone());
                }
                ui.small("Le rendu demande une approbation Desktop distincte.");
            });

            columns[1].heading("Résultats récupérables");
            if current_artifacts.is_empty() {
                crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                    ui.label(egui::RichText::new("Aucun rendu pour ce projet").strong());
                    ui.small("Après un rendu confirmé, les fichiers vérifiés apparaîtront ici.");
                });
            } else {
                for artifact in &current_artifacts {
                    crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                        self.module_artifact_actions(ui, artifact);
                    });
                }
            }
        });
        self.artifact_video_preview_screen(ui);
        let recent: Vec<OperationRecord> = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id && operation.tool_id == "hyperframes"
            })
            .cloned()
            .collect();
        if !recent.is_empty() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Historique du projet");
                for operation in recent {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{} · {} · {}",
                            operation.status,
                            operation.operation_id,
                            operation
                                .duration_ms
                                .map(|duration| format!("{duration} ms"))
                                .unwrap_or_else(|| "durée inconnue".to_owned())
                        ));
                        if let Some(error) = operation.error {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                    });
                }
            });
        }
    }
}
