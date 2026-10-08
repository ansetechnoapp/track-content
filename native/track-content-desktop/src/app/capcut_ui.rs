//! CapCut audit, transition review, and project editing UI.

use super::{
    ArtifactRecord, BTreeMap, Database, Digest, Instant, OpenOptions, OperationRecord, PathBuf,
    Screen, Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value, Write, egui, format_duration,
    format_timestamp, json, local_desktop_artifact_path, parse_run_timestamp_ms,
    script_stdout_json,
};

impl TrackContentApp {
    fn request_capcut_audit(&mut self) {
        if self.capcut.audit_loading {
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.capcut.audit_error =
                Some("Choisis un projet Desktop avant de lancer l’audit CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        else {
            self.capcut.audit_error =
                Some("Le projet Desktop actif n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || self.shell.draft_id != draft_id
        {
            self.capcut.audit_error = Some("Audit bloqué : le draftId lié et les titres Studio/CapCut doivent correspondre exactement.".to_owned());
            return;
        }
        let Some(bridge) = &self.scripts.bridge else {
            self.capcut.audit_error =
                Some("Le moteur local des adaptateurs CapCut n’est pas disponible.".to_owned());
            return;
        };
        let context = (
            project.project_id.clone(),
            draft_id.to_owned(),
            project.title.clone(),
        );
        self.capcut.audit_report = None;
        self.capcut.audit_report_path = None;
        self.capcut.audit_error = None;
        self.capcut.audit_notice = None;
        self.capcut.audit_loading = true;
        self.capcut.audit_started_at = Some(Instant::now());
        self.capcut.audit_requested_context = Some(context);
        if let Err(error) = bridge.send(json!({
            "id": "capcut.audit",
            "command": "capcut.audit",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            let duration_ms = self
                .capcut
                .audit_started_at
                .take()
                .map(|started| started.elapsed().as_millis().min(i64::MAX as u128) as i64)
                .unwrap_or_default();
            let context = self.capcut.audit_requested_context.take();
            self.capcut.audit_loading = false;
            self.capcut.audit_error = Some(error.clone());
            if let Some(context) = context {
                self.record_capcut_audit_failure(&context, &error, duration_ms);
            }
        }
    }

    pub(super) fn record_capcut_audit_operation(&mut self, report: &Value, duration_ms: i64) {
        let (Some(project_id), Some(draft_id), Some(project_title)) = (
            report.get("projectId").and_then(Value::as_str),
            report.get("draftId").and_then(Value::as_str),
            report.get("projectTitle").and_then(Value::as_str),
        ) else {
            self.capcut.audit_error = Some(
                "Le reçu d’audit n’a pas les identifiants du projet et du brouillon.".to_owned(),
            );
            return;
        };
        let bytes = match serde_json::to_vec_pretty(report) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Impossible de sérialiser le rapport CapCut : {error}"
                ));
                return;
            }
        };
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.capcut.audit_error = Some(
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport CapCut ne peut pas être conservé.".to_owned(),
            );
            return;
        };
        let artifact_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("artifacts")
            .join("capcut");
        if let Err(error) = std::fs::create_dir_all(&artifact_dir) {
            self.capcut.audit_error = Some(format!(
                "Impossible de créer le dossier du rapport CapCut : {error}"
            ));
            return;
        }
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation_id = format!("capcut-audit-{}", uuid::Uuid::new_v4());
        let artifact_id = format!("{operation_id}-report");
        let artifact_path = artifact_dir.join(format!("{artifact_id}.json"));
        let write_result = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&artifact_path)
            .and_then(|mut file| file.write_all(&bytes));
        if let Err(error) = write_result {
            self.capcut.audit_error = Some(format!(
                "Audit terminé, mais le rapport JSON n’a pas pu être écrit : {error}"
            ));
            return;
        }
        let storage_ref = artifact_path.to_string_lossy().into_owned();
        self.capcut.audit_report_path = Some(artifact_path);
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        let summary = report.get("summary").cloned().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.to_owned()),
            tool_id: "capcut".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"action": "audit-transitions", "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id}),
            outputs: json!({"artifactId": artifact_id, "storageRef": storage_ref, "sha256": sha256, "summary": summary}),
            error: None,
            created_at_ms: completed_at_ms.saturating_sub(duration_ms.max(0)),
            started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(duration_ms.max(0)),
        };
        let artifact = ArtifactRecord {
            artifact_id,
            project_id: project_id.to_owned(),
            tool_id: "capcut".to_owned(),
            kind: "report".to_owned(),
            name: format!("{}-audit-transitions.json", project_title),
            mime_type: "application/json".to_owned(),
            storage_ref,
            sha256,
            prompt: None,
            metadata: json!({"action": "audit-transitions", "draftId": draft_id, "projectTitle": project_title, "summary": summary}),
            created_at_ms: completed_at_ms,
            updated_at_ms: completed_at_ms,
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_and_artifact(&operation, &artifact)?;
            Ok((
                database.list_operations(project_id)?,
                database.list_artifacts(project_id)?,
            ))
        }) {
            Ok((operations, artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = artifacts;
                self.capcut.audit_notice =
                    Some("Audit CapCut enregistré dans Opérations et résultats.".to_owned());
            }
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Rapport conservé à {} mais son enregistrement dans Opérations et résultats a échoué : {error}",
                    self.capcut
                        .audit_report_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default()
                ));
            }
        }
    }

    pub(super) fn record_capcut_audit_failure(
        &mut self,
        context: &(String, String, String),
        error: &str,
        duration_ms: i64,
    ) {
        let (project_id, draft_id, project_title) = context;
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("capcut-audit-{}", uuid::Uuid::new_v4()),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "capcut".to_owned(),
            status: "failed".to_owned(),
            settings: json!({"action": "audit-transitions", "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id}),
            outputs: Value::Null,
            error: Some(error.to_owned()),
            created_at_ms: completed_at_ms.saturating_sub(duration_ms.max(0)),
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
            Err(save_error) => {
                self.capcut.audit_error = Some(format!(
                    "{error} L’échec n’a pas pu être inscrit dans Opérations et résultats : {save_error}"
                ))
            }
        }
    }

    pub(super) fn process_capcut_transition_script_result(&mut self, run: &Value) {
        let Some(script_id) = run.get("scriptId").and_then(Value::as_str) else {
            return;
        };
        if !matches!(
            script_id,
            "capcut.transitions-apply"
                | "capcut.transitions-remove-all"
                | "capcut.transitions-restore"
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
        let Some(run_id) = run.get("runId").and_then(Value::as_str) else {
            return;
        };
        let inputs = run.get("inputs").unwrap_or(&Value::Null);
        let project_id = inputs
            .get("projectId")
            .and_then(Value::as_str)
            .or_else(|| run.get("projectId").and_then(Value::as_str))
            .unwrap_or_default();
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let project_title = inputs
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || draft_id.is_empty() || project_title.is_empty() {
            return;
        }
        let operation_id = format!("capcut-transition-{run_id}");
        match Database::open()
            .and_then(|database| database.has_operation(&operation_id, project_id, "capcut"))
        {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Impossible de vérifier l’historique des transitions CapCut : {error}"
                ));
                return;
            }
        }
        let fallback_now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let action = script_id
            .strip_prefix("capcut.transitions-")
            .unwrap_or("unknown");
        let result = if status == "completed" {
            script_stdout_json(run)
        } else {
            None
        };
        let result_matches = result.as_ref().is_some_and(|value| {
            value.get("format").and_then(Value::as_str)
                == Some("track-content-capcut-transition-result-v1")
                && value.get("projectId").and_then(Value::as_str) == Some(project_id)
                && value.get("draftId").and_then(Value::as_str) == Some(draft_id)
                && value.get("projectTitle").and_then(Value::as_str) == Some(project_title)
        });
        let mut record_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let started_at_ms = run
            .get("startedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(fallback_now_ms);
        let completed_at_ms = run
            .get("completedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(fallback_now_ms);
        let mut artifact_path = None;
        let mut artifact = None;
        let mut outputs = Value::Null;
        let mut loaded_report: Option<Value> = None;
        let mut result_verified = false;
        if status == "completed" && !result_matches {
            record_error = Some("L’exécution CapCut est terminée, mais son reçu ne correspond pas au projet et au brouillon liés.".to_owned());
        }
        if result_matches {
            let envelope = result.as_ref().expect("reçu CapCut vérifié");
            let reference = envelope.get("report");
            let storage_ref = reference
                .and_then(|item| item.get("storageRef"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let expected_hash = reference
                .and_then(|item| item.get("sha256"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let expected_size = reference
                .and_then(|item| item.get("sizeBytes"))
                .and_then(Value::as_u64)
                .unwrap_or(u64::MAX);
            let verified = (|| -> Result<(PathBuf, Vec<u8>, Value), String> {
                let path = local_desktop_artifact_path(storage_ref)?;
                let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
                    format!("Impossible de vérifier le rapport CapCut : {error}")
                })?;
                if metadata.file_type().is_symlink()
                    || !metadata.is_file()
                    || metadata.len() != expected_size
                    || metadata.len() > 32 * 1024 * 1024
                {
                    return Err("Le rapport des transitions n’est pas un fichier Desktop ordinaire de la taille annoncée.".to_owned());
                }
                let bytes = std::fs::read(&path).map_err(|error| {
                    format!("Impossible de lire le rapport des transitions : {error}")
                })?;
                let actual_hash = format!("{:x}", Sha256::digest(&bytes));
                if actual_hash != expected_hash {
                    return Err(
                        "L’empreinte SHA-256 du rapport de transitions ne correspond pas au reçu."
                            .to_owned(),
                    );
                }
                let report: Value = serde_json::from_slice(&bytes).map_err(|error| {
                    format!("Le rapport des transitions n’est pas un JSON valide : {error}")
                })?;
                if report.get("format").and_then(Value::as_str)
                    != Some("track-content-capcut-transition-report-v1")
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id)
                    || report.get("draftId").and_then(Value::as_str) != Some(draft_id)
                    || report.get("projectTitle").and_then(Value::as_str) != Some(project_title)
                    || report.get("action").and_then(Value::as_str) != Some(action)
                {
                    return Err("Le rapport détaillé ne correspond pas à l’action ou à la liaison CapCut active.".to_owned());
                }
                Ok((path, bytes, report))
            })();
            match verified {
                Ok((path, bytes, report)) => {
                    let artifact_id = format!("{operation_id}-report");
                    let sha256 = format!("{:x}", Sha256::digest(&bytes));
                    let backup = envelope.get("backup").cloned().unwrap_or(Value::Null);
                    let summary = envelope.get("after").cloned().unwrap_or(Value::Null);
                    let storage_ref = path.to_string_lossy().into_owned();
                    outputs = json!({"artifactId": artifact_id, "storageRef": storage_ref, "sha256": sha256,
                        "backup": backup, "summary": summary});
                    artifact = Some(ArtifactRecord {
                        artifact_id,
                        project_id: project_id.to_owned(),
                        tool_id: "capcut".to_owned(),
                        kind: "report".to_owned(),
                        name: format!("{}-transitions-{action}.json", project_title),
                        mime_type: "application/json".to_owned(),
                        storage_ref,
                        sha256,
                        prompt: None,
                        metadata: json!({"action": action, "draftId": draft_id, "projectTitle": project_title, "backup": backup, "summary": summary}),
                        created_at_ms: completed_at_ms,
                        updated_at_ms: completed_at_ms,
                    });
                    artifact_path = Some(path);
                    loaded_report = Some(report);
                    result_verified = true;
                }
                Err(error) => record_error = Some(error),
            }
        }
        let final_status = match status {
            "cancelled" => "cancelled",
            "completed" if result_verified => "completed",
            _ => "failed",
        };
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.to_owned()),
            tool_id: "capcut".to_owned(),
            status: final_status.to_owned(),
            settings: json!({"action": action, "scriptId": script_id, "explicitDesktopConfirmation": true}),
            inputs: inputs.clone(),
            outputs,
            error: record_error.clone(),
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        let save = Database::open().and_then(|mut database| {
            if let Some(artifact) = artifact.as_ref() {
                database.save_operation_and_artifact(&operation, artifact)?;
            } else {
                database.save_operation_record(&operation)?;
            }
            Ok((
                database.list_operations(project_id)?,
                database.list_artifacts(project_id)?,
            ))
        });
        match save {
            Ok((operations, artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = artifacts;
                if let Some(report) = loaded_report {
                    self.capcut.audit_report = Some(
                        json!({"projectId": project_id, "projectTitle": project_title, "draftId": draft_id,
                        "summary": report.get("afterSummary").cloned().unwrap_or(Value::Null),
                        "audit": report.get("after").cloned().unwrap_or(Value::Null)}),
                    );
                }
                if final_status == "completed" {
                    self.capcut.audit_notice = Some("Action de transitions terminée, vérifiée et enregistrée dans Opérations et résultats.".to_owned());
                } else if let Some(error) = record_error {
                    self.capcut.audit_error = Some(format!(
                        "{error} L’opération est visible dans l’historique."
                    ));
                }
            }
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "L’action CapCut n’a pas pu être inscrite dans SQLite : {error}{}",
                    artifact_path
                        .map(|path| format!(" Rapport conservé à {}.", path.display()))
                        .unwrap_or_default()
                ));
            }
        }
    }

    fn request_capcut_cut_previews(&mut self, cut: u64) {
        if self.capcut.preview_loading {
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.capcut.preview_error =
                Some("Choisis un projet Desktop avant de demander un aperçu CapCut.".to_owned());
            return;
        };
        let draft_id = project.draft_id.clone().unwrap_or_default();
        if draft_id.is_empty()
            || self.shell.draft_id != draft_id
            || project.capcut_title.as_deref() != Some(project.title.as_str())
        {
            self.capcut.preview_error = Some("Aperçu bloqué : le draftId lié et les titres Studio/CapCut doivent correspondre exactement.".to_owned());
            return;
        }
        let started_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        self.capcut.preview_loading = true;
        self.capcut.preview_started_at = Some((Instant::now(), started_at_ms));
        self.capcut.preview_context = Some((
            self.shell.project_id.clone(),
            draft_id.clone(),
            project.title.clone(),
            cut,
        ));
        self.capcut.preview_error = None;
        self.capcut.preview_paths = None;
        self.capcut.preview_textures = None;
        self.send_script_request("capcut.cut.preview", "capcut.cut.preview", json!({
            "project_id": self.shell.project_id, "draft_id": draft_id, "project_title": project.title, "cut": cut,
        }));
    }

    fn capcut_preview_artifact(
        &self,
        result: &Value,
        side: &str,
        project_id: &str,
        cut: u64,
        operation_id: &str,
    ) -> Result<(ArtifactRecord, PathBuf), String> {
        let item = result
            .get(side)
            .ok_or_else(|| format!("Le JPEG {side} manque dans le reçu d’aperçu."))?;
        let path = item
            .get("storageRef")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .ok_or_else(|| format!("La référence du JPEG {side} est absente."))?;
        let size = item
            .get("sizeBytes")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("La taille du JPEG {side} est absente."))?;
        let expected_sha = item
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let root = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); l’aperçu ne peut pas être vérifié.".to_owned()
            })?
            .join("TrackContent/Desktop")
            .canonicalize()
            .map_err(|error| format!("Les données Desktop sont introuvables : {error}"))?;
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("Le JPEG {side} est introuvable : {error}"))?;
        if !canonical.starts_with(root.join("artifacts/capcut/previews")) || !canonical.is_file() {
            return Err(format!(
                "Le JPEG {side} ne se trouve pas dans le stockage d’aperçus CapCut de Desktop."
            ));
        }
        let metadata = std::fs::metadata(&canonical)
            .map_err(|error| format!("Métadonnées du JPEG {side} indisponibles : {error}"))?;
        if size == 0 || size > 10 * 1024 * 1024 || metadata.len() != size {
            return Err(format!(
                "La taille du JPEG {side} ne correspond pas au reçu ou dépasse 10 Mio."
            ));
        }
        let bytes = std::fs::read(&canonical)
            .map_err(|error| format!("Impossible de lire le JPEG {side} : {error}"))?;
        let actual_sha = format!("{:x}", Sha256::digest(&bytes));
        if expected_sha.len() != 64 || actual_sha != expected_sha {
            return Err(format!(
                "L’empreinte SHA-256 du JPEG {side} ne correspond pas au reçu."
            ));
        }
        let decoded = image::load_from_memory(&bytes)
            .map_err(|error| format!("Le JPEG {side} est illisible : {error}"))?;
        let (width, height) = (decoded.width(), decoded.height());
        if width == 0
            || height == 0
            || u64::from(width).saturating_mul(u64::from(height)) > 24_000_000
        {
            return Err(format!(
                "Les dimensions du JPEG {side} dépassent la limite d’aperçu."
            ));
        }
        let record = ArtifactRecord {
            artifact_id: format!("{operation_id}-{side}"),
            project_id: project_id.to_owned(),
            tool_id: "capcut".to_owned(),
            kind: "preview".to_owned(),
            name: format!("raccord-{cut:04}-{side}.jpg"),
            mime_type: "image/jpeg".to_owned(),
            storage_ref: canonical.display().to_string(),
            sha256: actual_sha,
            prompt: None,
            metadata: json!({"action": "preview-cut", "cut": cut, "side": side, "draftId": result.get("draftId"),
                "trackIndex": item.get("trackIndex"), "timeSeconds": item.get("timeSeconds"), "sizeBytes": size}),
            created_at_ms: 0,
            updated_at_ms: 0,
        };
        Ok((record, canonical))
    }

    pub(super) fn record_capcut_preview_failure(
        &mut self,
        context: &(String, String, String, u64),
        error: &str,
        started_at_ms: i64,
    ) {
        let (project_id, draft_id, project_title, cut) = context;
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation = OperationRecord {
            operation_id: format!("capcut-preview-{}", uuid::Uuid::new_v4()),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "capcut".to_owned(),
            status: "failed".to_owned(),
            settings: json!({"action": "preview-cut", "cut": cut, "readOnly": true}),
            inputs: json!({"projectTitle": project_title, "draftId": draft_id, "cut": cut}),
            outputs: Value::Null,
            error: Some(error.to_owned()),
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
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
            Err(save_error) => {
                self.capcut.preview_error = Some(format!(
                    "{error} L’échec de l’aperçu n’a pas pu être inscrit dans l’historique : {save_error}"
                ))
            }
        }
    }

    pub(super) fn record_capcut_preview_result(&mut self, result: &Value) {
        self.capcut.preview_loading = false;
        let context = self.capcut.preview_context.take();
        let started = self.capcut.preview_started_at.take();
        let Some((project_id, draft_id, project_title, cut)) = context else {
            self.capcut.preview_error =
                Some("Le reçu d’aperçu CapCut ne correspond à aucune demande active.".to_owned());
            return;
        };
        let Some((_, started_at_ms)) = started else {
            self.capcut.preview_error =
                Some("L’horodatage de départ de l’aperçu CapCut est absent.".to_owned());
            return;
        };
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let matches = result.get("format").and_then(Value::as_str)
            == Some("track-content-capcut-cut-preview-v1")
            && result.get("projectId").and_then(Value::as_str) == Some(project_id.as_str())
            && result.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
            && result.get("projectTitle").and_then(Value::as_str) == Some(project_title.as_str())
            && result.get("cut").and_then(Value::as_u64) == Some(cut);
        let operation_id = format!("capcut-preview-{}", uuid::Uuid::new_v4());
        let verified = if matches {
            self.capcut_preview_artifact(result, "before", &project_id, cut, &operation_id)
                .and_then(|before| {
                    self.capcut_preview_artifact(result, "after", &project_id, cut, &operation_id)
                        .map(|after| (before, after))
                })
        } else {
            Err("Le reçu d’aperçu ne correspond pas au projet, au brouillon et au raccord demandés.".to_owned())
        };
        match verified {
            Ok(((before, before_path), (after, after_path))) => {
                let track_index = before
                    .metadata
                    .get("trackIndex")
                    .cloned()
                    .unwrap_or(Value::Null);
                let outputs = json!({"cut": cut, "trackIndex": track_index,
                    "before": {"storageRef": before.storage_ref, "sha256": before.sha256, "sizeBytes": before.metadata.get("sizeBytes")},
                    "after": {"storageRef": after.storage_ref, "sha256": after.sha256, "sizeBytes": after.metadata.get("sizeBytes")}});
                let operation = OperationRecord {
                    operation_id: operation_id.clone(),
                    project_id: project_id.clone(),
                    draft_id: Some(draft_id.clone()),
                    tool_id: "capcut".to_owned(),
                    status: "completed".to_owned(),
                    settings: json!({"action": "preview-cut", "cut": cut, "readOnly": true}),
                    inputs: json!({"projectTitle": project_title, "draftId": draft_id, "cut": cut}),
                    outputs,
                    error: None,
                    created_at_ms: started_at_ms,
                    started_at_ms: Some(started_at_ms),
                    completed_at_ms: Some(completed_at_ms),
                    duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
                };
                let mut before = before;
                let mut after = after;
                before.created_at_ms = completed_at_ms;
                before.updated_at_ms = completed_at_ms;
                after.created_at_ms = completed_at_ms;
                after.updated_at_ms = completed_at_ms;
                match Database::open().and_then(|mut database| {
                    database.save_operation_and_artifacts(&operation, &[before, after])?;
                    Ok((
                        database.list_operations(&project_id)?,
                        database.list_artifacts(&project_id)?,
                    ))
                }) {
                    Ok((operations, artifacts)) => {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                        self.capcut.preview_paths = Some((cut, before_path, after_path));
                        self.capcut.preview_textures = None;
                        self.capcut.preview_error = None;
                        self.capcut.audit_notice = Some(format!(
                            "Aperçus avant/après du raccord {cut} créés, vérifiés et enregistrés dans Opérations et résultats."
                        ));
                    }
                    Err(error) => {
                        self.capcut.preview_error = Some(format!(
                            "Les aperçus ont été générés mais leur enregistrement SQLite a échoué : {error}"
                        ));
                        self.record_capcut_preview_failure(
                            &(project_id, draft_id, project_title, cut),
                            &self.capcut.preview_error.clone().unwrap_or_default(),
                            started_at_ms,
                        );
                    }
                }
            }
            Err(error) => {
                self.capcut.preview_error = Some(error.clone());
                self.record_capcut_preview_failure(
                    &(project_id, draft_id, project_title, cut),
                    &error,
                    started_at_ms,
                );
            }
        }
    }

    fn load_capcut_preview_textures(&mut self, ctx: &egui::Context) {
        let Some((cut, before_path, after_path)) = self.capcut.preview_paths.clone() else {
            return;
        };
        if self
            .capcut
            .preview_textures
            .as_ref()
            .is_some_and(|(loaded, _, _)| *loaded == cut)
        {
            return;
        }
        let read_image = |path: &std::path::Path| -> Result<(egui::ColorImage, u32, u32), String> {
            let bytes = std::fs::read(path)
                .map_err(|error| format!("Impossible de lire l’aperçu CapCut : {error}"))?;
            let decoded = image::load_from_memory(&bytes)
                .map_err(|error| format!("Image d’aperçu CapCut illisible : {error}"))?
                .to_rgba8();
            let size = [decoded.width() as usize, decoded.height() as usize];
            Ok((
                egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw()),
                size[0] as u32,
                size[1] as u32,
            ))
        };
        let loaded = read_image(&before_path).and_then(|(before, _, _)| {
            read_image(&after_path).map(|(after, _, _)| (before, after))
        });
        match loaded {
            Ok((before, after)) => {
                self.capcut.preview_textures = Some((
                    cut,
                    ctx.load_texture(
                        format!("capcut-cut-{cut}-before"),
                        before,
                        egui::TextureOptions::LINEAR,
                    ),
                    ctx.load_texture(
                        format!("capcut-cut-{cut}-after"),
                        after,
                        egui::TextureOptions::LINEAR,
                    ),
                ))
            }
            Err(error) => self.capcut.preview_error = Some(error),
        }
    }

    fn capcut_templates_workspace(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Templates personnalisés de transitions").default_open(true).show(ui, |ui| {
            ui.label("Compose une séquence locale de 1 à 24 transitions. L’application passe toujours par le précontrôle puis une confirmation Desktop séparée.");
            let available = self.capcut.audit_report.as_ref()
                .and_then(|report| report.pointer("/audit/availableTransitions"))
                .and_then(Value::as_array).cloned().unwrap_or_default();
            let available = if available.is_empty() {
                crate::capcut_workspace::known_transition_slugs().iter().map(|slug| json!({"slug": slug, "name": slug})).collect::<Vec<_>>()
            } else { available };
            let transition_name = |slug: &str| available.iter()
                .find(|item| item.get("slug").and_then(Value::as_str) == Some(slug))
                .and_then(|item| item.get("name").and_then(Value::as_str)).unwrap_or(slug).to_owned();

            ui.horizontal_wrapped(|ui| {
                if ui.button("Nouveau template").clicked() {
                    self.capcut.editing_template_id.clear();
                    self.capcut.template_name.clear();
                    self.capcut.template_steps = vec!["fondu-panneau".to_owned()];
                    self.capcut.pending_template_delete.clear();
                }
                if ui.button("Importer JSON…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_title("Importer des templates CapCut")
                        .add_filter("JSON", &["json"]).pick_file() {
                        match std::fs::read_to_string(&path).map_err(|error| error.to_string())
                            .and_then(|raw| crate::capcut_workspace::parse_template_file(&raw)) {
                            Ok(imported) => {
                                let mut merged = self.capcut.templates.clone();
                                for item in imported {
                                    if let Some(existing) = merged.iter_mut().find(|existing| existing.id == item.id) { *existing = item; }
                                    else { merged.push(item); }
                                }
                                self.capcut.templates = merged;
                                self.save_capcut_templates();
                            }
                            Err(error) => self.capcut.audit_error = Some(format!("Import de template refusé : {error}")),
                        }
                    }
                }
                if ui.button("Exporter JSON…").clicked() {
                    match crate::capcut_workspace::serialize_template_file(&self.capcut.templates) {
                        Ok(raw) => if let Some(path) = rfd::FileDialog::new().set_title("Exporter les templates CapCut")
                            .set_file_name("capcut-transition-templates.json").save_file() {
                            match std::fs::write(&path, raw.as_bytes()) {
                                Ok(()) => self.capcut.audit_notice = Some(format!("{} template(s) exporté(s) : {}", self.capcut.templates.len(), path.display())),
                                Err(error) => self.capcut.audit_error = Some(format!("Écriture des templates impossible : {error}")),
                            }
                        },
                        Err(error) => self.capcut.audit_error = Some(error),
                    }
                }
            });

            if self.capcut.templates.is_empty() { ui.small("Aucun template personnalisé enregistré sur cet ordinateur."); }
            let templates = self.capcut.templates.clone();
            for template in templates {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(&template.name);
                        ui.label(format!("{} étape(s)", template.steps.len()));
                        if ui.button("Modifier").clicked() { self.edit_capcut_template(&template); }
                        if ui.button("Préparer l’application").clicked() { self.prepare_capcut_template_run(&template); }
                        if self.capcut.pending_template_delete == template.id {
                            if ui.button("Confirmer la suppression").clicked() {
                                self.capcut.templates.retain(|item| item.id != template.id);
                                self.capcut.pending_template_delete.clear();
                                if self.capcut.editing_template_id == template.id {
                                    self.capcut.editing_template_id.clear();
                                    self.capcut.template_name.clear();
                                    self.capcut.template_steps = vec!["fondu-panneau".to_owned()];
                                }
                                self.save_capcut_templates();
                            }
                            if ui.button("Annuler").clicked() { self.capcut.pending_template_delete.clear(); }
                        } else if ui.button("Supprimer…").clicked() { self.capcut.pending_template_delete = template.id.clone(); }
                    });
                    ui.small(template.steps.iter().map(|step| transition_name(step)).collect::<Vec<_>>().join(" -> "));
                });
            }

            ui.separator();
            ui.label(if self.capcut.editing_template_id.is_empty() { "Créer un template" } else { "Modifier un template" });
            ui.horizontal(|ui| {
                ui.label("Nom");
                ui.add(egui::TextEdit::singleline(&mut self.capcut.template_name).desired_width(260.0).hint_text("Ex. Rythme doux"));
                ui.label(format!("{} / 24 transitions", self.capcut.template_steps.len()));
            });
            let mut remove_step = None;
            let current_steps = self.capcut.template_steps.clone();
            for (index, current) in current_steps.into_iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Étape {}", index + 1));
                    let current_name = transition_name(&current);
                    let mut selected = current;
                    egui::ComboBox::from_id_salt(("capcut-template-step", index)).selected_text(current_name).show_ui(ui, |ui| {
                        for transition in &available {
                            let Some(slug) = transition.get("slug").and_then(Value::as_str) else { continue; };
                            let name = transition.get("name").and_then(Value::as_str).unwrap_or(slug);
                            ui.selectable_value(&mut selected, slug.to_owned(), name);
                        }
                    });
                    if selected != self.capcut.template_steps[index] { self.capcut.template_steps[index] = selected; }
                    if ui.add_enabled(self.capcut.template_steps.len() > 1, egui::Button::new("Retirer")).clicked() { remove_step = Some(index); }
                });
            }
            if let Some(index) = remove_step { self.capcut.template_steps.remove(index); }
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(self.capcut.template_steps.len() < 24, egui::Button::new("Ajouter une étape")).clicked() {
                    let slug = self.scripts.inputs.get("transitionSlug").cloned().unwrap_or_else(|| "fondu-panneau".to_owned());
                    self.capcut.template_steps.push(slug);
                }
                if ui.button(if self.capcut.editing_template_id.is_empty() { "Enregistrer le template" } else { "Enregistrer les modifications" }).clicked() {
                    let name = self.capcut.template_name.trim().to_owned();
                    if name.is_empty() || name.chars().count() > 120 {
                        self.capcut.audit_error = Some("Saisis un nom de template de 1 à 120 caractères.".to_owned());
                    } else {
                        let template = crate::capcut_workspace::CapcutTransitionTemplate {
                            id: if self.capcut.editing_template_id.is_empty() { format!("custom-{}", uuid::Uuid::new_v4()) } else { self.capcut.editing_template_id.clone() },
                            name: name.clone(), steps: self.capcut.template_steps.clone(),
                        };
                        if let Some(existing) = self.capcut.templates.iter_mut().find(|item| item.id == template.id) { *existing = template.clone(); }
                        else { self.capcut.templates.push(template.clone()); }
                        self.capcut.editing_template_id = template.id;
                        self.save_capcut_templates();
                    }
                }
            });
        });
    }

    fn ensure_capcut_workspace_loaded(&mut self) {
        if !self.capcut.templates_loaded {
            self.capcut.templates_loaded = true;
            match Database::open()
                .and_then(|database| database.setting_text("capcut_custom_templates"))
            {
                Ok(Some(raw)) => match crate::capcut_workspace::parse_stored_templates(&raw) {
                    Ok(templates) => self.capcut.templates = templates,
                    Err(error) => self.capcut.audit_error = Some(error),
                },
                Ok(None) => {}
                Err(error) => {
                    self.capcut.audit_error = Some(format!(
                        "Impossible de charger les templates CapCut locaux : {error}"
                    ))
                }
            }
        }
        let scope = format!(
            "capcut_cut_notes:{}:{}",
            self.shell.project_id, self.shell.draft_id
        );
        if self.capcut.notes_scope != scope {
            self.capcut.notes_scope = scope.clone();
            self.capcut.cut_notes.clear();
            self.capcut.cut_note.clear();
            self.capcut.cut_selected = 1;
            if !self.shell.project_id.is_empty() && !self.shell.draft_id.is_empty() {
                match Database::open().and_then(|database| database.setting_text(&scope)) {
                    Ok(Some(raw)) => match serde_json::from_str::<BTreeMap<u64, String>>(&raw) {
                        Ok(notes) => self.capcut.cut_notes = notes,
                        Err(error) => {
                            self.capcut.audit_error = Some(format!(
                                "Les remarques CapCut locales sont illisibles : {error}"
                            ))
                        }
                    },
                    Ok(None) => {}
                    Err(error) => {
                        self.capcut.audit_error = Some(format!(
                            "Impossible de charger les remarques CapCut : {error}"
                        ))
                    }
                }
            }
            self.capcut.cut_note = self
                .capcut
                .cut_notes
                .get(&self.capcut.cut_selected)
                .cloned()
                .unwrap_or_default();
        }
    }

    fn save_capcut_templates(&mut self) {
        let templates =
            match crate::capcut_workspace::validate_templates(self.capcut.templates.clone()) {
                Ok(templates) => templates,
                Err(error) => {
                    self.capcut.audit_error = Some(error);
                    return;
                }
            };
        let raw = match serde_json::to_string(&templates) {
            Ok(raw) => raw,
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Impossible de préparer les templates CapCut : {error}"
                ));
                return;
            }
        };
        match Database::open()
            .and_then(|mut database| database.set_setting_text("capcut_custom_templates", &raw))
        {
            Ok(()) => {
                self.capcut.templates = templates;
                self.capcut.audit_error = None;
                self.capcut.audit_notice =
                    Some("Templates CapCut enregistrés sur cet ordinateur.".to_owned());
            }
            Err(error) => {
                self.capcut.audit_error =
                    Some(format!("Les templates n’ont pas été enregistrés : {error}"))
            }
        }
    }

    fn save_capcut_cut_note(&mut self) {
        let cut = self.capcut.cut_selected;
        let value = self.capcut.cut_note.trim().to_owned();
        if value.is_empty() {
            self.capcut.cut_notes.remove(&cut);
        } else {
            self.capcut.cut_notes.insert(cut, value);
        }
        let raw = match serde_json::to_string(&self.capcut.cut_notes) {
            Ok(raw) => raw,
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "Impossible de préparer la remarque CapCut : {error}"
                ));
                return;
            }
        };
        match Database::open()
            .and_then(|mut database| database.set_setting_text(&self.capcut.notes_scope, &raw))
        {
            Ok(()) => {
                self.capcut.audit_error = None;
                self.capcut.audit_notice = Some(format!(
                    "Remarque du raccord {cut} enregistrée pour ce projet et ce brouillon."
                ));
            }
            Err(error) => {
                self.capcut.audit_error = Some(format!(
                    "La remarque du raccord {cut} n’a pas été enregistrée : {error}"
                ))
            }
        }
    }

    fn edit_capcut_template(
        &mut self,
        template: &crate::capcut_workspace::CapcutTransitionTemplate,
    ) {
        self.capcut.editing_template_id = template.id.clone();
        self.capcut.template_name = template.name.clone();
        self.capcut.template_steps = template.steps.clone();
    }

    fn prepare_capcut_template_run(
        &mut self,
        template: &crate::capcut_workspace::CapcutTransitionTemplate,
    ) {
        self.shell.module_action_id = "capcut.transitions-plan".to_owned();
        self.scripts.selected_id = "capcut.transitions-plan".to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("targetAction".to_owned(), "apply".to_owned());
        self.scripts.inputs.insert(
            "transitionSequence".to_owned(),
            serde_json::to_string(&template.steps).unwrap_or_else(|_| "[]".to_owned()),
        );
        self.scripts.plan = None;
        self.capcut.audit_notice = Some(format!(
            "Template « {} » chargé dans le précontrôle. Vérifie le plan puis confirme l’écriture séparément.",
            template.name
        ));
    }

    pub(super) fn capcut_module_screen(&mut self, ui: &mut egui::Ui) {
        self.load_capcut_preview_textures(ui.ctx());
        self.ensure_capcut_workspace_loaded();
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            !self.shell.project_id.is_empty()
                && !self.shell.draft_id.is_empty()
                && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Transitions CapCut");
        ui.label("Audite les raccords et les transitions du brouillon CapCut lié avant de choisir une action de montage.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Projet et brouillon liés").strong());
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    self.shell.project_id.as_str()
                }
            ));
            ui.label(format!(
                "draftId : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    self.shell.draft_id.as_str()
                }
            ));
            if let Some(project) = &active {
                ui.small(format!(
                    "Titre Studio : {} · titre CapCut : {}",
                    project.title,
                    project.capcut_title.as_deref().unwrap_or("non lié")
                ));
            }
            if !link_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "L’audit exige un draftId lié et des titres Studio/CapCut strictement identiques.");
            }
            ui.horizontal(|ui| {
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
                if ui
                    .add_enabled(
                        link_ready && !self.capcut.audit_loading,
                        egui::Button::new(if self.capcut.audit_loading {
                            "Audit en cours…"
                        } else {
                            "Auditer le brouillon lié"
                        }),
                    )
                    .clicked()
                {
                    self.request_capcut_audit();
                }
            });
        });

        if let Some(error) = &self.capcut.audit_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.capcut.audit_notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if self.capcut.audit_loading {
            ui.spinner();
            ui.label("Lecture des miroirs CapCut et calcul de la couverture des raccords…");
        }

        let report = self.capcut.audit_report.clone();
        let report_matches_active = report.as_ref().is_some_and(|report| {
            active.as_ref().is_some_and(|project| {
                report.get("projectId").and_then(Value::as_str) == Some(project.project_id.as_str())
                    && report.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
                    && report.get("projectTitle").and_then(Value::as_str)
                        == Some(project.title.as_str())
            })
        });
        if report.is_some() && !report_matches_active {
            ui.small("Un audit d’un autre projet reste disponible dans Opérations et résultats.");
        }
        if report_matches_active {
            if let Some(report) = report {
                let audit = report.get("audit").cloned().unwrap_or(Value::Null);
                let summary = report.get("summary").cloned().unwrap_or(Value::Null);
                ui.add_space(8.0);
                ui.heading(format!(
                    "{} · audit en lecture seule",
                    summary
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Brouillon CapCut")
                ));
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Durée : {:.2} s",
                        summary
                            .get("duration")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    ));
                    ui.label(format!(
                        "Cadence : {:.2} i/s",
                        summary.get("fps").and_then(Value::as_f64).unwrap_or(0.0)
                    ));
                    ui.label(format!(
                        "Pistes vidéo : {}",
                        summary
                            .get("videoTrackCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    ui.label(format!(
                        "Raccords : {}",
                        summary.get("cutCount").and_then(Value::as_u64).unwrap_or(0)
                    ));
                    ui.label(format!(
                        "Références transition : {}",
                        summary
                            .get("transitionRefCount")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    ui.label(format!(
                        "Miroirs : {}",
                        if summary.get("mirrorsInSync").and_then(Value::as_bool) == Some(true) {
                            "synchronisés"
                        } else {
                            "à vérifier"
                        }
                    ));
                    ui.label(format!(
                        "CapCut : {}",
                        if summary.get("capcutOpen").and_then(Value::as_bool) == Some(true) {
                            "ouvert"
                        } else {
                            "fermé ou non détecté"
                        }
                    ));
                });

                if let Some(guardrails) = audit.get("guardrails").and_then(Value::as_array) {
                    ui.horizontal_wrapped(|ui| {
                        for item in guardrails {
                            let passed = item.get("passed").and_then(Value::as_bool) == Some(true);
                            ui.colored_label(
                                if passed {
                                    crate::ui_theme::success(ui)
                                } else {
                                    crate::ui_theme::warning(ui)
                                },
                                format!(
                                    "{} {}",
                                    if passed { "✓" } else { "!" },
                                    item.get("label")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Contrôle")
                                ),
                            );
                        }
                    });
                }

                egui::CollapsingHeader::new("Couverture par piste vidéo")
                    .default_open(true)
                    .show(ui, |ui| {
                        if let Some(tracks) = audit.get("tracks").and_then(Value::as_array) {
                            egui::Grid::new("native-capcut-audit-tracks")
                                .striped(true)
                                .show(ui, |ui| {
                                    for heading in
                                        ["Piste", "Plans", "Raccords", "Transitions", "Couverture"]
                                    {
                                        ui.strong(heading);
                                    }
                                    ui.end_row();
                                    for track in tracks {
                                        ui.label(
                                            track
                                                .get("name")
                                                .and_then(Value::as_str)
                                                .unwrap_or("Piste vidéo"),
                                        );
                                        ui.label(
                                            track
                                                .get("segmentCount")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                                .to_string(),
                                        );
                                        ui.label(
                                            track
                                                .get("cutCount")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                                .to_string(),
                                        );
                                        ui.label(
                                            track
                                                .get("transitionCount")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                                .to_string(),
                                        );
                                        ui.label(format!(
                                            "{} %",
                                            track
                                                .get("coveragePercent")
                                                .and_then(Value::as_u64)
                                                .unwrap_or(0)
                                        ));
                                        ui.end_row();
                                    }
                                });
                        }
                    });

                egui::CollapsingHeader::new("Transitions détectées et bibliothèque locale").show(
                    ui,
                    |ui| {
                        if let Some(transitions) =
                            audit.get("transitions").and_then(Value::as_array)
                        {
                            for transition in transitions {
                                ui.label(format!(
                                    "{} · {} occurrence(s) · {} · {}",
                                    transition
                                        .get("name")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Transition sans nom"),
                                    transition
                                        .get("occurrences")
                                        .and_then(Value::as_u64)
                                        .unwrap_or(0),
                                    transition
                                        .get("category")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Autre"),
                                    if transition.get("local").and_then(Value::as_bool)
                                        == Some(true)
                                    {
                                        "fichier local"
                                    } else {
                                        "ressource distante ou non résolue"
                                    }
                                ));
                            }
                        }
                        if let Some(categories) =
                            summary.get("categoryCounts").and_then(Value::as_object)
                        {
                            for (category, count) in categories {
                                ui.small(format!("{category} : {}", count.as_u64().unwrap_or(0)));
                            }
                        }
                    },
                );

                egui::CollapsingHeader::new("Raccords détectés et suggestions").show(ui, |ui| {
                    if let Some(cuts) = audit.get("cuts").and_then(Value::as_array) {
                        egui::ScrollArea::vertical()
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for cut in cuts {
                                    let number =
                                        cut.get("number").and_then(Value::as_u64).unwrap_or(0);
                                    let at =
                                        cut.get("atSeconds").and_then(Value::as_f64).unwrap_or(0.0);
                                    let names = cut
                                        .get("transitions")
                                        .and_then(Value::as_array)
                                        .into_iter()
                                        .flatten()
                                        .filter_map(|item| item.get("name").and_then(Value::as_str))
                                        .collect::<Vec<_>>();
                                    ui.label(format!(
                                        "Raccord {number} · {at:.3} s · {}",
                                        if names.is_empty() {
                                            "coupe franche".to_owned()
                                        } else {
                                            names.join(" · ")
                                        }
                                    ));
                                }
                            });
                    }
                    if let Some(suggestions) = audit.get("suggestions").and_then(Value::as_array) {
                        ui.separator();
                        for suggestion in suggestions {
                            ui.label(format!(
                                "{} · adéquation {} % · {} raccord(s)",
                                suggestion
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Suggestion"),
                                suggestion.get("fit").and_then(Value::as_u64).unwrap_or(0),
                                suggestion
                                    .get("cutCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0)
                            ));
                            if let Some(description) =
                                suggestion.get("description").and_then(Value::as_str)
                            {
                                ui.small(description);
                            }
                        }
                    }
                });

                let mut report_text = serde_json::to_string_pretty(&report).unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copier le rapport JSON").clicked() {
                        ui.ctx().copy_text(report_text.clone());
                    }
                    if ui.button("Enregistrer une copie JSON…").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("Enregistrer l’audit CapCut")
                            .set_file_name("capcut-control-audit.json")
                            .save_file()
                        {
                            match std::fs::write(&path, report_text.as_bytes()) {
                                Ok(()) => {
                                    self.capcut.audit_notice =
                                        Some(format!("Rapport JSON exporté : {}", path.display()))
                                }
                                Err(error) => {
                                    self.capcut.audit_error = Some(format!(
                                        "Écriture du rapport CapCut impossible : {error}"
                                    ))
                                }
                            }
                        }
                    }
                    if let Some(path) = self.capcut.audit_report_path.clone() {
                        if ui.button("Ouvrir le rapport enregistré").clicked() {
                            self.reveal_desktop_path(&path, true);
                        }
                    }
                });
                egui::CollapsingHeader::new("Rapport complet JSON").show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(250.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut report_text)
                                    .interactive(false)
                                    .code_editor()
                                    .desired_width(f32::INFINITY),
                            );
                        });
                });
            }
        }

        ui.add_space(10.0);
        if report_matches_active {
            if let Some(audit) = self
                .capcut
                .audit_report
                .as_ref()
                .and_then(|report| report.get("audit"))
            {
                let cuts = audit
                    .get("cuts")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let cut_count = cuts.len() as u64;
                if cut_count > 0 {
                    self.capcut.cut_selected = self.capcut.cut_selected.clamp(1, cut_count);
                    egui::CollapsingHeader::new("Inspecteur des raccords et remarques")
                        .default_open(true)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Raccord sélectionné");
                                if ui
                                    .add_enabled(
                                        self.capcut.cut_selected > 1,
                                        egui::Button::new("Précédent"),
                                    )
                                    .clicked()
                                {
                                    self.capcut.cut_selected -= 1;
                                    self.capcut.cut_note = self
                                        .capcut
                                        .cut_notes
                                        .get(&self.capcut.cut_selected)
                                        .cloned()
                                        .unwrap_or_default();
                                }
                                egui::ComboBox::from_id_salt("native-capcut-selected-cut")
                                    .selected_text(format!(
                                        "Raccord {} / {}",
                                        self.capcut.cut_selected, cut_count
                                    ))
                                    .show_ui(ui, |ui| {
                                        for number in 1..=cut_count {
                                            if ui
                                                .selectable_value(
                                                    &mut self.capcut.cut_selected,
                                                    number,
                                                    format!("Raccord {number:02}"),
                                                )
                                                .changed()
                                            {
                                                self.capcut.cut_note = self
                                                    .capcut
                                                    .cut_notes
                                                    .get(&number)
                                                    .cloned()
                                                    .unwrap_or_default();
                                            }
                                        }
                                    });
                                if ui
                                    .add_enabled(
                                        self.capcut.cut_selected < cut_count,
                                        egui::Button::new("Suivant >"),
                                    )
                                    .clicked()
                                {
                                    self.capcut.cut_selected += 1;
                                    self.capcut.cut_note = self
                                        .capcut
                                        .cut_notes
                                        .get(&self.capcut.cut_selected)
                                        .cloned()
                                        .unwrap_or_default();
                                }
                            });
                            if let Some(cut) = cuts.iter().find(|cut| {
                                cut.get("number").and_then(Value::as_u64)
                                    == Some(self.capcut.cut_selected)
                            }) {
                                ui.label(format!(
                                    "Position : {:.3} s",
                                    cut.get("atSeconds").and_then(Value::as_f64).unwrap_or(0.0)
                                ));
                                let transition_names = cut
                                    .get("transitions")
                                    .and_then(Value::as_array)
                                    .into_iter()
                                    .flatten()
                                    .filter_map(|transition| {
                                        transition.get("name").and_then(Value::as_str)
                                    })
                                    .collect::<Vec<_>>();
                                ui.label(format!(
                                    "Transitions : {}",
                                    if transition_names.is_empty() {
                                        "Coupe franche".to_owned()
                                    } else {
                                        transition_names.join(" · ")
                                    }
                                ));
                                if let Some(tracks) = cut.get("tracks").and_then(Value::as_array) {
                                    egui::Grid::new((
                                        "native-capcut-cut-tracks",
                                        self.capcut.cut_selected,
                                    ))
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for track in tracks {
                                            ui.label(format!(
                                                "Piste {}",
                                                track
                                                    .get("trackIndex")
                                                    .and_then(Value::as_u64)
                                                    .unwrap_or(0)
                                                    + 1
                                            ));
                                            ui.label(format!(
                                                "Avant {:.3} s · après {:.3} s",
                                                track
                                                    .get("leftDuration")
                                                    .and_then(Value::as_f64)
                                                    .unwrap_or(0.0),
                                                track
                                                    .get("rightDuration")
                                                    .and_then(Value::as_f64)
                                                    .unwrap_or(0.0)
                                            ));
                                            ui.end_row();
                                        }
                                    });
                                }
                                if ui
                                    .add_enabled(
                                        !self.capcut.preview_loading,
                                        egui::Button::new(if self.capcut.preview_loading {
                                            "Création des aperçus…"
                                        } else {
                                            "Créer les aperçus avant / après"
                                        }),
                                    )
                                    .clicked()
                                {
                                    self.request_capcut_cut_previews(self.capcut.cut_selected);
                                }
                                if self.capcut.preview_loading {
                                    ui.spinner();
                                }
                                if let Some((preview_cut, before, after)) =
                                    &self.capcut.preview_textures
                                {
                                    if *preview_cut == self.capcut.cut_selected {
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label("Avant");
                                                ui.image((before.id(), egui::vec2(180.0, 110.0)));
                                            });
                                            ui.vertical(|ui| {
                                                ui.label("Après");
                                                ui.image((after.id(), egui::vec2(180.0, 110.0)));
                                            });
                                        });
                                    }
                                }
                                if let Some(error) = &self.capcut.preview_error {
                                    ui.colored_label(crate::ui_theme::error(ui), error);
                                }
                            }
                            ui.label("Remarque locale liée à projectId et draftId");
                            ui.add(
                                egui::TextEdit::multiline(&mut self.capcut.cut_note)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("Ajouter une remarque sur ce raccord…"),
                            );
                            ui.horizontal(|ui| {
                                if ui.button("Enregistrer la remarque").clicked() {
                                    self.save_capcut_cut_note();
                                }
                                if ui.button("Copier la remarque").clicked() {
                                    ui.ctx().copy_text(self.capcut.cut_note.clone());
                                }
                            });
                        });
                }
            }
        }

        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                self.capcut_templates_workspace(ui);
            });
            crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
        ui.heading("Historique CapCut du projet");
        ui.horizontal(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.capcut.history_search)
                    .hint_text("action, identifiant, statut ou erreur…")
                    .desired_width(330.0),
            );
            if ui.button("Actualiser").clicked() {
                self.refresh_operations();
            }
            if ui.button("Opérations et résultats >").clicked() {
                self.shell.screen = Screen::History;
                self.shell.operations_search = "capcut".to_owned();
                self.shell.operations_status = "Tous".to_owned();
                self.refresh_operations();
            }
        });
        let history_query = self.capcut.history_search.trim().to_lowercase();
        let capcut_operations: Vec<OperationRecord> = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id
                    && operation.tool_id == "capcut"
                    && (history_query.is_empty()
                        || operation
                            .operation_id
                            .to_lowercase()
                            .contains(&history_query)
                        || operation.status.to_lowercase().contains(&history_query)
                        || operation
                            .error
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&history_query)
                        || serde_json::to_string(&operation.settings)
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&history_query)
                        || serde_json::to_string(&operation.inputs)
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&history_query)
                        || serde_json::to_string(&operation.outputs)
                            .unwrap_or_default()
                            .to_lowercase()
                            .contains(&history_query))
            })
            .cloned()
            .collect();
        ui.label(format!(
            "{} opération(s) CapCut pour le projet actif",
            capcut_operations.len()
        ));
        if capcut_operations.is_empty() {
            ui.small("Aucune opération CapCut ne correspond à ce filtre. Les échecs d’audit restent visibles ici lorsqu’ils sont enregistrés.");
        }
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .show(ui, |ui| {
                for operation in &capcut_operations {
                    let title = format!(
                        "{} · {} · {}",
                        operation.status,
                        operation.operation_id,
                        format_timestamp(operation.created_at_ms)
                    );
                    egui::CollapsingHeader::new(title)
                        .id_salt(("capcut-operation", &operation.operation_id))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!(
                                    "draftId : {}",
                                    operation.draft_id.as_deref().unwrap_or("aucun")
                                ));
                                if let Some(duration) = operation.duration_ms {
                                    ui.label(format!(
                                        "Durée : {}",
                                        format_duration(duration.max(0) as u64)
                                    ));
                                }
                                if ui.button("Copier l’opération JSON").clicked() {
                                    ui.ctx().copy_text(
                                        serde_json::to_string_pretty(operation).unwrap_or_default(),
                                    );
                                }
                                if ui.button("Copier les sorties").clicked() {
                                    ui.ctx().copy_text(
                                        serde_json::to_string_pretty(&operation.outputs)
                                            .unwrap_or_default(),
                                    );
                                }
                            });
                            if let Some(error) = &operation.error {
                                ui.colored_label(crate::ui_theme::error(ui), error);
                            }
                            ui.label("Réglages et entrées");
                            ui.monospace(format!(
                                "{}\n{}",
                                serde_json::to_string_pretty(&operation.settings)
                                    .unwrap_or_default(),
                                serde_json::to_string_pretty(&operation.inputs).unwrap_or_default()
                            ));
                            ui.label("Sorties");
                            ui.monospace(
                                serde_json::to_string_pretty(&operation.outputs)
                                    .unwrap_or_default(),
                            );
                        });
                }
            });
            });
        });
    }
}
