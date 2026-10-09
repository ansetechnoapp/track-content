//! Vectorize source selection, run handling, and previews.

use super::{
    ArtifactAction, ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OperationRecord,
    PathBuf, Read, Screen, Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, script_stdout_json,
    vectorize_preview_matches_artifact,
};

impl TrackContentApp {
    fn request_vectorize_sources(&mut self) {
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.vectorize.error =
                Some("Choisis un projet Desktop avant d’inspecter ses images CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|draft_id| !draft_id.trim().is_empty())
        else {
            self.vectorize.error = Some("Ce projet n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || self.shell.draft_id != draft_id
        {
            self.vectorize.error = Some("Inspection bloquée : le titre Studio et CapCut doit être identique et le draftId doit être celui de la liaison persistante.".to_owned());
            return;
        }
        let Some(bridge) = &self.scripts.bridge else {
            self.vectorize.error = Some(
                "Le moteur local du registre et des adaptateurs n’est pas disponible.".to_owned(),
            );
            return;
        };
        self.vectorize.sources_report = None;
        self.vectorize.selected_media_id.clear();
        self.vectorize.preview = None;
        self.vectorize.error = None;
        self.vectorize.notice = None;
        self.vectorize.loading = true;
        self.vectorize.request_started_at = Some(Instant::now());
        if let Err(error) = bridge.send(json!({
            "id": "vectorize.sources",
            "command": "vectorize.sources",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            self.vectorize.loading = false;
            self.vectorize.request_started_at = None;
            self.vectorize.error = Some(error);
        }
    }

    pub(super) fn record_vectorize_sources_operation(&mut self, report: &Value, duration_ms: i64) {
        let Some(project_id) = report.get("projectId").and_then(Value::as_str) else {
            return;
        };
        let draft_id = report
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let images = report
            .get("images")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
            .map(|image| {
                json!({
                    "mediaId": image.get("mediaId"),
                    "fileName": image.get("fileName"),
                    "width": image.get("width"),
                    "height": image.get("height"),
                    "available": image.get("available"),
                })
            })
            .collect::<Vec<_>>();
        let fallback_now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let completed_at_ms = report
            .get("checkedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(fallback_now_ms);
        let operation = OperationRecord {
            operation_id: format!("vectorize-sources-{}", uuid::Uuid::new_v4()),
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.clone()),
            tool_id: "vectorize".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"action": "list-capcut-images"}),
            inputs: json!({"draftId": draft_id, "projectTitle": report.get("projectTitle")}),
            outputs: json!({
                "schemaVersion": 1,
                "fingerprint": report.get("fingerprint"),
                "checkedAt": report.get("checkedAt"),
                "photoCount": images.len(),
                "availablePhotoCount": images.iter().filter(|image| image.get("available").and_then(Value::as_bool) == Some(true)).count(),
                "images": images,
            }),
            error: None,
            created_at_ms: completed_at_ms,
            started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(duration_ms.max(0)),
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_record(&operation)?;
            Ok((
                database.list_operations(project_id)?,
                database.list_artifacts(project_id)?,
            ))
        }) {
            Ok((operations, artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = artifacts;
            }
            Err(error) => {
                self.vectorize.error = Some(format!(
                    "Images inspectées, mais l’opération n’a pas été inscrite dans Opérations et résultats : {error}"
                ))
            }
        }
    }

    pub(super) fn process_vectorize_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "vectorize.preflight" | "vectorize.run" | "vectorize.export"
        ) {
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
        if run_id.is_empty() || !self.vectorize.registered_runs.insert(run_id.to_owned()) {
            return;
        }
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_title = inputs
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let expected_revision = inputs
            .get("expectedRevision")
            .and_then(Value::as_str)
            .and_then(|value| value.parse::<i64>().ok());
        let profile = inputs
            .get("profile")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let source_media_id = inputs
            .get("sourceMediaId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let prompt = inputs
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id);
        let link_matches = active.is_some_and(|project| {
            project.draft_id.as_deref() == Some(draft_id.as_str())
                && project.title == project_title
                && project.capcut_title.as_deref() == Some(project.title.as_str())
                && Some(project.current_revision) == expected_revision
        });
        let receipt = run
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
                    .and_then(|line| serde_json::from_str::<Value>(line).ok())
            })
            .and_then(|value| {
                if value.get("format").and_then(Value::as_str)
                    != Some("track-content-vectorize-result-pointer-v1")
                {
                    return Some(value);
                }
                if value.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || value.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || value.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                {
                    return None;
                }
                let path =
                    local_desktop_artifact_path(value.get("receiptPath").and_then(Value::as_str)?)
                        .ok()?;
                let bytes = std::fs::read(path).ok()?;
                if bytes.len() > 64 * 1024 {
                    return None;
                }
                serde_json::from_slice::<Value>(&bytes).ok()
            });
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let mut operation_status = if status == "completed" {
            "completed"
        } else {
            "failed"
        };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let mut artifacts = Vec::new();

        if status == "completed" && !link_matches {
            operation_status = "failed";
            operation_error = Some(
                "Le projet actif ou sa liaison CapCut a changé pendant Vectorize; résultat rejeté."
                    .to_owned(),
            );
        }
        if status == "completed" && receipt.is_none() {
            operation_status = "failed";
            operation_error =
                Some("La commande Vectorize s’est terminée sans reçu JSON vérifiable.".to_owned());
        }
        if let Some(receipt) = receipt
            .as_ref()
            .filter(|_| status == "completed" && operation_status != "failed")
        {
            if script_id == "vectorize.preflight" {
                let expected_prompt_hash = format!("{:x}", Sha256::digest(prompt.as_bytes()));
                let valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-vectorize-preflight-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str)
                        == Some(project_id.as_str())
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                    && receipt.get("projectTitle").and_then(Value::as_str) == Some(project_title)
                    && receipt.get("expectedRevision").and_then(Value::as_i64) == expected_revision
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id)
                    && receipt.get("profile").and_then(Value::as_str) == Some(profile)
                    && receipt.get("promptSha256").and_then(Value::as_str)
                        == Some(expected_prompt_hash.as_str());
                if !valid {
                    operation_status = "failed";
                    operation_error = Some(
                        "Le préflight Vectorize ne correspond pas aux paramètres Desktop affichés."
                            .to_owned(),
                    );
                }
            } else if script_id == "vectorize.run" {
                let expected_prompt_hash = format!("{:x}", Sha256::digest(prompt.as_bytes()));
                let job_id = receipt
                    .get("jobId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let source_name = match receipt.get("sourceMimeType").and_then(Value::as_str) {
                    Some("image/jpeg") => "source.jpg",
                    Some("image/webp") => "source.webp",
                    _ => "source.png",
                };
                let expected_names: BTreeSet<String> = [
                    source_name,
                    "traced.svg",
                    "cleaned.svg",
                    "optimized.svg",
                    "output.mp4",
                    "report.json",
                ]
                .into_iter()
                .map(str::to_owned)
                .chain((1..=9).map(|index| format!("pose-{index}.png")))
                .collect();
                let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()));
                let expected_directory = crate::desktop_data::local_root_os()
                    .map(PathBuf::from)
                    .map(|root| {
                        root.join("TrackContent")
                            .join("Desktop")
                            .join("artifacts")
                            .join("vectorize")
                            .join(&project_key[..24])
                            .join(job_id)
                    });
                let expected_directory = expected_directory
                    .as_ref()
                    .and_then(|path| path.canonicalize().ok());
                let receipt_directory = receipt
                    .get("resultDirectory")
                    .and_then(Value::as_str)
                    .and_then(|path| PathBuf::from(path).canonicalize().ok());
                let result_directory_matches =
                    expected_directory.is_some() && expected_directory == receipt_directory;
                let mut seen = BTreeSet::new();
                let output_items = receipt.get("artifacts").and_then(Value::as_array);
                let identity_valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-vectorize-result-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("status").and_then(Value::as_str) == Some("completed")
                    && receipt.get("projectId").and_then(Value::as_str)
                        == Some(project_id.as_str())
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                    && receipt.get("projectTitle").and_then(Value::as_str) == Some(project_title)
                    && receipt.get("expectedRevision").and_then(Value::as_i64) == expected_revision
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id)
                    && matches!(
                        receipt.get("sourceMimeType").and_then(Value::as_str),
                        Some("image/png" | "image/jpeg" | "image/webp")
                    )
                    && receipt.get("profile").and_then(Value::as_str) == Some(profile)
                    && receipt.get("prompt").and_then(Value::as_str) == Some(prompt)
                    && receipt.get("promptSha256").and_then(Value::as_str)
                        == Some(expected_prompt_hash.as_str())
                    && job_id.len() == 36
                    && job_id
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
                    && receipt
                        .get("sourceSha256")
                        .and_then(Value::as_str)
                        .is_some_and(|hash| {
                            hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                        })
                    && result_directory_matches;
                if !identity_valid
                    || output_items.is_none_or(|items| items.len() != expected_names.len())
                {
                    operation_status = "failed";
                    operation_error = Some("Le reçu Vectorize est incomplet ou n’est pas rattaché au projet, au brouillon, au profil et au prompt actifs.".to_owned());
                } else if let (Some(items), Some(expected_directory)) =
                    (output_items, expected_directory.as_ref())
                {
                    for (index, item) in items.iter().enumerate() {
                        if operation_status == "failed" {
                            break;
                        }
                        let storage_ref = item
                            .get("storageRef")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let name = item.get("name").and_then(Value::as_str).unwrap_or_default();
                        let artifact_path = match local_desktop_artifact_path(storage_ref) {
                            Ok(path) => path,
                            Err(error) => {
                                operation_error = Some(error);
                                operation_status = "failed";
                                break;
                            }
                        };
                        let expected_kind = if name.ends_with(".mp4") {
                            "video"
                        } else if name.ends_with(".svg") {
                            "vector"
                        } else if [".png", ".jpg", ".webp"]
                            .iter()
                            .any(|extension| name.ends_with(extension))
                        {
                            "image"
                        } else {
                            "report"
                        };
                        let expected_mime = if name.ends_with(".mp4") {
                            "video/mp4"
                        } else if name.ends_with(".svg") {
                            "image/svg+xml"
                        } else if name.ends_with(".jpg") {
                            "image/jpeg"
                        } else if name.ends_with(".webp") {
                            "image/webp"
                        } else if name.ends_with(".png") {
                            "image/png"
                        } else {
                            "application/json"
                        };
                        if !expected_names.contains(name)
                            || !seen.insert(name.to_owned())
                            || artifact_path.parent() != Some(expected_directory.as_path())
                            || artifact_path.file_name().and_then(|value| value.to_str())
                                != Some(name)
                            || item.get("kind").and_then(Value::as_str) != Some(expected_kind)
                            || item.get("mimeType").and_then(Value::as_str) != Some(expected_mime)
                        {
                            operation_error = Some(format!(
                                "L’artefact Vectorize {} est hors du dossier attendu ou possède un type inattendu.",
                                index + 1
                            ));
                            operation_status = "failed";
                            break;
                        }
                        let bytes = match std::fs::read(&artifact_path) {
                            Ok(bytes) => bytes,
                            Err(error) => {
                                operation_error = Some(format!(
                                    "Impossible de lire la sortie Vectorize {} : {error}",
                                    index + 1
                                ));
                                operation_status = "failed";
                                break;
                            }
                        };
                        let actual_sha = format!("{:x}", Sha256::digest(&bytes));
                        if item.get("sizeBytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
                            || item.get("sha256").and_then(Value::as_str)
                                != Some(actual_sha.as_str())
                            || (name.starts_with("source.")
                                && receipt.get("sourceSha256").and_then(Value::as_str)
                                    != Some(actual_sha.as_str()))
                        {
                            operation_error = Some(format!(
                                "La taille ou l’empreinte de l’artefact Vectorize {} ne correspond pas au reçu.",
                                index + 1
                            ));
                            operation_status = "failed";
                            break;
                        }
                        artifacts.push(ArtifactRecord {
                            artifact_id: format!("vectorize-{job_id}-{index}"), project_id: project_id.clone(), tool_id: "vectorize".to_owned(),
                            kind: expected_kind.to_owned(), name: name.to_owned(), mime_type: expected_mime.to_owned(),
                            storage_ref: artifact_path.to_string_lossy().into_owned(), sha256: actual_sha, prompt: Some(prompt.to_owned()),
                            metadata: json!({"jobId": job_id, "profile": profile, "sourceMediaId": source_media_id, "sizeBytes": bytes.len()}),
                            created_at_ms, updated_at_ms: created_at_ms,
                        });
                    }
                    if operation_status != "failed" && seen != expected_names {
                        operation_status = "failed";
                        operation_error = Some("Le rendu Vectorize n’a pas livré les six fichiers de chaîne et les neuf poses attendues.".to_owned());
                        artifacts.clear();
                    }
                }
            } else if receipt.get("format").and_then(Value::as_str)
                != Some("track-content-vectorize-capcut-export-v1")
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || receipt.get("projectTitle").and_then(Value::as_str) != Some(project_title)
                || receipt.get("expectedRevision").and_then(Value::as_i64) != expected_revision
                || receipt.get("jobId").and_then(Value::as_str)
                    != inputs.get("jobId").and_then(Value::as_str)
            {
                operation_status = "failed";
                operation_error = Some("Le reçu d’export CapCut Vectorize ne correspond pas à la liaison Desktop active.".to_owned());
            }
        }

        let operation = OperationRecord {
            operation_id: format!("vectorize-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "vectorize".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id, "profile": profile, "sourceMediaId": source_media_id}),
            inputs,
            outputs: receipt.clone().unwrap_or(Value::Null),
            error: operation_error.clone(),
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
            Ok((operations, registered_artifacts)) => {
                if project_id == self.shell.project_id {
                    self.shell.operations = operations;
                    self.shell.artifacts = registered_artifacts;
                    if let Some(receipt) = receipt.as_ref() {
                        match script_id {
                            "vectorize.preflight" if operation_status == "completed" => {
                                self.vectorize.preflight = Some(receipt.clone());
                                self.vectorize.notice = Some(
                                    if receipt.get("ready").and_then(Value::as_bool) == Some(true) {
                                        "Précontrôle Vectorize prêt; le rendu reste soumis à confirmation Desktop.".to_owned()
                                    } else {
                                        "Le précontrôle Vectorize a trouvé des blocages; aucun rendu n’a démarré.".to_owned()
                                    },
                                );
                            }
                            "vectorize.run" if operation_status == "completed" => {
                                if self.artifacts.image_project == project_id
                                    && self.artifacts.image_preview_tool_id == "vectorize"
                                    && self
                                        .artifacts
                                        .image_preview
                                        .as_ref()
                                        .is_some_and(|(name, _)| name == "optimized.svg")
                                {
                                    self.artifacts.image_preview = None;
                                    self.artifacts.image_project.clear();
                                    self.artifacts.image_preview_artifact_id.clear();
                                    self.artifacts.image_preview_tool_id.clear();
                                }
                                self.vectorize.job_id = receipt
                                    .get("jobId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_owned();
                                self.vectorize.result = Some(receipt.clone());
                                self.vectorize.notice = Some("SVG, MP4 et images de référence vérifiés puis inscrits dans Opérations et résultats.".to_owned());
                            }
                            "vectorize.export" if operation_status == "completed" => {
                                let created =
                                    receipt.pointer("/result/created").and_then(Value::as_bool)
                                        == Some(true);
                                self.vectorize.notice = Some(if created {
                                    "Nouvelle piste Vectorize ajoutée et vérifiée; les pistes existantes restent intactes.".to_owned()
                                } else {
                                    "La piste Vectorize existe déjà; l’export idempotent n’a rien ajouté.".to_owned()
                                });
                            }
                            _ => {}
                        }
                    }
                    self.vectorize.error = operation_error;
                }
            }
            Err(error) => {
                if let Ok(mut database) = Database::open() {
                    let mut failed = operation.clone();
                    failed.status = "failed".to_owned();
                    failed.error = Some(format!(
                        "Résultat Vectorize non inscrit dans SQLite : {error}"
                    ));
                    let _ = database.save_operation_record(&failed);
                }
                if project_id == self.shell.project_id {
                    self.vectorize.error = Some(format!(
                        "Le résultat Vectorize n’a pas été inscrit dans Opérations et résultats : {error}"
                    ));
                }
            }
        }
    }

    pub(super) fn process_audacity_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("audacity.") {
            return;
        }
        let script_status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(script_status, "queued" | "running") {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run_id.is_empty() || project_id.is_empty() || project_id == "desktop-global" {
            return;
        }
        let operation_id = format!("audacity-agent-{run_id}");
        match Database::open()
            .and_then(|database| database.has_operation(&operation_id, project_id, "audio"))
        {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                self.shell.error = Some(format!(
                    "Impossible de vérifier l’historique du résultat Audacity : {error}"
                ));
                return;
            }
        }

        let mut operation_status = if script_status == "completed" {
            "completed"
        } else {
            script_status
        };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let mut output = if script_status == "completed" {
            script_stdout_json(run)
        } else {
            None
        };
        if script_status == "completed" && output.is_none() {
            operation_status = "failed";
            operation_error = Some(
                "L’action Audacity s’est terminée sans résultat JSON structuré vérifiable."
                    .to_owned(),
            );
        }
        if let Some(operation_id) = output
            .as_ref()
            .and_then(|result| result.get("operationId"))
            .and_then(Value::as_str)
        {
            match Database::open()
                .and_then(|database| database.has_operation(operation_id, project_id, "audio"))
            {
                Ok(true) => {
                    match Database::open().and_then(|database| {
                        Ok((
                            database.list_operations(project_id)?,
                            database.list_artifacts(project_id)?,
                        ))
                    }) {
                        Ok((operations, artifacts)) => {
                            self.shell.operations = operations;
                            self.shell.artifacts = artifacts;
                        }
                        Err(error) => {
                            self.shell.error = Some(format!(
                                "L’action Audacity a été journalisée, mais l’historique SQLite ne se recharge pas : {error}"
                            ))
                        }
                    }
                    return;
                }
                Ok(false) => {}
                Err(error) => {
                    self.shell.error = Some(format!(
                        "Impossible de vérifier l’opération Audacity {operation_id} : {error}"
                    ));
                    return;
                }
            }
        }
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_else(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
                    .unwrap_or_default()
            });
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let mut artifacts = Vec::new();

        if operation_status == "completed" && script_id == "audacity.run-files" {
            let files = output
                .as_ref()
                .and_then(|result| result.get("files"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for item in files
                .iter()
                .filter(|item| item.get("available").and_then(Value::as_bool) == Some(true))
            {
                let Some(kind) = item.get("kind").and_then(Value::as_str) else {
                    operation_status = "failed";
                    operation_error =
                        Some("Une sortie du run Audacity n’a pas de type d’artefact.".to_owned());
                    break;
                };
                let Some(name) = item.get("name").and_then(Value::as_str) else {
                    operation_status = "failed";
                    operation_error =
                        Some("Une sortie du run Audacity n’a pas de nom de fichier.".to_owned());
                    break;
                };
                let Some(storage_ref) = item.get("storageRef").and_then(Value::as_str) else {
                    operation_status = "failed";
                    operation_error = Some(format!(
                        "Le fichier Audacity {name} n’a pas de référence Desktop."
                    ));
                    break;
                };
                let file_path = match local_desktop_artifact_path(storage_ref) {
                    Ok(path) if path.file_name().and_then(|value| value.to_str()) == Some(name) => {
                        path
                    }
                    Ok(_) => {
                        operation_status = "failed";
                        operation_error = Some(format!(
                            "Le chemin du fichier Audacity {name} ne correspond pas à son nom déclaré."
                        ));
                        break;
                    }
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(format!("Résultat Audacity ignoré : {error}"));
                        break;
                    }
                };
                let mut file = match std::fs::File::open(&file_path) {
                    Ok(file) => file,
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(format!(
                            "Impossible de lire le résultat Audacity {name} : {error}"
                        ));
                        break;
                    }
                };
                let mut digest = Sha256::new();
                let mut buffer = [0u8; 64 * 1024];
                loop {
                    match file.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(count) => digest.update(&buffer[..count]),
                        Err(error) => {
                            operation_status = "failed";
                            operation_error = Some(format!(
                                "Lecture interrompue pendant la vérification de {name} : {error}"
                            ));
                            break;
                        }
                    }
                }
                if operation_status != "completed" {
                    break;
                }
                let actual_sha = format!("{:x}", digest.finalize());
                let expected_sha = item
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let size_bytes = match std::fs::metadata(&file_path) {
                    Ok(metadata) => metadata.len(),
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(format!(
                            "Métadonnées du fichier Audacity {name} indisponibles : {error}"
                        ));
                        break;
                    }
                };
                if actual_sha != expected_sha
                    || item.get("sizeBytes").and_then(Value::as_u64) != Some(size_bytes)
                {
                    operation_status = "failed";
                    operation_error = Some(format!(
                        "L’empreinte ou la taille du fichier Audacity {name} ne correspond pas au catalogue reçu."
                    ));
                    break;
                }
                let mime_type = item
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("application/octet-stream")
                    .to_owned();
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("audacity-agent-{run_id}-{kind}"), project_id: project_id.to_owned(), tool_id: "audio".to_owned(),
                    kind: kind.to_owned(), name: name.to_owned(), mime_type, storage_ref: file_path.display().to_string(), sha256: actual_sha,
                    prompt: None, metadata: json!({ "agentRunId": run_id, "runId": output.as_ref().and_then(|result| result.get("runId")), "sizeBytes": size_bytes }),
                    created_at_ms, updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                });
            }
        }
        if operation_status != "completed" {
            artifacts.clear();
        }
        let output = output.take().unwrap_or_else(|| {
            json!({
                "schemaVersion": 1, "scriptId": script_id, "status": script_status,
                "logs": run.get("logs").cloned().unwrap_or_else(|| json!([])),
            })
        });
        let project = match Database::open().and_then(|database| {
            database.list_projects().map(|projects| {
                projects
                    .into_iter()
                    .find(|project| project.project_id == project_id)
            })
        }) {
            Ok(Some(project)) => project,
            Ok(None) => {
                self.shell.error = Some(format!(
                    "Projet {project_id} introuvable : le résultat Audacity n’a pas pu être enregistré."
                ));
                return;
            }
            Err(error) => {
                self.shell.error = Some(format!(
                    "Impossible de vérifier le projet du résultat Audacity : {error}"
                ));
                return;
            }
        };
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.to_owned(),
            draft_id: project.draft_id,
            tool_id: "audio".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({ "scriptId": script_id }),
            inputs: run.get("inputs").cloned().unwrap_or_else(|| json!({})),
            outputs: output,
            error: operation_error.clone(),
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(started, completed)| completed.saturating_sub(started).max(0)),
        };
        let saved = Database::open().and_then(|mut database| {
            if artifacts.is_empty() {
                database.save_operation_record(&operation)?;
            } else {
                database.save_operation_and_artifacts(&operation, &artifacts)?;
            }
            Ok((
                database.list_operations(project_id)?,
                database.list_artifacts(project_id)?,
            ))
        });
        match saved {
            Ok((operations, saved_artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = saved_artifacts;
                if self.shell.project_id == project_id {
                    self.shell.error = operation_error.clone();
                    if operation_status == "completed" {
                        self.shell.notice = Some(format!(
                            "Résultat Audacity inscrit dans Opérations et résultats : {}.",
                            operation.operation_id
                        ));
                    }
                }
            }
            Err(error) => {
                self.shell.error = Some(format!(
                    "L’action Audacity est terminée, mais son opération ou ses artefacts n’ont pas été inscrits dans Desktop : {error}"
                ))
            }
        }
    }

    fn load_vectorize_preview(&mut self, ctx: &egui::Context) {
        if self
            .vectorize
            .preview
            .as_ref()
            .is_some_and(|(media_id, _)| media_id == &self.vectorize.selected_media_id)
        {
            return;
        }
        let Some(image) = self
            .vectorize
            .sources_report
            .as_ref()
            .and_then(|report| report.get("images"))
            .and_then(Value::as_array)
            .and_then(|images| {
                images.iter().find(|image| {
                    image.get("mediaId").and_then(Value::as_str)
                        == Some(self.vectorize.selected_media_id.as_str())
                })
            })
        else {
            return;
        };
        if image.get("kind").and_then(Value::as_str) != Some("photo")
            || image.get("available").and_then(Value::as_bool) != Some(true)
        {
            self.vectorize.error =
                Some("Cette image CapCut n’est pas disponible pour l’aperçu.".to_owned());
            return;
        }
        let Some(path) = image.get("path").and_then(Value::as_str).map(PathBuf::from) else {
            return;
        };
        let decoded = (|| -> Result<image::DynamicImage, String> {
            let reader = image::ImageReader::open(&path)
                .map_err(|error| format!("Impossible d’ouvrir l’image CapCut : {error}"))?
                .with_guessed_format()
                .map_err(|error| format!("Format d’image CapCut illisible : {error}"))?;
            let (width, height) = reader
                .into_dimensions()
                .map_err(|error| format!("Dimensions d’image CapCut illisibles : {error}"))?;
            if width == 0
                || height == 0
                || u64::from(width).saturating_mul(u64::from(height)) > 24_000_000
            {
                return Err(
                    "L’image dépasse la limite de 24 millions de pixels pour l’aperçu Desktop."
                        .to_owned(),
                );
            }
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Impossible de lire l’image CapCut : {error}"))?;
            if bytes.len() > 10 * 1024 * 1024 {
                return Err("L’image dépasse la limite d’aperçu de 10 Mio.".to_owned());
            }
            image::load_from_memory(&bytes)
                .map_err(|error| format!("Image CapCut invalide : {error}"))
        })();
        let decoded = match decoded {
            Ok(decoded) => decoded.to_rgba8(),
            Err(error) => {
                self.vectorize.error = Some(error);
                return;
            }
        };
        let size = [decoded.width() as usize, decoded.height() as usize];
        let texture_image = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(
            format!("vectorize-source-{}", self.vectorize.selected_media_id),
            texture_image,
            egui::TextureOptions::LINEAR,
        );
        self.vectorize.preview = Some((self.vectorize.selected_media_id.clone(), texture));
        self.vectorize.error = None;
    }

    fn refresh_vectorize_progress(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.as_ref() else {
            return;
        };
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run.get("scriptId").and_then(Value::as_str) != Some("vectorize.run")
            || !run_id.starts_with("agent-run-")
            || project_id != self.shell.project_id
        {
            return;
        }
        if self
            .vectorize
            .progress
            .as_ref()
            .and_then(|value| value.get("runId"))
            .and_then(Value::as_str)
            != Some(run_id)
        {
            self.vectorize.progress = None;
        }
        if Instant::now() < self.vectorize.progress_poll_at {
            return;
        }
        self.vectorize.progress_poll_at = Instant::now() + Duration::from_millis(400);
        ctx.request_repaint_after(Duration::from_millis(400));
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            return;
        };
        let desktop_root = local_app_data.join("TrackContent").join("Desktop");
        let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
        let progress_path = desktop_root
            .join("agent-progress")
            .join("vectorize")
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
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        if value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
            && value.get("toolId").and_then(Value::as_str) == Some("vectorize")
            && value.get("projectId").and_then(Value::as_str) == Some(project_id)
            && value.get("draftId").and_then(Value::as_str)
                == inputs.get("draftId").and_then(Value::as_str)
            && value.get("expectedRevision").and_then(Value::as_i64)
                == inputs
                    .get("expectedRevision")
                    .and_then(Value::as_str)
                    .and_then(|text| text.parse::<i64>().ok())
            && value.get("runId").and_then(Value::as_str) == Some(run_id)
            && value.get("sourceMediaId").and_then(Value::as_str)
                == inputs.get("sourceMediaId").and_then(Value::as_str)
            && value.get("profile").and_then(Value::as_str)
                == inputs.get("profile").and_then(Value::as_str)
        {
            self.vectorize.progress = Some(value);
        }
    }

    pub(super) fn vectorize_module_screen(&mut self, ui: &mut egui::Ui) {
        self.refresh_vectorize_progress(ui.ctx());
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let context_key = active
            .as_ref()
            .map(|project| {
                format!(
                    "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
                    project.project_id,
                    project.draft_id.as_deref().unwrap_or_default(),
                    project.title,
                    project.capcut_title.as_deref().unwrap_or_default(),
                    project.current_revision
                )
            })
            .unwrap_or_else(|| self.shell.project_id.clone());
        if self.vectorize.loaded_project_id != context_key {
            self.vectorize.loaded_project_id = context_key;
            self.vectorize.sources_report = None;
            self.vectorize.selected_media_id.clear();
            self.vectorize.preview = None;
            self.vectorize.error = None;
            self.vectorize.notice = None;
            self.vectorize.preflight = None;
            self.vectorize.job_id.clear();
            self.vectorize.result = None;
            self.vectorize.progress = None;
        }
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && !self.shell.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Vectoriser une illustration");
        ui.label("Choisis une image déjà présente dans le brouillon CapCut lié. L’inspection ne modifie pas le brouillon.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Projet lié").strong());
                ui.label(format!(
                    "projectId : {} · draftId : {}",
                    if self.shell.project_id.is_empty() {
                        "aucun"
                    } else {
                        &self.shell.project_id
                    },
                    if self.shell.draft_id.is_empty() {
                        "aucune liaison"
                    } else {
                        &self.shell.draft_id
                    }
                ));
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            if let Some(project) = &active {
                ui.small(format!(
                    "Titre Studio : {} · titre CapCut : {}",
                    project.title,
                    project.capcut_title.as_deref().unwrap_or("non lié")
                ));
            }
            if !link_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet lié au brouillon CapCut exact et dont les titres Studio/CapCut correspondent.");
            }
        });

        let report = self.vectorize.sources_report.clone();
        let photos = report
            .as_ref()
            .and_then(|report| report.get("images"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
            .cloned()
            .collect::<Vec<_>>();
        let selected_photo = photos.iter().find(|image| {
            image.get("mediaId").and_then(Value::as_str)
                == Some(self.vectorize.selected_media_id.as_str())
        });
        let selected_photo_available = selected_photo
            .is_some_and(|image| image.get("available").and_then(Value::as_bool) == Some(true));
        ui.add_space(8.0);

        let width = ui.available_width();
        if width >= 1060.0 {
            ui.columns(3, |columns| {
                self.render_vectorize_resources(
                    &mut columns[0],
                    link_ready,
                    report.as_ref(),
                    &photos,
                    600.0,
                );
                self.render_vectorize_canvas(&mut columns[1], selected_photo, 600.0);
                self.render_vectorize_inspector(&mut columns[2], selected_photo_available, 600.0);
            });
        } else if width >= 700.0 {
            ui.columns(2, |columns| {
                self.render_vectorize_resources(
                    &mut columns[0],
                    link_ready,
                    report.as_ref(),
                    &photos,
                    380.0,
                );
                self.render_vectorize_canvas(&mut columns[1], selected_photo, 380.0);
            });
            ui.add_space(8.0);
            self.render_vectorize_inspector(ui, selected_photo_available, 0.0);
        } else {
            self.render_vectorize_resources(ui, link_ready, report.as_ref(), &photos, 0.0);
            ui.add_space(8.0);
            self.render_vectorize_canvas(ui, selected_photo, 0.0);
            ui.add_space(8.0);
            self.render_vectorize_inspector(ui, selected_photo_available, 0.0);
        }

        self.render_vectorize_feedback(ui);
        self.render_vectorize_preflight(ui);
        self.render_vectorize_result(ui);
        self.render_vectorize_artifacts(ui);
        self.artifact_video_preview_screen(ui);
    }

    fn render_vectorize_resources(
        &mut self,
        ui: &mut egui::Ui,
        link_ready: bool,
        report: Option<&Value>,
        photos: &[Value],
        min_height: f32,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(min_height);
            ui.label(egui::RichText::new("Ressources").small().strong());
            ui.heading("Images du brouillon");
            if ui
                .add_enabled(
                    link_ready && !self.vectorize.loading,
                    egui::Button::new(if self.vectorize.loading {
                        "Lecture du brouillon…"
                    } else {
                        "Actualiser les images CapCut"
                    }),
                )
                .clicked()
            {
                self.request_vectorize_sources();
            }
            if let Some(report) = report {
                ui.small(format!(
                    "Lecture confirmée : {} · empreinte {}",
                    report
                        .get("checkedAt")
                        .and_then(Value::as_str)
                        .unwrap_or("—"),
                    report
                        .get("fingerprint")
                        .and_then(Value::as_str)
                        .unwrap_or("—")
                ));
                if photos.is_empty() {
                    ui.add_space(12.0);
                    ui.label("Aucune image n’a été trouvée dans les ressources du brouillon lié.");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(520.0)
                        .show(ui, |ui| {
                            for image in photos {
                                let media_id = image
                                    .get("mediaId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default();
                                let file_name = image
                                    .get("fileName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Image sans nom");
                                let available =
                                    image.get("available").and_then(Value::as_bool) == Some(true);
                                let dimensions = match (
                                    image.get("width").and_then(Value::as_u64),
                                    image.get("height").and_then(Value::as_u64),
                                ) {
                                    (Some(width), Some(height)) if width > 0 && height > 0 => {
                                        format!("{width}×{height}")
                                    }
                                    _ => "dimensions inconnues".to_owned(),
                                };
                                let label = format!(
                                    "{file_name} · {dimensions} · {}",
                                    if available {
                                        "disponible"
                                    } else {
                                        "introuvable"
                                    }
                                );
                                if ui
                                    .selectable_label(
                                        self.vectorize.selected_media_id == media_id,
                                        label,
                                    )
                                    .clicked()
                                    && self.vectorize.selected_media_id != media_id
                                {
                                    self.vectorize.selected_media_id = media_id.to_owned();
                                    self.vectorize.preview = None;
                                    self.vectorize.error = None;
                                    self.invalidate_vectorize_preflight();
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui.small_button("Copier le nom").clicked() {
                                        ui.ctx().copy_text(file_name.to_owned());
                                    }
                                    if ui.small_button("Copier l’identifiant").clicked() {
                                        ui.ctx().copy_text(media_id.to_owned());
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        });
                }
            } else {
                ui.add_space(18.0);
                ui.vertical_centered(|ui| {
                    ui.heading("Aucune lecture effectuée");
                    ui.label("Les photos disponibles apparaîtront ici après l’actualisation du brouillon lié.");
                    if !link_ready {
                        ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet lié avant de lire les ressources CapCut.");
                    }
                });
            }
            ui.add_space(6.0);
            ui.small("La source CapCut reste intacte.");
        });
    }

    fn render_vectorize_canvas(
        &mut self,
        ui: &mut egui::Ui,
        selected: Option<&Value>,
        min_height: f32,
    ) {
        let context = ui.ctx().clone();
        if selected.is_some() {
            self.load_vectorize_preview(&context);
        }
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(min_height);
            ui.label(egui::RichText::new("Aperçu").small().strong());
            ui.heading("Source sélectionnée");
            egui::Frame::canvas(ui.style())
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_min_height(if min_height > 0.0 {
                        (min_height - 120.0).max(300.0)
                    } else {
                        250.0
                    });
                    if let Some(selected) = selected {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                selected
                                    .get("fileName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Image sélectionnée"),
                            );
                            if let Some((_, texture)) = &self.vectorize.preview {
                                ui.add(
                                    egui::Image::new((texture.id(), texture.size_vec2()))
                                        .max_width(ui.available_width())
                                        .max_height(520.0),
                                );
                            } else if selected.get("available").and_then(Value::as_bool)
                                != Some(true)
                            {
                                ui.label("Le fichier source est introuvable sur le disque.");
                            } else {
                                ui.label("L’aperçu de l’image n’est pas disponible.");
                            }
                            ui.small(format!(
                                "{} × {} px",
                                selected
                                    .get("width")
                                    .and_then(Value::as_u64)
                                    .map(|value| value.to_string())
                                    .unwrap_or_else(|| "?".to_owned()),
                                selected
                                    .get("height")
                                    .and_then(Value::as_u64)
                                    .map(|value| value.to_string())
                                    .unwrap_or_else(|| "?".to_owned())
                            ));
                        });
                    } else {
                        let stage_height = if min_height > 0.0 {
                            (min_height - 120.0).max(300.0)
                        } else {
                            250.0
                        };
                        ui.add_space((stage_height * 0.5 - 26.0).max(0.0));
                        ui.vertical_centered(|ui| {
                            ui.heading("Aucune image sélectionnée");
                            ui.label("Actualise les ressources, puis sélectionne une photo disponible pour l’afficher ici.");
                        });
                    }
                });
            ui.separator();
            ui.label("L’inspection ne modifie pas le brouillon CapCut.");
        });
    }

    fn render_vectorize_inspector(
        &mut self,
        ui: &mut egui::Ui,
        selected_photo_available: bool,
        min_height: f32,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(min_height);
            ui.label(egui::RichText::new("Inspecteur").small().strong());
            ui.heading("Réglages du traitement");
            let mut settings_changed = false;
            ui.label("Profil");
            egui::ComboBox::from_id_salt("native-vectorize-profile")
                .selected_text(match self.vectorize.profile.as_str() {
                    "personnage-plat" => "Personnage plat",
                    "logo" => "Logo",
                    "noir-et-blanc" => "Noir et blanc",
                    _ => "Illustration couleur",
                })
                .show_ui(ui, |ui| {
                    for (id, label) in [
                        ("illustration-couleur", "Illustration couleur"),
                        ("personnage-plat", "Personnage plat"),
                        ("logo", "Logo"),
                        ("noir-et-blanc", "Noir et blanc"),
                    ] {
                        settings_changed |= ui
                            .selectable_value(&mut self.vectorize.profile, id.to_owned(), label)
                            .changed();
                    }
                });
            ui.label("Prompt associé (facultatif)");
            settings_changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut self.vectorize.prompt)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text("Décris l’illustration, son usage et l’étape de production…"),
                )
                .changed();
            if self.vectorize.prompt.encode_utf16().count() > 600 {
                let mut used = 0;
                self.vectorize.prompt.retain(|character| {
                    let character_units = character.len_utf16();
                    if used + character_units > 600 {
                        return false;
                    }
                    used += character_units;
                    true
                });
                settings_changed = true;
            }
            ui.horizontal_wrapped(|ui| {
                ui.small(format!(
                    "{} / 600 unités",
                    self.vectorize.prompt.encode_utf16().count()
                ));
                if ui.button("Copier le prompt").clicked() {
                    ui.ctx().copy_text(self.vectorize.prompt.clone());
                }
            });
            if settings_changed {
                self.invalidate_vectorize_preflight();
            }
            if !selected_photo_available {
                ui.colored_label(crate::ui_theme::warning(ui), "Sélectionne une photo disponible du brouillon pour lancer le précontrôle Vectorize.");
            }
            self.render_module_action_shortcuts(ui, "vectorize");
        });
    }

    fn render_vectorize_feedback(&self, ui: &mut egui::Ui) {
        if let Some(error) = &self.vectorize.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.vectorize.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(progress) = self.vectorize.progress.as_ref() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Progression du rendu");
                let fraction = progress
                    .get("progress")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0) as f32;
                ui.add(egui::ProgressBar::new(fraction).show_percentage());
                ui.label(
                    progress
                        .get("phase")
                        .and_then(Value::as_str)
                        .unwrap_or("Traitement Vectorize…"),
                );
                let status = progress
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("running");
                ui.small(format!(
                    "État : {status} · job {}",
                    progress
                        .get("jobId")
                        .and_then(Value::as_str)
                        .unwrap_or("en préparation")
                ));
                if let Some(error) = progress
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|error| !error.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
        }
    }

    fn render_vectorize_preflight(&self, ui: &mut egui::Ui) {
        if let Some(preflight) = &self.vectorize.preflight {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Précontrôle local");
                ui.label(
                    if preflight.get("ready").and_then(Value::as_bool) == Some(true) {
                        "Prêt pour un rendu après confirmation Desktop."
                    } else {
                        "Des blocages doivent être résolus avant tout rendu."
                    },
                );
                if let Some(dependencies) = preflight.get("dependencies") {
                    ui.small(format!("Dépendances : {dependencies}"));
                }
                for blocker in preflight
                    .get("blockers")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    ui.colored_label(crate::ui_theme::error(ui), blocker);
                }
                for warning in preflight
                    .get("warnings")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    ui.small(warning);
                }
            });
        }
    }

    fn render_vectorize_result(&mut self, ui: &mut egui::Ui) {
        if let Some(result) = self.vectorize.result.clone() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Dernier rendu Vectorize");
                ui.label(format!(
                    "Job {} · profil {} · {} couleur(s)",
                    result.get("jobId").and_then(Value::as_str).unwrap_or("—"),
                    result.get("profile").and_then(Value::as_str).unwrap_or("—"),
                    result
                        .pointer("/colors/distinctColors")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned())
                ));
                ui.label(format!(
                    "SVG optimisé : {} chemin(s) · MP4 {}×{} · {} s",
                    result
                        .pointer("/optimized/paths")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    result
                        .pointer("/mp4/width")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    result
                        .pointer("/mp4/height")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    result
                        .pointer("/mp4/durationSeconds")
                        .and_then(Value::as_f64)
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "—".to_owned())
                ));
                if let Some(prompt) = result
                    .get("prompt")
                    .and_then(Value::as_str)
                    .filter(|prompt| !prompt.is_empty())
                {
                    ui.label("Prompt du rendu");
                    ui.label(prompt);
                    if ui.button("Copier le prompt du rendu").clicked() {
                        ui.ctx().copy_text(prompt.to_owned());
                    }
                }
                if ui.button("Opérations et résultats >").clicked() {
                    self.shell.screen = Screen::History;
                    self.shell.operations_search = "vectorize".to_owned();
                    self.refresh_operations();
                }
            });
        }
    }

    fn render_vectorize_artifacts(&mut self, ui: &mut egui::Ui) {
        let vectorize_artifacts = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id && artifact.tool_id == "vectorize"
            })
            .cloned()
            .collect::<Vec<_>>();
        let vectorize_has_svg_preview = vectorize_artifacts.iter().any(|artifact| {
            artifact.name == "optimized.svg" && artifact.mime_type == "image/svg+xml"
        });
        if !vectorize_artifacts.is_empty() {
            ui.add_space(8.0);
            ui.heading("Fichiers du projet");
            for artifact in &vectorize_artifacts {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    self.module_artifact_actions(ui, artifact);
                    ui.horizontal_wrapped(|ui| {
                        if artifact.name == "optimized.svg"
                            && artifact.mime_type == "image/svg+xml"
                            && ui
                                .add_enabled(
                                    !self.artifacts.jobs.busy(),
                                    egui::Button::new("Aperçu SVG"),
                                )
                                .clicked()
                        {
                            self.artifacts.image_preview = None;
                            self.artifacts.image_project.clear();
                            self.artifacts.image_preview_artifact_id.clear();
                            self.artifacts.image_preview_tool_id.clear();
                            self.start_artifact_job(artifact, ArtifactAction::Image);
                        }
                        if ui.small_button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(artifact.storage_ref.clone());
                        }
                        if ui.small_button("Afficher le fichier").clicked() {
                            match local_desktop_artifact_path(&artifact.storage_ref) {
                                Ok(path) => self.reveal_desktop_path(&path, true),
                                Err(error) => self.vectorize.error = Some(error),
                            }
                        }
                    });
                });
            }
        }
        if vectorize_has_svg_preview
            && self.artifacts.image_project == self.shell.project_id
            && vectorize_artifacts.iter().any(|artifact| {
                artifact.name == "optimized.svg"
                    && vectorize_preview_matches_artifact(
                        &self.artifacts.image_preview_tool_id,
                        &self.artifacts.image_preview_artifact_id,
                        &artifact.artifact_id,
                    )
            })
            && let Some((_, texture)) = self
                .artifacts
                .image_preview
                .as_ref()
                .filter(|(name, _)| name == "optimized.svg")
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aperçu SVG optimisé");
                ui.add(
                    egui::Image::new((texture.id(), texture.size_vec2()))
                        .max_width(600.0)
                        .max_height(520.0),
                );
            });
        }
    }
}
