//! Compilation job controls and compilation result handling.

use super::{
    ArtifactRecord, BTreeMap, Database, Digest, Duration, Instant, OperationRecord, PathBuf,
    Screen, TrackContentApp, Value, builtin_compilation_templates, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, project_tool_artifacts,
};

impl TrackContentApp {
    fn sync_compilation_inputs(&mut self) {
        if self.compilation.loaded_project_id == self.shell.project_id {
            return;
        }
        self.compilation.loaded_project_id = self.shell.project_id.clone();
        self.compilation.report = None;
        self.compilation.preflight = None;
        self.compilation.job = None;
        self.compilation.job_poll_at = Instant::now();
        self.compilation.selected_ids.clear();
        self.compilation.result = None;
        self.compilation.error = None;
        self.compilation.notice = None;
        self.compilation.output_title = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|_| "Compilation".to_owned())
            .unwrap_or_default();

        let mut templates = builtin_compilation_templates();
        if let Ok(database) = Database::open() {
            if let Ok(Some(raw)) = database.setting_text("compilation_custom_template") {
                if let Ok(template) = serde_json::from_str::<Value>(&raw) {
                    if template.get("id").and_then(Value::as_str) == Some("my-compilation") {
                        templates.insert(0, template);
                    }
                }
            }
        }
        self.compilation.template = templates
            .first()
            .cloned()
            .unwrap_or_else(|| builtin_compilation_templates()[0].clone());
        self.compilation.templates = templates;
        self.compilation.duration = 30;
        if !self.shell.project_id.is_empty() {
            if let Ok(database) = Database::open() {
                self.shell.operations = database
                    .list_operations(&self.shell.project_id)
                    .unwrap_or_default();
                self.shell.artifacts = database
                    .list_artifacts(&self.shell.project_id)
                    .unwrap_or_default();
            }
        }
    }

    pub(super) fn poll_compilation_job(&mut self) {
        if self.shell.project_id.is_empty() || Instant::now() < self.compilation.job_poll_at {
            return;
        }
        self.compilation.job_poll_at = Instant::now() + Duration::from_millis(450);
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            return;
        };
        let index_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("capcut-compilation")
            .join("jobs")
            .join("latest");
        let Ok(entries) = std::fs::read_dir(index_dir) else {
            return;
        };
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let expected_draft = active
            .and_then(|project| project.draft_id.as_deref())
            .unwrap_or_default();
        let mut latest: Option<Value> = None;
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(entry.path()) else {
                continue;
            };
            let Ok(candidate) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            if candidate.get("projectId").and_then(Value::as_str)
                != Some(self.shell.project_id.as_str())
                || candidate.get("draftId").and_then(Value::as_str) != Some(expected_draft)
            {
                continue;
            }
            let is_newer = latest.as_ref().is_none_or(|current| {
                candidate
                    .get("createdAt")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    > current
                        .get("createdAt")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
            });
            if is_newer {
                latest = Some(candidate);
            }
        }
        self.compilation.job = latest;
    }

    fn start_compilation_action(&mut self, action: &str) {
        if self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId")
                .and_then(Value::as_str)
                .is_some_and(|id| id.starts_with("capcut.compilation-"))
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            self.compilation.error = Some("Une action Compilation est en cours; attends son résultat ou annule-la dans le panneau du script.".to_owned());
            return;
        }
        let script_id = match action {
            "inspect" => "capcut.compilation-inspect",
            "preflight" => "capcut.compilation-preflight",
            "run" => "capcut.compilation-run",
            _ => {
                self.compilation.error = Some("Action Compilation inconnue.".to_owned());
                return;
            }
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.compilation.error =
                Some("Choisis un projet natif avant d’inspecter CapCut.".to_owned());
            return;
        };
        let draft_id = project.draft_id.clone().unwrap_or_default();
        if draft_id.is_empty() || project.capcut_title.as_deref() != Some(project.title.as_str()) {
            self.compilation.error = Some(
                "L’action exige un brouillon lié unique et un titre Studio/CapCut identique."
                    .to_owned(),
            );
            return;
        }
        if action == "run" && !self.compilation_preflight_matches_current() {
            self.compilation.error = Some("Relance le précontrôle après la dernière modification avant d’ajouter la piste au brouillon lié.".to_owned());
            return;
        }
        let media_json = serde_json::to_string(&self.compilation.selected_ids)
            .unwrap_or_else(|_| "[]".to_owned());
        let template_json =
            serde_json::to_string(&self.compilation.template).unwrap_or_else(|_| "{}".to_owned());
        let values = BTreeMap::from([
            ("projectId".to_owned(), project.project_id.clone()),
            ("draftId".to_owned(), draft_id),
            ("projectTitle".to_owned(), project.title.clone()),
            ("mediaIds".to_owned(), media_json),
            ("duration".to_owned(), self.compilation.duration.to_string()),
            (
                "outputTitle".to_owned(),
                self.compilation.output_title.clone(),
            ),
            ("templateJson".to_owned(), template_json),
        ]);
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.inputs = values.clone();
        self.scripts.plan = None;
        self.scripts.run = None;
        self.compilation.error = None;
        if action != "run" {
            self.compilation.preflight = None;
        }
        self.compilation.notice = Some(match action {
            "inspect" => "Préparation de l’inspection CapCut…".to_owned(),
            "preflight" => "Préparation du précontrôle Compilation…".to_owned(),
            _ => "Préparation de l’ajout au brouillon CapCut lié…".to_owned(),
        });
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": values }),
        );
    }

    pub(super) fn compilation_preflight_matches_current(&self) -> bool {
        let Some(preflight) = &self.compilation.preflight else {
            return false;
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            return false;
        };
        preflight.get("status").and_then(Value::as_str) == Some("ready")
            && preflight.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && preflight.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("duration").and_then(Value::as_u64)
                == Some(self.compilation.duration as u64)
            && preflight.get("outputTitle").and_then(Value::as_str)
                == Some(self.compilation.output_title.as_str())
            && preflight.get("template") == Some(&self.compilation.template)
            && preflight
                .get("mediaIds")
                .and_then(Value::as_array)
                .is_some_and(|ids| {
                    ids.iter().filter_map(Value::as_str).eq(self
                        .compilation
                        .selected_ids
                        .iter()
                        .map(String::as_str))
                })
    }

    pub(super) fn process_compilation_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("capcut.compilation-") {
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
        if run_id.is_empty() || self.compilation.registered_run_id == run_id {
            return;
        }
        self.compilation.registered_run_id = run_id.to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let failure = (|| -> Result<(Option<Value>, Vec<ArtifactRecord>), String> {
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
                        .and_then(|text| serde_json::from_str::<Value>(text).ok())
                });
            let Some(summary) = summary else {
                if status == "failed" || status == "cancelled" {
                    return Ok((None, Vec::new()));
                }
                return Err(run
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Le script Compilation n’a pas produit de reçu JSON.")
                    .to_owned());
            };
            if summary.get("format").and_then(Value::as_str)
                != Some("track-content-compilation-cli-receipt")
                || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || summary.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
            {
                return Err(
                    "Le reçu résumé Compilation ne correspond pas au projectId/draftId actif."
                        .to_owned(),
                );
            }
            let summary_path = summary
                .get("receiptPath")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    "Le reçu Compilation n’indique pas son fichier Desktop.".to_owned()
                })?;
            let receipt_path = local_desktop_artifact_path(summary_path)?;
            let bytes = std::fs::read(&receipt_path)
                .map_err(|error| format!("Impossible de lire le reçu Compilation : {error}"))?;
            let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
            if sha
                != summary
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                || Some(bytes.len() as u64) != summary.get("sizeBytes").and_then(Value::as_u64)
            {
                return Err("L’empreinte ou la taille du reçu Compilation est invalide.".to_owned());
            }
            let receipt: Value = serde_json::from_slice(&bytes).map_err(|error| {
                format!("Le reçu Compilation n’est pas du JSON valide : {error}")
            })?;
            if receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
            {
                return Err(
                    "Le reçu complet Compilation vise un autre projet ou brouillon.".to_owned(),
                );
            }
            let expected_format = match script_id {
                "capcut.compilation-inspect" => "track-content-compilation-inspect",
                "capcut.compilation-preflight" => "track-content-compilation-preflight",
                "capcut.compilation-run" => "track-content-compilation-run",
                _ => return Err("Commande Compilation inconnue.".to_owned()),
            };
            if receipt.get("format").and_then(Value::as_str) != Some(expected_format) {
                return Err(format!(
                    "Le reçu ne respecte pas le contrat attendu ({expected_format})."
                ));
            }
            let project = self
                .project_catalog
                .projects
                .iter()
                .find(|item| item.project_id == project_id)
                .ok_or_else(|| "Le projet natif Compilation n’existe plus.".to_owned())?;
            let expected_title = run
                .pointer("/inputs/projectTitle")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if project.draft_id.as_deref() != Some(draft_id.as_str())
                || project.title != expected_title
                || project.capcut_title.as_deref() != Some(expected_title)
            {
                return Err("La liaison CapCut a changé depuis le lancement; le reçu n’est pas enregistré comme résultat actif.".to_owned());
            }
            if script_id == "capcut.compilation-run"
                && receipt.get("status").and_then(Value::as_str) == Some("completed")
            {
                let target = receipt.get("target").ok_or_else(|| {
                    "Le résultat Compilation ne confirme pas le brouillon cible.".to_owned()
                })?;
                if target.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                    || target.get("name").and_then(Value::as_str) != Some(expected_title)
                    || receipt.pointer("/audit/sameDraft").and_then(Value::as_bool) != Some(true)
                    || receipt
                        .pointer("/audit/existingTracksPreserved")
                        .and_then(Value::as_bool)
                        != Some(true)
                    || receipt
                        .pointer("/audit/appendedTrack")
                        .and_then(Value::as_str)
                        != receipt.get("outputTitle").and_then(Value::as_str)
                    || receipt
                        .pointer("/audit/mirrorsInSync")
                        .and_then(Value::as_bool)
                        != Some(true)
                {
                    return Err("L’ajout Compilation n’a pas passé la vérification du brouillon lié, des pistes existantes et des miroirs.".to_owned());
                }
            }
            let mut artifacts = Vec::new();
            for (index, item) in receipt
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
                                "L’artefact Compilation {} ne fournit aucun chemin Desktop.",
                                index + 1
                            )
                        })?;
                let path = local_desktop_artifact_path(storage_ref)?;
                let artifact_bytes = std::fs::read(&path).map_err(|error| {
                    format!("Impossible de vérifier l’artefact Compilation : {error}")
                })?;
                let actual_sha = format!("{:x}", sha2::Sha256::digest(&artifact_bytes));
                if actual_sha
                    != item
                        .get("sha256")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                    || Some(artifact_bytes.len() as u64)
                        != item.get("sizeBytes").and_then(Value::as_u64)
                {
                    return Err(format!(
                        "L’empreinte de l’artefact Compilation {} est invalide.",
                        index + 1
                    ));
                }
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("compilation-agent-{run_id}-{index}"),
                    project_id: project_id.clone(),
                    tool_id: "compilation".to_owned(),
                    kind: item
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or("report")
                        .to_owned(),
                    name: item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Rapport Compilation")
                        .to_owned(),
                    mime_type: item
                        .get("mimeType")
                        .and_then(Value::as_str)
                        .unwrap_or("application/json")
                        .to_owned(),
                    storage_ref: path.display().to_string(),
                    sha256: actual_sha,
                    prompt: None,
                    metadata: item
                        .get("metadata")
                        .cloned()
                        .unwrap_or_else(|| json!({"agentRunId":run_id})),
                    created_at_ms,
                    updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                });
            }
            artifacts.push(ArtifactRecord {
                artifact_id: format!("compilation-agent-{run_id}-receipt"),
                project_id: project_id.clone(),
                tool_id: "compilation".to_owned(),
                kind: "report".to_owned(),
                name: format!("Reçu complet · {script_id}"),
                mime_type: "application/json".to_owned(),
                storage_ref: receipt_path.display().to_string(),
                sha256: sha,
                prompt: None,
                metadata: json!({"scriptId":script_id,"agentRunId":run_id}),
                created_at_ms,
                updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
            });
            Ok((Some(receipt), artifacts))
        })();

        let (receipt, artifacts, failure_message) = match failure {
            Ok((receipt, artifacts)) => (receipt, artifacts, None),
            Err(error) => (None, Vec::new(), Some(error)),
        };
        let receipt_status = receipt
            .as_ref()
            .and_then(|value| value.get("status"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let operation_status = if receipt_status == "blocked" {
            "blocked"
        } else if status == "cancelled" {
            "cancelled"
        } else if status != "completed" || failure_message.is_some() {
            "failed"
        } else {
            "completed"
        };
        let output = receipt.clone().unwrap_or_else(|| json!({
            "scriptId": script_id,
            "status": operation_status,
            "error": failure_message.as_deref().or_else(|| run.get("error").and_then(Value::as_str)),
            "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])),
        }));
        let operation = OperationRecord {
            operation_id: format!("compilation-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "compilation".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({"scriptId":script_id}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: output.clone(),
            error: (operation_status == "failed"
                || operation_status == "blocked"
                || operation_status == "cancelled")
                .then(|| {
                    failure_message
                        .clone()
                        .or_else(|| {
                            receipt.as_ref().and_then(|value| {
                                value
                                    .get("blockers")
                                    .and_then(Value::as_array)
                                    .map(|items| {
                                        items
                                            .iter()
                                            .filter_map(Value::as_str)
                                            .collect::<Vec<_>>()
                                            .join("; ")
                                    })
                            })
                        })
                        .or_else(|| run.get("error").and_then(Value::as_str).map(str::to_owned))
                })
                .flatten(),
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(start, end)| (end - start).max(0)),
        };
        let save_result = Database::open().and_then(|mut database| {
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
        match save_result {
            Ok((operations, registered_artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = registered_artifacts;
                if project_id == self.shell.project_id {
                    if let Some(receipt) = receipt {
                        match script_id {
                            "capcut.compilation-inspect" => {
                                self.compilation.report = receipt.get("report").cloned();
                                self.compilation.preflight = None;
                                if let Some(media) =
                                    receipt.pointer("/report/media").and_then(Value::as_array)
                                {
                                    self.compilation.selected_ids = media
                                        .iter()
                                        .filter(|item| {
                                            item.get("available").and_then(Value::as_bool)
                                                == Some(true)
                                                && item.get("readable").and_then(Value::as_bool)
                                                    == Some(true)
                                                && item
                                                    .get("occurrences")
                                                    .and_then(Value::as_array)
                                                    .is_some_and(|items| {
                                                        items.iter().any(|occurrence| {
                                                            occurrence
                                                                .get("visible")
                                                                .and_then(Value::as_bool)
                                                                != Some(false)
                                                                && occurrence
                                                                    .get("sourceDuration")
                                                                    .and_then(Value::as_f64)
                                                                    .unwrap_or(0.0)
                                                                    > 0.0
                                                        })
                                                    })
                                        })
                                        .filter_map(|item| {
                                            item.get("mediaId")
                                                .and_then(Value::as_str)
                                                .map(str::to_owned)
                                        })
                                        .collect();
                                }
                                self.compilation.notice = Some("Inspection CapCut enregistrée. Vérifie les sources puis précontrôle la sélection.".to_owned());
                            }
                            "capcut.compilation-preflight" => {
                                self.compilation.preflight = Some(receipt.clone());
                                self.compilation.notice = Some(if receipt_status == "ready" {
                                    "Précontrôle prêt. Les réglages sont verrouillés par leur empreinte logique; confirme ensuite l’ajout au brouillon lié.".to_owned()
                                } else {
                                    "Le précontrôle a détecté des blocages; corrige-les puis relance-le.".to_owned()
                                });
                            }
                            "capcut.compilation-run" if receipt_status == "completed" => {
                                self.compilation.result = Some(receipt.clone());
                                self.compilation.notice = Some("La piste de compilation a été ajoutée au brouillon CapCut lié; les pistes existantes sont préservées.".to_owned());
                            }
                            _ => {}
                        }
                    } else {
                        self.compilation.error = failure_message.or_else(|| {
                            run.get("error").and_then(Value::as_str).map(str::to_owned)
                        });
                        self.compilation.notice = None;
                    }
                    if operation_status == "failed" && self.compilation.error.is_none() {
                        self.compilation.error = operation.error.clone();
                        self.compilation.notice = None;
                    }
                }
            }
            Err(error) => {
                let message =
                    format!("Le résultat Compilation n’a pas été enregistré dans SQLite : {error}");
                self.compilation.error = Some(message.clone());
                self.shell.error = Some(message);
            }
        }
    }

    pub(super) fn compilation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_compilation_inputs();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("ATELIER · CAPCUT")
                        .size(10.0)
                        .strong()
                        .color(crate::ui_theme::accent(ui)),
                );
                ui.heading("Compilation rapide");
                ui.label(
                    egui::RichText::new(
                        "Compose une piste à partir des plans visibles du brouillon lié.",
                    )
                    .color(ui.visuals().weak_text_color()),
                );
            });
        });
        ui.add_space(10.0);
        let project_context = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                let draft_id = project.draft_id.clone().unwrap_or_default();
                let can_inspect = !draft_id.is_empty()
                    && project.capcut_title.as_deref() == Some(project.title.as_str());
                (
                    project.project_id.clone(),
                    draft_id,
                    project.title.clone(),
                    project
                        .capcut_title
                        .clone()
                        .unwrap_or_else(|| "—".to_owned()),
                    can_inspect,
                )
            });
        let can_inspect = project_context.as_ref().is_some_and(|context| context.4);
        if let Some((project_id, draft_id, title, capcut_title, _)) = &project_context {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("PROJET ACTIF")
                                .size(10.0)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        ui.label(egui::RichText::new(title).size(19.0).strong());
                        ui.small(format!("projectId · {project_id}"));
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("LIAISON CAPCUT")
                                .size(10.0)
                                .strong()
                                .color(if can_inspect {
                                    crate::ui_theme::success(ui)
                                } else {
                                    crate::ui_theme::warning(ui)
                                }),
                        );
                        ui.label(if draft_id.is_empty() {
                            "Aucun brouillon lié"
                        } else {
                            "Brouillon CapCut lié"
                        });
                        ui.small(format!(
                            "draftId · {}",
                            if draft_id.is_empty() {
                                "aucun"
                            } else {
                                draft_id
                            }
                        ));
                        ui.small(format!("Titre Studio · {title}"));
                        ui.small(format!("Titre CapCut · {capcut_title}"));
                    });
                });
                if !can_inspect {
                    ui.add_space(8.0);
                    ui.colored_label(
                        crate::ui_theme::error(ui),
                        "La compilation exige un draftId non vide et un titre CapCut identique.",
                    );
                    if ui.button("Vérifier la liaison dans Projets…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                }
            });
        } else {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.set_min_height(255.0);
                let wide = ui.available_width() >= 900.0;
                if wide {
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui.label(
                                egui::RichText::new("CONTEXTE REQUIS")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::warning(ui)),
                            );
                            ui.add_space(6.0);
                            ui.heading("Projet et brouillon requis");
                            ui.label(
                                "Inspecte un brouillon CapCut lié à un projet natif avant de choisir les plans ou de lancer la compilation.",
                            );
                            ui.add_space(16.0);
                            if ui.button("Choisir un projet natif…").clicked() {
                                self.shell.screen = Screen::Projects;
                            }
                        });
                        columns[1].vertical(|ui| {
                            ui.label(
                                egui::RichText::new("LIAISON NÉCESSAIRE")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.add_space(8.0);
                            ui.strong("Projet natif");
                            ui.weak("Brouillon CapCut lié");
                            ui.weak("Titres Studio et CapCut identiques");
                            ui.add_space(12.0);
                            ui.small(
                                "Les commandes d’inspection restent désactivées tant que cette liaison n’est pas vérifiée.",
                            );
                        });
                    });
                } else {
                    ui.label(
                        egui::RichText::new("CONTEXTE REQUIS")
                            .size(10.0)
                            .strong()
                            .color(crate::ui_theme::warning(ui)),
                    );
                    ui.heading("Projet et brouillon requis");
                    ui.label(
                        "Inspecte un brouillon CapCut lié à un projet natif avant de choisir les plans ou de lancer la compilation.",
                    );
                    if ui.button("Choisir un projet natif…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                    ui.separator();
                    ui.label(
                        "Liaison nécessaire · projet natif, brouillon lié, titres identiques.",
                    );
                }
            });
        }

        if self.compilation.report.is_none() {
            ui.add_space(10.0);
            if project_context.is_some() {
                if ui.available_width() >= 900.0 {
                    ui.columns(2, |columns| {
                        crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                            ui.set_min_height(245.0);
                            ui.label(
                                egui::RichText::new("01 · INSPECTION CAPCUT")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.add_space(8.0);
                            ui.heading("Brouillon lié");
                            ui.label(
                                "L’inspection est en lecture seule. Elle charge l’inventaire du brouillon CapCut associé.",
                            );
                            ui.add_space(16.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        can_inspect,
                                        egui::Button::new("Inspecter le draft et ses médias"),
                                    )
                                    .clicked()
                                {
                                    self.start_compilation_action("inspect");
                                }
                                if ui
                                    .add_enabled(
                                        false,
                                        egui::Button::new("Actualiser l’inspection"),
                                    )
                                    .clicked()
                                {
                                    self.start_compilation_action("inspect");
                                }
                            });
                            if !can_inspect {
                                ui.add_space(10.0);
                                ui.colored_label(
                                    crate::ui_theme::warning(ui),
                                    "Vérifie le draftId et l’égalité exacte des titres dans Projets.",
                                );
                            } else {
                                ui.add_space(8.0);
                                ui.small("L’actualisation devient disponible après réception d’un premier rapport.");
                            }
                        });
                        crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                            ui.set_min_height(245.0);
                            ui.label(
                                egui::RichText::new("02 · INVENTAIRE")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.add_space(8.0);
                            ui.heading("CapCut · lecture seule");
                            ui.separator();
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("▤").size(26.0));
                                ui.vertical(|ui| {
                                    ui.strong("Aucun rapport chargé");
                                    ui.small("L’inventaire apparaîtra après une inspection réelle.");
                                });
                            });
                            ui.add_space(18.0);
                            ui.small("Les commandes de sélection, de modèle et de précontrôle apparaîtront avec le rapport.");
                        });
                    });
                } else {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.label(egui::RichText::new("01 · INSPECTION CAPCUT").strong());
                        ui.heading("Brouillon lié");
                        ui.label("L’inspection est en lecture seule. Elle charge l’inventaire du brouillon CapCut associé.");
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    can_inspect,
                                    egui::Button::new("Inspecter le draft et ses médias"),
                                )
                                .clicked()
                            {
                                self.start_compilation_action("inspect");
                            }
                            ui.add_enabled(false, egui::Button::new("Actualiser l’inspection"));
                        });
                    });
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.label(egui::RichText::new("02 · INVENTAIRE").strong());
                        ui.heading("CapCut · lecture seule");
                        ui.strong("Aucun rapport chargé");
                        ui.small("L’inventaire apparaîtra après une inspection réelle.");
                    });
                }
            } else {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(egui::RichText::new("INSPECTION").strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled(
                            false,
                            egui::Button::new("Inspecter le draft et ses médias"),
                        );
                        ui.add_enabled(false, egui::Button::new("Actualiser l’inspection"));
                        ui.weak("Liaison CapCut exacte requise pour activer l’inspection.");
                    });
                });
            }
        } else {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        can_inspect,
                        egui::Button::new("Inspecter le draft et ses médias"),
                    )
                    .clicked()
                {
                    self.start_compilation_action("inspect");
                }
                if ui
                    .add_enabled(can_inspect, egui::Button::new("Actualiser l’inspection"))
                    .clicked()
                {
                    self.start_compilation_action("inspect");
                }
            });
        }

        if let Some(report) = self.compilation.report.clone() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Inventaire CapCut · lecture seule").strong());
                ui.label(format!(
                    "{} · {} · {:.2} s · {} fps · {}×{}",
                    report
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Projet CapCut"),
                    report
                        .get("draftId")
                        .and_then(Value::as_str)
                        .unwrap_or("draftId absent"),
                    report
                        .get("duration")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                    report.get("fps").and_then(Value::as_f64).unwrap_or(30.0),
                    report.get("width").and_then(Value::as_u64).unwrap_or(0),
                    report.get("height").and_then(Value::as_u64).unwrap_or(0)
                ));
                let media: Vec<Value> = report
                    .get("media")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let available_count = media
                    .iter()
                    .filter(|item| {
                        item.get("available").and_then(Value::as_bool) == Some(true)
                            && item.get("readable").and_then(Value::as_bool) == Some(true)
                            && item
                                .get("occurrences")
                                .and_then(Value::as_array)
                                .is_some_and(|occurrences| {
                                    occurrences.iter().any(|occurrence| {
                                        occurrence.get("visible").and_then(Value::as_bool)
                                            != Some(false)
                                            && occurrence
                                                .get("sourceDuration")
                                                .and_then(Value::as_f64)
                                                .unwrap_or(0.0)
                                                > 0.0
                                    })
                                })
                    })
                    .count();
                ui.label(format!("{available_count} vidéo(s) lisible(s) avec portions visibles · la sélection est explicite."));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.compilation.selected_ids = media
                            .iter()
                            .filter(|item| {
                                item.get("available").and_then(Value::as_bool) == Some(true)
                                    && item.get("readable").and_then(Value::as_bool) == Some(true)
                                    && item
                                        .get("occurrences")
                                        .and_then(Value::as_array)
                                        .is_some_and(|occurrences| {
                                            occurrences.iter().any(|occurrence| {
                                                occurrence.get("visible").and_then(Value::as_bool)
                                                    != Some(false)
                                                    && occurrence
                                                        .get("sourceDuration")
                                                        .and_then(Value::as_f64)
                                                        .unwrap_or(0.0)
                                                        > 0.0
                                            })
                                        })
                            })
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        self.compilation.preflight = None;
                    }
                    if ui.button("Vider la sélection").clicked() {
                        self.compilation.selected_ids.clear();
                        self.compilation.preflight = None;
                    }
                });
                egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                    for item in &media {
                        let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else { continue };
                        let id = media_id.to_owned();
                        let usable = item.get("available").and_then(Value::as_bool) == Some(true)
                            && item.get("readable").and_then(Value::as_bool) == Some(true)
                            && item.get("occurrences").and_then(Value::as_array).is_some_and(|occurrences| occurrences.iter().any(|occurrence| {
                                occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                                    && occurrence.get("sourceDuration").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                            }));
                        let mut selected = self.compilation.selected_ids.contains(&id);
                        let label = format!("{} · {:.2} s · {} portion(s) · {}×{}",
                            item.get("name").and_then(Value::as_str).unwrap_or("Média sans nom"),
                            item.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
                            item.get("occurrenceCount").and_then(Value::as_u64).unwrap_or(0),
                            item.get("width").and_then(Value::as_u64).unwrap_or(0), item.get("height").and_then(Value::as_u64).unwrap_or(0));
                        ui.horizontal(|ui| {
                            let response = ui.add_enabled(usable, egui::Checkbox::new(&mut selected, label));
                            if !usable { response.on_hover_text("Cette source n’est pas lisible ou ne possède aucune portion visible."); }
                            if selected != self.compilation.selected_ids.contains(&id) {
                                if selected { self.compilation.selected_ids.push(id.clone()); }
                                else { self.compilation.selected_ids.retain(|value| value != &id); }
                                self.compilation.preflight = None;
                            }
                            if let Some(index) = self.compilation.selected_ids.iter().position(|value| value == &id) {
                                if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() { self.compilation.selected_ids.swap(index, index - 1); self.compilation.preflight = None; }
                                if ui.add_enabled(index + 1 < self.compilation.selected_ids.len(), egui::Button::new("↓")).clicked() { self.compilation.selected_ids.swap(index, index + 1); self.compilation.preflight = None; }
                            }
                        });
                    }
                });
                ui.small(format!(
                    "Ordre de sortie : {}",
                    self.compilation
                        .selected_ids
                        .iter()
                        .enumerate()
                        .map(|(index, id)| {
                            let name = media
                                .iter()
                                .find(|item| {
                                    item.get("mediaId").and_then(Value::as_str) == Some(id.as_str())
                                })
                                .and_then(|item| item.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or(id);
                            format!("{}. {name}", index + 1)
                        })
                        .collect::<Vec<_>>()
                        .join(" -> ")
                ));
            });

            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Modèle de montage").strong());
                ui.horizontal_wrapped(|ui| {
                    for template in self.compilation.templates.clone() {
                        let id = template
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("custom");
                        let name = template
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Modèle");
                        let selected =
                            self.compilation.template.get("id").and_then(Value::as_str) == Some(id);
                        if ui.selectable_label(selected, name).clicked() {
                            self.compilation.template = template;
                            self.compilation.preflight = None;
                        }
                    }
                });
                let mut template_name = self
                    .compilation
                    .template
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Mon modèle")
                    .to_owned();
                let mut clip_seconds = self
                    .compilation
                    .template
                    .get("clipSeconds")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.5);
                let mut rhythm = self
                    .compilation
                    .template
                    .get("rhythm")
                    .and_then(Value::as_str)
                    .unwrap_or("steady")
                    .to_owned();
                let mut transition = self
                    .compilation
                    .template
                    .get("transition")
                    .and_then(Value::as_str)
                    .unwrap_or("cut")
                    .to_owned();
                let mut template_changed = false;
                ui.horizontal(|ui| {
                    ui.label("Nom");
                    template_changed |= ui.text_edit_singleline(&mut template_name).changed();
                    ui.label("Durée par plan");
                    template_changed |= ui
                        .add(
                            egui::DragValue::new(&mut clip_seconds)
                                .range(0.6..=4.0)
                                .speed(0.05)
                                .suffix(" s"),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Rythme");
                    egui::ComboBox::from_id_salt("compilation-rhythm")
                        .selected_text(match rhythm.as_str() {
                            "alternating" => "Alterné",
                            "build" => "Progressif",
                            _ => "Régulier",
                        })
                        .show_ui(ui, |ui| {
                            template_changed |= ui
                                .selectable_value(&mut rhythm, "steady".to_owned(), "Régulier")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut rhythm, "alternating".to_owned(), "Alterné")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut rhythm, "build".to_owned(), "Progressif")
                                .changed();
                        });
                    ui.label("Transition");
                    egui::ComboBox::from_id_salt("compilation-transition")
                        .selected_text(match transition.as_str() {
                            "flash" => "Flash",
                            "border" => "Contour",
                            _ => "Coupe",
                        })
                        .show_ui(ui, |ui| {
                            template_changed |= ui
                                .selectable_value(&mut transition, "cut".to_owned(), "Coupe")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut transition, "flash".to_owned(), "Flash")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut transition, "border".to_owned(), "Contour")
                                .changed();
                        });
                });
                if template_changed {
                    if let Some(object) = self.compilation.template.as_object_mut() {
                        object.insert("name".to_owned(), json!(template_name));
                        object.insert(
                            "clipSeconds".to_owned(),
                            json!(clip_seconds.clamp(0.6, 4.0)),
                        );
                        object.insert("rhythm".to_owned(), json!(rhythm));
                        object.insert("transition".to_owned(), json!(transition));
                    }
                    self.compilation.preflight = None;
                }
                let mut save_template = false;
                if ui.button("Enregistrer mon modèle").clicked() {
                    save_template = true;
                }
                if save_template {
                    let mut saved = self.compilation.template.clone();
                    if let Some(object) = saved.as_object_mut() {
                        object.insert("id".to_owned(), json!("my-compilation"));
                        object.insert("kind".to_owned(), json!("custom"));
                        object.insert("name".to_owned(), json!(template_name.trim()));
                    }
                    match serde_json::to_string(&saved)
                        .map_err(|error| error.to_string())
                        .and_then(|raw| {
                            Database::open().and_then(|mut database| {
                                database.set_setting_text("compilation_custom_template", &raw)
                            })
                        }) {
                        Ok(()) => {
                            self.compilation.template = saved.clone();
                            self.compilation.templates.retain(|item| {
                                item.get("id").and_then(Value::as_str) != Some("my-compilation")
                            });
                            self.compilation.templates.insert(0, saved);
                            self.compilation.notice = Some(
                                "Modèle personnalisé enregistré sur cet ordinateur.".to_owned(),
                            );
                            self.compilation.error = None;
                        }
                        Err(error) => {
                            self.compilation.error =
                                Some(format!("Le modèle n’a pas été enregistré : {error}"))
                        }
                    }
                }
            });

            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Sortie").strong());
                ui.horizontal(|ui| {
                    ui.label("Durée");
                    egui::ComboBox::from_id_salt("compilation-duration")
                        .selected_text(format!("{} secondes", self.compilation.duration))
                        .show_ui(ui, |ui| {
                            for duration in [15_u32, 30, 45, 60] {
                                if ui
                                    .selectable_value(
                                        &mut self.compilation.duration,
                                        duration,
                                        format!("{duration} secondes"),
                                    )
                                    .changed()
                                {
                                    self.compilation.preflight = None;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Nom de la piste");
                    if ui
                        .text_edit_singleline(&mut self.compilation.output_title)
                        .changed()
                    {
                        self.compilation.preflight = None;
                    }
                });
                ui.small("La compilation est ajoutée en fin de timeline dans le brouillon CapCut lié. Les pistes existantes restent en place.");
            });

            let selection_ready = !self.compilation.selected_ids.is_empty()
                && !self.compilation.output_title.trim().is_empty();
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        selection_ready,
                        egui::Button::new("Précontrôler sélection, CapCut et ressources"),
                    )
                    .clicked()
                {
                    self.start_compilation_action("preflight");
                }
                if ui
                    .add_enabled(
                        self.compilation_preflight_matches_current(),
                        egui::Button::new("Ajouter au brouillon lié"),
                    )
                    .clicked()
                {
                    self.start_compilation_action("run");
                }
                if ui.button("Afficher les opérations du projet >").clicked() {
                    self.shell.operations_search = "compilation".to_owned();
                    self.shell.screen = Screen::History;
                    self.refresh_operations();
                }
            });
            if let Some(preflight) = &self.compilation.preflight {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(format!(
                        "Précontrôle : {} · sélection {} · segments {} · cible {:.1} s",
                        preflight
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        preflight
                            .get("selectedMedia")
                            .and_then(Value::as_array)
                            .map_or(0, Vec::len),
                        preflight
                            .get("segments")
                            .and_then(Value::as_array)
                            .map_or(0, Vec::len),
                        preflight
                            .get("timelineDuration")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    ));
                    if let Some(blockers) = preflight.get("blockers").and_then(Value::as_array) {
                        for blocker in blockers.iter().filter_map(Value::as_str) {
                            ui.colored_label(crate::ui_theme::warning(ui), blocker);
                        }
                    }
                    if let Some(resources) = preflight.get("resources") {
                        ui.small(format!(
                            "Ressources et disques : {}",
                            serde_json::to_string(resources).unwrap_or_default()
                        ));
                    }
                    if ui.button("Copier le rapport de précontrôle").clicked() {
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(preflight).unwrap_or_default());
                    }
                });
            }
        }

        if let Some(error) = &self.compilation.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.compilation.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(job) = self.compilation.job.clone() {
            let job_status = job
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("inconnu");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Job Compilation durable").strong());
                ui.label(format!(
                    "{} · {} · {}",
                    job.get("jobId").and_then(Value::as_str).unwrap_or("—"),
                    job_status,
                    job.get("phase").and_then(Value::as_str).unwrap_or("—")
                ));
                let progress = job
                    .get("progress")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0) as f32;
                ui.add(egui::ProgressBar::new(progress).show_percentage());
                if let Some(error) = job
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if matches!(job_status, "queued" | "running" | "Annulation demandée") {
                    ui.small("L’état est relu depuis le stockage Desktop pendant l’exécution; Annuler reste disponible dans le panneau du script agent.");
                }
            });
        }
        if let Some(result) = self.compilation.result.clone() {
            let target = result.get("target").cloned().unwrap_or(Value::Null);
            let appended_track = result
                .pointer("/audit/appendedTrack")
                .and_then(Value::as_str)
                .unwrap_or("Compilation");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Compilation ajoutée au projet CapCut lié").strong());
                ui.label(format!(
                    "Piste : {appended_track} · draftId {}",
                    target.get("draftId").and_then(Value::as_str).unwrap_or("—")
                ));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copier le nom de la piste").clicked() {
                        ui.ctx().copy_text(appended_track.to_owned());
                    }
                    if let Some(path) = target.get("projectPath").and_then(Value::as_str) {
                        if ui.button("Ouvrir le dossier du brouillon lié").clicked() {
                            self.reveal_desktop_path(&PathBuf::from(path), false);
                        }
                    }
                    if ui.button("Copier le reçu Compilation").clicked() {
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(&result).unwrap_or_default());
                    }
                });
            });
        }

        ui.add_space(10.0);
        let compilation_ops: Vec<OperationRecord> = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id && operation.tool_id == "compilation"
            })
            .cloned()
            .collect();
        if !compilation_ops.is_empty() {
            ui.collapsing("Historique Compilation", |ui| {
                for operation in &compilation_ops {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.label(format!(
                            "{} · {} · {}",
                            operation.status, operation.operation_id, operation.created_at_ms
                        ));
                        if let Some(error) = &operation.error {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                        if let Some(target) = operation.outputs.get("target") {
                            ui.label(format!(
                                "Piste {} · draftId {}",
                                operation
                                    .outputs
                                    .pointer("/audit/appendedTrack")
                                    .and_then(Value::as_str)
                                    .unwrap_or("—"),
                                target.get("draftId").and_then(Value::as_str).unwrap_or("—")
                            ));
                        }
                    });
                }
            });
        }
        let compilation_artifacts =
            project_tool_artifacts(&self.shell.artifacts, &self.shell.project_id, "compilation");
        if !compilation_artifacts.is_empty() {
            ui.collapsing("Rapports et reçus", |ui| {
                for artifact in &compilation_artifacts {
                    ui.horizontal_wrapped(|ui| {
                        self.module_artifact_actions(ui, artifact);
                    });
                }
            });
        }
        self.artifact_video_preview_screen(ui);
        if !self.shell.module_action_id.is_empty()
            && crate::tool_catalog::available_script_ids("compilation")
                .contains(&self.shell.module_action_id.as_str())
        {
            ui.add_space(8.0);
            self.render_module_action_form(ui, "compilation");
        }
    }
}
