//! Capture reports, source selection, and capture previews.

use super::{
    ArtifactRecord, Command, Database, Digest, OperationRecord, PathBuf, Screen, TrackContentApp,
    Value, egui, json, parse_run_timestamp_ms,
};

impl TrackContentApp {
    fn ensure_capture_report_loaded(&mut self) {
        let Some(run) = self.scripts.run.clone() else {
            return;
        };
        if run.get("scriptId").and_then(Value::as_str) != Some("video.contact-sheets") {
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty()
            || run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
            || self.capture.loaded_run_id == run_id
        {
            return;
        }
        self.capture.loaded_run_id = run_id;
        self.capture.report = None;
        self.capture.report_path = None;
        self.capture.preview = None;
        self.capture.selected_sheet = 0;
        self.capture.result_error = None;
        self.capture.result_notice = None;
        if run.get("status").and_then(Value::as_str) != Some("completed") {
            return;
        }

        let output = run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|entry| {
                if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
                    return None;
                }
                let parsed: Value =
                    serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
                (parsed.get("format").and_then(Value::as_str)
                    == Some("track-content-contact-sheets-output"))
                .then_some(parsed)
            });
        let Some(output) = output else {
            self.capture.result_error = Some("L’exécution est terminée, mais elle n’a pas enregistré de reçu de planches consultable.".to_owned());
            return;
        };
        let Some(path_text) = output.get("reportPath").and_then(Value::as_str) else {
            self.capture.result_error =
                Some("Le reçu de sortie ne contient pas le chemin du rapport.".to_owned());
            return;
        };
        let report_path = PathBuf::from(path_text);
        if !report_path.is_absolute() {
            self.capture.result_error =
                Some("Le rapport annoncé n’est pas un chemin absolu.".to_owned());
            return;
        }
        let data_root = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .map(|root| {
                root.join("TrackContent")
                    .join("Desktop")
                    .join("artifacts")
                    .join("captures")
            });
        let Some(data_root) = data_root else {
            self.capture.result_error = Some(
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport Desktop ne peut pas être ouvert.".to_owned(),
            );
            return;
        };
        let root = match std::fs::canonicalize(&data_root) {
            Ok(root) => root,
            Err(error) => {
                self.capture.result_error =
                    Some(format!("Dossier des captures inaccessible : {error}"));
                return;
            }
        };
        let canonical_report = match std::fs::canonicalize(&report_path) {
            Ok(path) if path.starts_with(&root) => path,
            Ok(_) => {
                self.capture.result_error = Some(
                    "Le rapport se trouve hors de la bibliothèque de captures Desktop.".to_owned(),
                );
                return;
            }
            Err(error) => {
                self.capture.result_error =
                    Some(format!("Rapport de captures introuvable : {error}"));
                return;
            }
        };
        let report_info = match std::fs::symlink_metadata(&canonical_report) {
            Ok(info)
                if info.is_file()
                    && !info.file_type().is_symlink()
                    && info.len() <= 8 * 1024 * 1024 =>
            {
                info
            }
            Ok(_) => {
                self.capture.result_error = Some(
                    "Le rapport n’est pas un fichier JSON ordinaire de moins de 8 Mio.".to_owned(),
                );
                return;
            }
            Err(error) => {
                self.capture.result_error =
                    Some(format!("Métadonnées du rapport indisponibles : {error}"));
                return;
            }
        };
        let _ = report_info;
        let report_bytes = match std::fs::read(&canonical_report) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.capture.result_error =
                    Some(format!("Lecture du rapport impossible : {error}"));
                return;
            }
        };
        let report: Value = match serde_json::from_slice::<Value>(&report_bytes) {
            Ok(report)
                if report.get("format").and_then(Value::as_str)
                    == Some("track-content-contact-sheets") =>
            {
                report
            }
            _ => {
                self.capture.result_error =
                    Some("Le rapport de captures n’est pas valide.".to_owned());
                return;
            }
        };
        if report.get("sourceFingerprint") != output.get("sourceFingerprint") {
            self.capture.result_error =
                Some("L’empreinte du rapport ne correspond pas au reçu de sortie.".to_owned());
            return;
        }
        let report_directory = canonical_report.parent().unwrap_or(&root);
        let sheets = report.get("sheets").and_then(Value::as_array);
        let Some(sheets) = sheets else {
            self.capture.result_error =
                Some("Le rapport ne contient aucune liste de planches.".to_owned());
            return;
        };
        for sheet in sheets {
            let Some(sheet_text) = sheet.get("path").and_then(Value::as_str) else {
                self.capture.result_error =
                    Some("Une planche n’a pas de chemin de fichier.".to_owned());
                return;
            };
            let sheet_path = PathBuf::from(sheet_text);
            let canonical_sheet = match std::fs::canonicalize(&sheet_path) {
                Ok(path)
                    if path.starts_with(&root)
                        && path.parent() == Some(report_directory)
                        && path.extension().is_some_and(|extension| extension == "jpg") =>
                {
                    path
                }
                Ok(_) => {
                    self.capture.result_error =
                        Some("Une image annoncée sort du dossier du rapport.".to_owned());
                    return;
                }
                Err(error) => {
                    self.capture.result_error =
                        Some(format!("Image de capture introuvable : {error}"));
                    return;
                }
            };
            if let Ok(info) = std::fs::symlink_metadata(canonical_sheet) {
                if !info.is_file() || info.file_type().is_symlink() {
                    self.capture.result_error = Some(
                        "Une image de capture n’est pas un fichier local ordinaire.".to_owned(),
                    );
                    return;
                }
            }
        }
        self.register_capture_result(&report, &canonical_report, &report_bytes, &run);
        self.capture.report_path = Some(canonical_report);
        self.capture.report = Some(report);
    }

    fn register_capture_result(
        &mut self,
        report: &Value,
        report_path: &std::path::Path,
        report_bytes: &[u8],
        run: &Value,
    ) {
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            self.capture.result_notice = Some("Les fichiers sont enregistrés dans la bibliothèque locale; aucun projectId natif actif ne permet de lier le rapport au projet.".to_owned());
            return;
        }
        let Some(cache_key) = report_path
            .parent()
            .and_then(std::path::Path::file_name)
            .and_then(|name| name.to_str())
            .filter(|name| name.len() == 64 && name.bytes().all(|byte| byte.is_ascii_hexdigit()))
        else {
            self.capture.result_error = Some("Le dossier du rapport ne porte pas une empreinte valide; l’artefact projet n’a pas été enregistré.".to_owned());
            return;
        };
        let Some(created_at_ms) = run.get("createdAt").and_then(parse_run_timestamp_ms) else {
            self.capture.result_error = Some("L’horodatage de création du run est illisible; opération et artefact non enregistrés.".to_owned());
            return;
        };
        let Some(completed_at_ms) = run.get("completedAt").and_then(parse_run_timestamp_ms) else {
            self.capture.result_error = Some(
                "L’horodatage de fin du run est illisible; opération et artefact non enregistrés."
                    .to_owned(),
            );
            return;
        };
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let duration_ms = started_at_ms
            .and_then(|started| completed_at_ms.checked_sub(started))
            .filter(|duration| *duration >= 0);
        let sha256 = format!("{:x}", sha2::Sha256::digest(report_bytes));
        let scoped_artifact_key = format!(
            "{:x}",
            sha2::Sha256::digest(format!("{project_id}:{cache_key}").as_bytes())
        );
        let settings = report.get("settings").cloned().unwrap_or_else(|| json!({}));
        let sheets = report
            .get("sheets")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let artifact_id = format!("captures-{scoped_artifact_key}");
        let source_name = report
            .get("source")
            .and_then(|source| source.get("name"))
            .cloned()
            .unwrap_or(Value::Null);
        let operation_id = format!(
            "captures-{}",
            run.get("runId")
                .and_then(Value::as_str)
                .unwrap_or(&cache_key[..16])
        );
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.to_owned(),
            draft_id: self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == project_id)
                .and_then(|project| project.draft_id.clone()),
            tool_id: "captures".to_owned(),
            status: "completed".to_owned(),
            settings: settings.clone(),
            inputs: json!({
                "sourceFingerprint": report.get("sourceFingerprint"),
                "sourceName": source_name,
            }),
            outputs: json!({
                "artifactId": artifact_id,
                "reportPath": report_path.display().to_string(),
                "sheetPaths": sheets.iter().filter_map(|sheet| sheet.get("path").and_then(Value::as_str)).collect::<Vec<_>>(),
                "captureCount": report.get("captureCount"),
                "sheetCount": report.get("sheetCount"),
                "cacheHit": report.get("cacheHit"),
            }),
            error: None,
            created_at_ms,
            started_at_ms,
            completed_at_ms: Some(completed_at_ms),
            duration_ms,
        };
        let metadata = json!({
            "sourceFingerprint": report.get("sourceFingerprint"),
            "source": report.get("source"),
            "settings": settings,
            "captureCount": report.get("captureCount"),
            "sheetCount": report.get("sheetCount"),
            "cacheKey": cache_key,
            "sheetPaths": sheets.iter().filter_map(|sheet| sheet.get("path").and_then(Value::as_str)).collect::<Vec<_>>(),
        });
        let artifact = ArtifactRecord {
            artifact_id,
            project_id: project_id.to_owned(),
            tool_id: "captures".to_owned(),
            kind: "report".to_owned(),
            name: format!("captures-{}.json", &cache_key[..12]),
            mime_type: "application/json".to_owned(),
            storage_ref: report_path.display().to_string(),
            sha256,
            prompt: report
                .get("aiPrompt")
                .and_then(Value::as_str)
                .map(str::to_owned),
            metadata,
            created_at_ms,
            updated_at_ms: completed_at_ms,
        };
        match Database::open().and_then(|mut database| {
            database.save_operation_and_artifact(&operation, &artifact)?;
            let operations = database.list_operations(project_id)?;
            let artifacts = database.list_artifacts(project_id)?;
            Ok((operations, artifacts))
        }) {
            Ok((operations, artifacts)) => {
                self.shell.operations = operations;
                self.shell.artifacts = artifacts;
                self.capture.result_notice = Some(format!(
                    "Opération {} et rapport enregistrés dans SQLite pour le projectId actif.",
                    operation.operation_id
                ));
            }
            Err(error) => {
                self.capture.result_error = Some(format!(
                    "Fichiers conservés sur disque, mais l’enregistrement atomique de l’opération et du rapport dans SQLite a échoué : {error}"
                ));
            }
        }
    }

    pub(super) fn ensure_caption_conversion_result_loaded(&mut self) {
        let Some(run) = self.scripts.run.clone() else {
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
        ) {
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty()
            || run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
            || self.capture.caption_conversion_loaded_run_id == run_id
        {
            return;
        }
        self.capture.caption_conversion_loaded_run_id = run_id;
        self.capture.caption_conversion_result = None;
        self.capture.caption_conversion_report_path = None;
        self.capture.caption_conversion_backup_path = None;
        self.capture.caption_conversion_result_error = None;
        if run.get("status").and_then(Value::as_str) != Some("completed") {
            return;
        }
        let parsed = run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find_map(|entry| {
                if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
                    return None;
                }
                let value: Value =
                    serde_json::from_str(entry.get("message").and_then(Value::as_str)?).ok()?;
                let expected = if script_id == "capcut.caption-conversion-preflight" {
                    "track-content-desktop-capcut-caption-preflight"
                } else {
                    "track-content-desktop-capcut-caption-conversion"
                };
                (value.get("format").and_then(Value::as_str) == Some(expected)).then_some(value)
            });
        let Some(result) = parsed else {
            self.capture.caption_conversion_result_error = Some("Le run est terminé, mais son résultat CapCut ne contient pas le reçu natif attendu.".to_owned());
            return;
        };
        if script_id == "capcut.caption-conversion-preflight" {
            self.capture.caption_conversion_result = Some(result);
            return;
        }
        if result.get("status").and_then(Value::as_str) == Some("already_applied") {
            self.capture.caption_conversion_result = Some(result);
            self.shell.notice = Some("La piste de textes standards existe déjà et son audit confirme l’état idempotent; aucune écriture n’a été relancée.".to_owned());
            return;
        }
        let Some(report_text) = result.get("reportPath").and_then(Value::as_str) else {
            self.capture.caption_conversion_result_error =
                Some("Le reçu de conversion n’annonce aucun rapport local consultable.".to_owned());
            return;
        };
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.capture.caption_conversion_result_error = Some(
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport Desktop ne peut pas être consulté.".to_owned(),
            );
            return;
        };
        let backup_root = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("backups")
            .join("capcut");
        let root = match std::fs::canonicalize(&backup_root) {
            Ok(path) => path,
            Err(error) => {
                self.capture.caption_conversion_result_error = Some(format!(
                    "Dossier des sauvegardes Desktop inaccessible : {error}"
                ));
                return;
            }
        };
        let report_path = match std::fs::canonicalize(report_text) {
            Ok(path)
                if path.starts_with(&root)
                    && path
                        .file_name()
                        .is_some_and(|name| name == "conversion-result.json") =>
            {
                path
            }
            Ok(_) => {
                self.capture.caption_conversion_result_error = Some(
                    "Le rapport de conversion se trouve hors des sauvegardes CapCut Desktop."
                        .to_owned(),
                );
                return;
            }
            Err(error) => {
                self.capture.caption_conversion_result_error =
                    Some(format!("Rapport CapCut introuvable : {error}"));
                return;
            }
        };
        self.capture.caption_conversion_report_path = Some(report_path.clone());
        match std::fs::symlink_metadata(&report_path) {
            Ok(metadata)
                if metadata.is_file()
                    && !metadata.file_type().is_symlink()
                    && metadata.len() <= 4 * 1024 * 1024 => {}
            Ok(_) => {
                self.capture.caption_conversion_result_error = Some("Le rapport de conversion n’est pas un fichier JSON ordinaire de moins de 4 Mio.".to_owned());
                return;
            }
            Err(error) => {
                self.capture.caption_conversion_result_error =
                    Some(format!("Métadonnées du rapport indisponibles : {error}"));
                return;
            }
        }
        let report_bytes = match std::fs::read(&report_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.capture.caption_conversion_result_error = Some(format!(
                    "Lecture du rapport de conversion impossible : {error}"
                ));
                return;
            }
        };
        let persisted: Value = match serde_json::from_slice::<Value>(&report_bytes) {
            Ok(value)
                if value.get("format").and_then(Value::as_str)
                    == Some("track-content-desktop-capcut-caption-conversion") =>
            {
                value
            }
            _ => {
                self.capture.caption_conversion_result_error =
                    Some("Le fichier de rapport de conversion n’est pas valide.".to_owned());
                return;
            }
        };
        if persisted.get("operationId") != result.get("operationId")
            || persisted.pointer("/target/draftId") != result.pointer("/target/draftId")
        {
            self.capture.caption_conversion_result_error =
                Some("Le rapport disque ne correspond pas au reçu du run.".to_owned());
            return;
        }
        self.capture.caption_conversion_backup_path = report_path.parent().map(PathBuf::from);
        self.capture.caption_conversion_result = Some(result.clone());
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let linked_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id);
        let draft_id = persisted
            .get("target")
            .and_then(|target| target.get("draftId"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(project) = linked_project.filter(|project| {
            project.draft_id.as_deref() == Some(draft_id)
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        }) else {
            self.capture.caption_conversion_result_error = Some("Le rapport est conservé, mais le projet natif n’a plus la liaison CapCut exacte requise pour l’enregistrer.".to_owned());
            self.capture.caption_conversion_result = Some(result);
            return;
        };
        let Some(created_at_ms) = run.get("createdAt").and_then(parse_run_timestamp_ms) else {
            self.capture.caption_conversion_result_error = Some("L’horodatage du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned());
            return;
        };
        let Some(completed_at_ms) = run.get("completedAt").and_then(parse_run_timestamp_ms) else {
            self.capture.caption_conversion_result_error = Some("L’horodatage de fin du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned());
            return;
        };
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let duration_ms = started_at_ms
            .and_then(|started| completed_at_ms.checked_sub(started))
            .filter(|duration| *duration >= 0);
        let operation_id = persisted
            .get("operationId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(operation_suffix) = operation_id.strip_prefix("caption-conversion-") else {
            self.capture.caption_conversion_result_error =
                Some("Le rapport n’a pas d’identifiant d’opération.".to_owned());
            return;
        };
        if operation_suffix.len() != 36
            || !operation_suffix
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        {
            self.capture.caption_conversion_result_error =
                Some("L’identifiant d’opération du rapport est invalide.".to_owned());
            return;
        }
        let scoped_id = format!(
            "{:x}",
            sha2::Sha256::digest(format!("{project_id}:{operation_id}").as_bytes())
        );
        let artifact_id = format!("reuse-{scoped_id}");
        let sha256 = format!("{:x}", sha2::Sha256::digest(&report_bytes));
        let backup = persisted.get("backup").cloned().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id: operation_id.to_owned(),
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.to_owned()),
            tool_id: "reuse".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"action": "caption-conversion", "alreadyApplied": false}),
            inputs: json!({"draftId": draft_id, "operationId": operation_id}),
            outputs: json!({"artifactId": artifact_id, "reportPath": report_path.display().to_string(), "backup": backup, "track": persisted.get("track"), "audit": persisted.pointer("/conversion/audit")}),
            error: None,
            created_at_ms,
            started_at_ms,
            completed_at_ms: Some(completed_at_ms),
            duration_ms,
        };
        let artifact = ArtifactRecord {
            artifact_id,
            project_id: project_id.to_owned(),
            tool_id: "reuse".to_owned(),
            kind: "report".to_owned(),
            name: format!("caption-conversion-{operation_suffix}.json"),
            mime_type: "application/json".to_owned(),
            storage_ref: report_path.display().to_string(),
            sha256,
            prompt: None,
            metadata: json!({"draftId": draft_id, "operationId": operation_id, "backup": backup}),
            created_at_ms,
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
                self.capture.caption_conversion_report_path = Some(report_path);
                self.capture.caption_conversion_result = Some(result);
                self.shell.notice = Some(format!(
                    "Opération {operation_id} et rapport enregistrés dans SQLite pour {}.",
                    project.title
                ));
            }
            Err(error) => {
                self.capture.caption_conversion_result_error = Some(format!(
                    "La conversion a réussi et le rapport est conservé, mais son enregistrement dans SQLite a échoué : {error}"
                ));
                self.capture.caption_conversion_result = Some(result);
            }
        }
    }

    fn request_capture_sources(&mut self) {
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.capture.result_error =
                Some("Choisis un projet Desktop avant d’inspecter ses vidéos CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        else {
            self.capture.result_error =
                Some("Ce projet n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || self.shell.draft_id != draft_id
        {
            self.capture.result_error = Some("Inspection bloquée : le titre Studio et CapCut doit être identique et le draftId doit venir de la liaison persistante.".to_owned());
            return;
        }
        let Some(bridge) = &self.scripts.bridge else {
            self.capture.result_error = Some(
                "Le moteur local du registre et des adaptateurs n’est pas disponible.".to_owned(),
            );
            return;
        };
        self.capture.sources_report = None;
        self.capture.sources_selected_media_id.clear();
        self.capture.sources_loading = true;
        self.capture.result_error = None;
        self.capture.result_notice = None;
        self.capture.sources_loaded_project_id = format!(
            "{}\u{1f}{}\u{1f}{}",
            project.project_id, draft_id, project.title
        );
        if let Err(error) = bridge.send(json!({
            "id": "captures.sources",
            "command": "captures.sources",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            self.capture.sources_loading = false;
            self.capture.result_error = Some(error);
        }
    }

    fn load_capture_preview(&mut self, ctx: &egui::Context, sheet_index: usize) {
        if self
            .capture
            .preview
            .as_ref()
            .is_some_and(|(loaded, _)| *loaded == sheet_index)
        {
            return;
        }
        let Some(path) = self
            .capture
            .report
            .as_ref()
            .and_then(|report| report.get("sheets"))
            .and_then(Value::as_array)
            .and_then(|sheets| sheets.get(sheet_index))
            .and_then(|sheet| sheet.get("path"))
            .and_then(Value::as_str)
            .map(PathBuf::from)
        else {
            return;
        };
        let decoded = std::fs::read(&path)
            .ok()
            .and_then(|bytes| image::load_from_memory(&bytes).ok())
            .map(|image| image.to_rgba8());
        let Some(rgba) = decoded else {
            self.capture.result_error =
                Some("La planche JPEG ne peut pas être prévisualisée.".to_owned());
            return;
        };
        let size = [rgba.width() as usize, rgba.height() as usize];
        if size[0] == 0 || size[1] == 0 || size[0].saturating_mul(size[1]) > 24_000_000 {
            self.capture.result_error =
                Some("La taille de l’image dépasse la limite de prévisualisation.".to_owned());
            return;
        }
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let texture = ctx.load_texture(
            format!("captures-sheet-{sheet_index}"),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        self.capture.preview = Some((sheet_index, texture));
    }

    fn reveal_capture_path(&mut self, path: &std::path::Path) {
        match Command::new("explorer.exe")
            .arg("/select,")
            .arg(path)
            .spawn()
        {
            Ok(_) => {}
            Err(error) => {
                self.capture.result_error = Some(format!(
                    "Impossible d’ouvrir l’Explorateur sur le fichier : {error}"
                ))
            }
        }
    }

    pub(super) fn reveal_desktop_path(&mut self, path: &std::path::Path, select_file: bool) {
        let mut command = Command::new("explorer.exe");
        if select_file {
            command.arg("/select,");
        }
        match command.arg(path).spawn() {
            Ok(_) => {}
            Err(error) => {
                self.capture.caption_conversion_result_error = Some(format!(
                    "Impossible d’ouvrir l’Explorateur sur le résultat Desktop : {error}"
                ))
            }
        }
    }

    pub(super) fn captures_module_screen(&mut self, ui: &mut egui::Ui) {
        const SCRIPT_ID: &str = "video.contact-sheets";
        let capture_link_key = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                format!(
                    "{}\u{1f}{}\u{1f}{}\u{1f}{}",
                    project.project_id,
                    project.draft_id.as_deref().unwrap_or_default(),
                    project.title,
                    project.capcut_title.as_deref().unwrap_or_default()
                )
            })
            .unwrap_or_default();
        if self.capture.sources_loaded_project_id != capture_link_key {
            self.capture.sources_report = None;
            self.capture.sources_selected_media_id.clear();
            self.capture.sources_loading = false;
            self.capture.sources_loaded_project_id = capture_link_key;
        }
        if self.scripts.selected_id != SCRIPT_ID {
            self.scripts.selected_id = SCRIPT_ID.to_owned();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
        for (id, value) in [
            ("mode", "interval"),
            ("intervalSeconds", "2"),
            ("capturesPerSheet", "6"),
        ] {
            self.scripts
                .inputs
                .entry(id.to_owned())
                .or_insert_with(|| value.to_owned());
        }
        self.scripts.inputs.remove("sourcePath");
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}));
        }
        self.ensure_capture_report_loaded();

        ui.heading("Captures vidéo");
        ui.label("Crée des planches JPEG, une timeline et un brief éditorial depuis une vidéo du brouillon CapCut lié.");
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active_project.as_ref().is_some_and(|project| {
            project
                .draft_id
                .as_deref()
                .is_some_and(|draft_id| !draft_id.trim().is_empty())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
                && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("CONTEXTE DU PROJET").strong());
                ui.label(format!(
                    "projectId · {}",
                    if self.shell.project_id.is_empty() {
                        "aucun projet"
                    } else {
                        self.shell.project_id.as_str()
                    }
                ));
                ui.label(format!(
                    "draftId CapCut · {}",
                    if self.shell.draft_id.is_empty() {
                        "aucune liaison"
                    } else {
                        self.shell.draft_id.as_str()
                    }
                ));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(link_ready && !self.capture.sources_loading, egui::Button::new(if self.capture.sources_loading { "Lecture du brouillon…" } else { "Actualiser les vidéos CapCut" })).clicked() {
                    self.request_capture_sources();
                }
                if self.capture.sources_report.is_none() && !self.capture.sources_loading {
                    ui.small("La source est toujours résolue depuis le brouillon lié; aucun chemin de fichier n’est accepté.");
                }
            });
        });
        if let Some(report) = self.capture.sources_report.clone() {
            let media = report
                .get("media")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucune vidéo n’a été trouvée dans les médias du brouillon CapCut lié.");
            } else {
                ui.label("Vidéos du brouillon CapCut");
                for item in &media {
                    let media_id = item
                        .get("mediaId")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Vidéo sans nom");
                    let duration = item.get("duration").and_then(Value::as_f64).unwrap_or(0.0);
                    let dimensions = format!(
                        "{}×{}",
                        item.get("width").and_then(Value::as_u64).unwrap_or(0),
                        item.get("height").and_then(Value::as_u64).unwrap_or(0)
                    );
                    let available = item.get("available").and_then(Value::as_bool) == Some(true);
                    let selected = self.capture.sources_selected_media_id == media_id;
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                available,
                                egui::Button::selectable(
                                    selected,
                                    format!("{name} · {duration:.1} s · {dimensions}"),
                                ),
                            )
                            .clicked()
                        {
                            self.capture.sources_selected_media_id = media_id.to_owned();
                            self.scripts
                                .inputs
                                .insert("projectId".to_owned(), self.shell.project_id.clone());
                            self.scripts
                                .inputs
                                .insert("mediaId".to_owned(), media_id.to_owned());
                            self.capture.preview = None;
                            self.scripts.plan = None;
                        }
                        if available {
                            ui.small(format!(
                                "{} · {} occurrence(s)",
                                item.get("sourceEncoding")
                                    .and_then(Value::as_str)
                                    .unwrap_or("plain"),
                                item.get("occurrenceCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0)
                            ));
                        } else if let Some(blocker) = item.get("blocker").and_then(Value::as_str) {
                            ui.colored_label(crate::ui_theme::warning(ui), blocker);
                        }
                    });
                }
            }
        }
        self.scripts.inputs.insert(
            "projectId".to_owned(),
            if link_ready {
                self.shell.project_id.clone()
            } else {
                String::new()
            },
        );
        self.scripts.inputs.insert(
            "mediaId".to_owned(),
            self.capture.sources_selected_media_id.clone(),
        );
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Sélection");
                let mut mode = self
                    .scripts
                    .inputs
                    .get("mode")
                    .cloned()
                    .unwrap_or_else(|| "interval".to_owned());
                egui::ComboBox::from_id_salt("captures-mode")
                    .selected_text(match mode.as_str() {
                        "scene" => "Changements de scène",
                        _ => "Intervalle régulier",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut mode,
                            "interval".to_owned(),
                            "Intervalle régulier",
                        );
                        ui.selectable_value(&mut mode, "scene".to_owned(), "Changements de scène");
                    });
                self.scripts.inputs.insert("mode".to_owned(), mode.clone());
                if mode == "interval" {
                    ui.label("Secondes entre les captures");
                    let mut interval = self
                        .scripts
                        .inputs
                        .get("intervalSeconds")
                        .and_then(|value| value.parse::<f64>().ok())
                        .unwrap_or(2.0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut interval)
                                .speed(0.5)
                                .range(0.1..=300.0)
                                .fixed_decimals(1),
                        )
                        .changed()
                    {
                        self.scripts
                            .inputs
                            .insert("intervalSeconds".to_owned(), interval.to_string());
                    }
                } else {
                    ui.small(
                        "L’intervalle reste mémorisé mais ne change pas la détection de scène.",
                    );
                }
                ui.label("Captures par planche");
                let density = self
                    .scripts
                    .inputs
                    .entry("capturesPerSheet".to_owned())
                    .or_insert_with(|| "6".to_owned());
                egui::ComboBox::from_id_salt("captures-density")
                    .selected_text(density.as_str())
                    .show_ui(ui, |ui| {
                        for choice in ["4", "6", "9"] {
                            ui.selectable_value(density, choice.to_owned(), choice);
                        }
                    });
            });
            ui.small("Le précontrôle valide la vidéo CapCut sélectionnée, les paramètres et la commande allowlistée. Le moteur revérifie le fichier, le décodage et FFmpeg avant l’extraction; un bail de rendu partagé est réservé pour toute la tâche.");
        });

        let current_inputs = json!(self.scripts.inputs);
        let plan_matches_inputs = self
            .scripts
            .plan
            .as_ref()
            .is_some_and(|plan| plan.get("resolved_inputs") == Some(&current_inputs));
        let active = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID)
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let selected_source_ready = self.capture.sources_report.as_ref().is_some_and(|report| {
            report.get("projectId").and_then(Value::as_str) == Some(self.shell.project_id.as_str())
                && report.get("draftId").and_then(Value::as_str)
                    == Some(self.shell.draft_id.as_str())
                && active_project.as_ref().is_some_and(|project| {
                    report.get("projectTitle").and_then(Value::as_str)
                        == Some(project.title.as_str())
                })
        }) && self
            .capture
            .sources_report
            .as_ref()
            .and_then(|report| report.get("media"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|item| {
                item.get("mediaId").and_then(Value::as_str)
                    == Some(self.capture.sources_selected_media_id.as_str())
                    && item.get("available").and_then(Value::as_bool) == Some(true)
            });
        let mut request_plan = false;
        let mut request_start = false;
        let mut request_cancel = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        link_ready && selected_source_ready,
                        egui::Button::new("Valider les paramètres"),
                    )
                    .clicked()
                {
                    request_plan = true;
                }
                ui.checkbox(
                    &mut self.scripts.write_confirmed,
                    "Confirmer le rendu local",
                );
                if ui
                    .add_enabled(
                        plan_matches_inputs
                            && link_ready
                            && selected_source_ready
                            && self.scripts.write_confirmed
                            && !active,
                        egui::Button::new("Démarrer les captures"),
                    )
                    .clicked()
                {
                    request_start = true;
                }
                if active && ui.button("Annuler").clicked() {
                    request_cancel = true;
                }
            });
            if !plan_matches_inputs && self.scripts.plan.is_some() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Les paramètres ont changé. Valide-les à nouveau avant le rendu.",
                );
            }
            if request_plan {
                let inputs = self
                    .scripts
                    .inputs
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect::<serde_json::Map<_, _>>();
                self.send_script_request(
                    "scripts.plan",
                    "plan",
                    json!({"script_id": SCRIPT_ID, "inputs": inputs}),
                );
            }
            if request_start {
                let inputs = self
                    .scripts
                    .inputs
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect::<serde_json::Map<_, _>>();
                let payload = json!({"script_id": SCRIPT_ID, "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }, "inputs": inputs});
                self.scripts.pending_approval = Some(payload.clone());
                self.send_script_request("scripts.approve", "approve", payload);
            }
            if request_cancel {
                if let Some(run) = &self.scripts.run {
                    self.send_script_request(
                        "scripts.cancel",
                        "cancel",
                        json!({"run_id": run.get("runId"), "project_id": run.get("projectId")}),
                    );
                }
            }
            if let Some(plan) = &self.scripts.plan {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(egui::RichText::new("Précontrôle du registre").strong());
                    if let Some(commands) = plan.get("resolved_commands") {
                        ui.monospace(serde_json::to_string_pretty(commands).unwrap_or_default());
                    }
                    if let Some(resources) = plan
                        .get("script")
                        .and_then(|script| script.get("resources"))
                    {
                        ui.small(format!("Bail estimé : {resources}"));
                    }
                });
            }
            if let Some(run) = &self.scripts.run {
                if run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID) {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.strong("Exécution");
                            ui.label(run.get("status").and_then(Value::as_str).unwrap_or("—"));
                            if active {
                                ui.spinner();
                            }
                        });
                        if let Some(error) = run.get("error").and_then(Value::as_str) {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                        ui.small(format!(
                            "{} · {}",
                            run.get("runId").and_then(Value::as_str).unwrap_or("—"),
                            run.get("createdAt")
                                .and_then(Value::as_str)
                                .unwrap_or("date inconnue")
                        ));
                    });
                }
            }
            if let Some(error) = &self.capture.result_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(notice) = &self.capture.result_notice {
                ui.colored_label(crate::ui_theme::success(ui), notice);
            }
        });
        if let (Some(report), Some(report_path)) = (
            self.capture.report.clone(),
            self.capture.report_path.clone(),
        ) {
            ui.add_space(10.0);
            ui.heading("Résultat consultable");
            ui.label(format!(
                "{} capture(s) · {} planche(s) · {} s · cache : {}",
                report
                    .get("captureCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                report
                    .get("sheetCount")
                    .and_then(Value::as_u64)
                    .unwrap_or(0),
                report
                    .get("durationSeconds")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                if report
                    .get("cacheHit")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    "oui"
                } else {
                    "non"
                }
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label("Rapport");
                ui.monospace(report_path.display().to_string());
                if ui.button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(report_path.display().to_string());
                }
                if ui.button("Afficher le rapport").clicked() {
                    self.reveal_capture_path(&report_path);
                }
            });
            let sheets = report
                .get("sheets")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if !sheets.is_empty() {
                self.capture.selected_sheet = self.capture.selected_sheet.min(sheets.len() - 1);
                ui.horizontal(|ui| {
                    ui.label("Planche");
                    egui::ComboBox::from_id_salt("capture-sheet-select")
                        .selected_text(format!(
                            "{} / {}",
                            self.capture.selected_sheet + 1,
                            sheets.len()
                        ))
                        .show_ui(ui, |ui| {
                            for index in 0..sheets.len() {
                                ui.selectable_value(
                                    &mut self.capture.selected_sheet,
                                    index,
                                    format!("{} / {}", index + 1, sheets.len()),
                                );
                            }
                        });
                    if let Some(sheet_path) = sheets
                        .get(self.capture.selected_sheet)
                        .and_then(|sheet| sheet.get("path"))
                        .and_then(Value::as_str)
                    {
                        if ui.button("Copier le chemin de l’image").clicked() {
                            ui.ctx().copy_text(sheet_path.to_owned());
                        }
                        if ui.button("Afficher l’image").clicked() {
                            self.reveal_capture_path(&PathBuf::from(sheet_path));
                        }
                    }
                });
                self.load_capture_preview(ui.ctx(), self.capture.selected_sheet);
                if let Some((index, texture)) = &self.capture.preview {
                    if *index == self.capture.selected_sheet {
                        ui.add(
                            egui::Image::new((texture.id(), texture.size_vec2()))
                                .max_width(880.0)
                                .max_height(560.0),
                        );
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copier la timeline").clicked() {
                    if let Some(text) = report.get("timelineText").and_then(Value::as_str) {
                        ui.ctx().copy_text(text.to_owned());
                    }
                }
                if ui.button("Copier le brief éditorial").clicked() {
                    if let Some(text) = report.get("aiPrompt").and_then(Value::as_str) {
                        ui.ctx().copy_text(text.to_owned());
                    }
                }
            });
        }
        let recent_runs: Vec<Value> = self
            .scripts
            .history
            .iter()
            .filter(|run| run.get("scriptId").and_then(Value::as_str) == Some(SCRIPT_ID))
            .cloned()
            .collect();
        if !recent_runs.is_empty() {
            ui.add_space(10.0);
            ui.heading(format!(
                "Historique des captures · {} exécution(s)",
                recent_runs.len()
            ));
            let mut selected_run = None;
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for run in &recent_runs {
                        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
                        let label = format!(
                            "{} · {} · {}",
                            run.get("status").and_then(Value::as_str).unwrap_or("—"),
                            run.get("createdAt")
                                .and_then(Value::as_str)
                                .unwrap_or("date inconnue"),
                            run_id
                        );
                        if ui
                            .selectable_label(
                                self.scripts
                                    .run
                                    .as_ref()
                                    .and_then(|current| current.get("runId"))
                                    .and_then(Value::as_str)
                                    == Some(run_id),
                                label,
                            )
                            .clicked()
                        {
                            selected_run = Some(run.clone());
                        }
                    }
                });
            if let Some(run) = selected_run {
                self.scripts.run = Some(run);
                self.ensure_capture_report_loaded();
            }
        }
        if ui.button("Actualiser l’historique").clicked() {
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}));
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        ui.add_space(8.0);
        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                ui.label(egui::RichText::new("OUTILS LOCAUX").strong());
                ui.heading("Contrôles vidéo disponibles");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Vérifier les outils vidéo").clicked() {
                        self.scripts.selected_id = "video.tools-check".to_owned();
                        self.scripts.search.clear();
                        self.shell.screen = Screen::Module;
                        self.shell.selected_tool_id = "scripts".to_owned();
                    }
                    if ui.button("Ouvrir le préflight vidéo").clicked() {
                        self.scripts.selected_id = "video.preflight".to_owned();
                        self.scripts.search.clear();
                        self.shell.screen = Screen::Module;
                        self.shell.selected_tool_id = "scripts".to_owned();
                    }
                });
            });
            self.render_module_action_shortcuts(&mut columns[1], "captures");
        });
    }
}
