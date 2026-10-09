//! CapCut motion template editing and media UI.

use super::{
    Database, Digest, OperationRecord, PathBuf, Screen, Sha256, TrackContentApp, Value, Write,
    copy_motion_template_asset, egui, json, parse_run_timestamp_ms,
};

impl TrackContentApp {
    pub(super) fn ensure_motion_template_draft_loaded(&mut self) {
        if self.workspaces.motion_template_workspace.loaded_project_id == self.shell.project_id {
            return;
        }
        let workspace = &mut self.workspaces.motion_template_workspace;
        workspace.loaded_project_id = self.shell.project_id.clone();
        workspace.error = None;
        workspace.notice = None;
        workspace.last_export_path = None;
        if self.shell.project_id.is_empty() {
            workspace.draft = None;
            workspace.expected_revision = 0;
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            workspace.draft = None;
            workspace.error =
                Some("Le projet actif n’est pas chargé dans la bibliothèque Desktop.".to_owned());
            return;
        };
        workspace.expected_revision = project.current_revision;
        let key = format!("motion-template-draft:{}", self.shell.project_id);
        match Database::open().and_then(|database| database.setting_text(&key)) {
            Ok(Some(raw)) => match serde_json::from_str::<crate::motion_templates::Draft>(&raw) {
                Ok(draft) => match draft.validate() {
                    Ok(()) => workspace.draft = Some(draft),
                    Err(error) => {
                        workspace.draft = None;
                        workspace.error = Some(format!(
                            "Le brouillon Motion HyperFrames est invalide : {error}"
                        ));
                    }
                },
                Err(error) => {
                    workspace.draft = None;
                    workspace.error = Some(format!(
                        "Le brouillon Motion HyperFrames ne peut pas être lu : {error}"
                    ));
                }
            },
            Ok(None) => {
                let first = crate::motion_templates::templates()
                    .ok()
                    .and_then(|items| items.first().cloned());
                workspace.draft = first
                    .and_then(|item| item.get("id").and_then(Value::as_str).map(str::to_owned))
                    .and_then(|id| {
                        crate::motion_templates::Draft::create(&id, 30, "fixed-cadence", 1).ok()
                    });
                if workspace.draft.is_none() {
                    workspace.error = Some(
                        "Impossible de préparer le brouillon Motion HyperFrames initial."
                            .to_owned(),
                    );
                }
            }
            Err(error) => {
                workspace.draft = None;
                workspace.error = Some(error);
            }
        }
    }

    fn persist_motion_template_draft(&mut self) {
        self.workspaces.motion_template_workspace.request_path = None;
        self.workspaces.motion_template_workspace.request_id.clear();
        self.workspaces.motion_template_workspace.preflight = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.as_ref() else {
            return;
        };
        if let Err(error) = draft.validate() {
            self.workspaces.motion_template_workspace.error = Some(error);
            return;
        }
        let serialized = match serde_json::to_string(draft) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(format!(
                    "Impossible de sérialiser le brouillon Motion HyperFrames : {error}"
                ));
                return;
            }
        };
        let key = format!("motion-template-draft:{}", self.shell.project_id);
        match Database::open().and_then(|mut database| database.set_setting_text(&key, &serialized))
        {
            Ok(()) => self.workspaces.motion_template_workspace.error = None,
            Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
        }
    }

    fn export_motion_template_manifest(&mut self) {
        self.workspaces.motion_template_workspace.error = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.clone() else {
            return;
        };
        let request = crate::motion_templates::ExportRequest {
            schema_version: 1,
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_template_workspace.expected_revision,
            draft,
        };
        match crate::motion_templates::save_outputs(&request) {
            Ok(saved) => {
                self.workspaces.motion_template_workspace.last_export_path =
                    Some(saved.artifact.storage_ref.clone().into());
                self.workspaces.motion_template_workspace.notice = Some(format!(
                    "Manifeste enregistré dans Opérations et résultats · SHA-256 {}.",
                    &saved.artifact.sha256[..12]
                ));
                self.refresh_operations();
            }
            Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
        }
    }

    fn export_motion_template_recipe(&mut self) {
        self.workspaces.motion_template_workspace.error = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.clone() else {
            return;
        };
        let request = crate::motion_templates::ExportRequest {
            schema_version: 1,
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_template_workspace.expected_revision,
            draft,
        };
        match crate::motion_templates::save_automation_recipe(&request) {
            Ok(saved) => {
                self.workspaces.motion_template_workspace.last_export_path =
                    Some(saved.artifact.storage_ref.clone().into());
                self.workspaces.motion_template_workspace.notice = Some(format!(
                    "Recette d’automatisation enregistrée dans Opérations et résultats · SHA-256 {}.",
                    &saved.artifact.sha256[..12]
                ));
                self.refresh_operations();
            }
            Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
        }
    }

    fn prepare_motion_template_request(&mut self) {
        self.workspaces.motion_template_workspace.error = None;
        self.workspaces.motion_template_workspace.notice = None;
        self.workspaces.motion_template_workspace.preflight = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.clone() else {
            return;
        };
        let local_preflight = match draft.preflight() {
            Ok(preflight) if preflight.ready => preflight,
            Ok(preflight) => {
                self.workspaces.motion_template_workspace.error =
                    Some(preflight.blockers.join(" · "));
                return;
            }
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(error);
                return;
            }
        };
        let _ = local_preflight;
        if self.shell.project_id.is_empty() || self.shell.project_id == "desktop-global" {
            self.workspaces.motion_template_workspace.error =
                Some("Sélectionnez un projet natif avant de rendre un template Motion.".to_owned());
            return;
        }
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.workspaces.motion_template_workspace.error =
                Some("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible de créer la demande Motion.".to_owned());
            return;
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let request = json!({
            "format": "track-content-motion-template-request-v1", "schema_version": 1,
            "request_id": request_id, "project_id": self.shell.project_id,
            "expected_revision": self.workspaces.motion_template_workspace.expected_revision,
            "quality": self.workspaces.motion_template_workspace.quality, "draft": draft,
        });
        let request_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("agent-inputs");
        let result = (|| -> Result<PathBuf, String> {
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
            let metadata = std::fs::symlink_metadata(&request_dir)
                .map_err(|error| format!("Impossible de contrôler agent-inputs : {error}"))?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err("agent-inputs doit être un dossier local ordinaire.".to_owned());
            }
            let request_path = request_dir.join(format!("motion-template-{request_id}.json"));
            let serialized = serde_json::to_vec_pretty(&request)
                .map_err(|error| format!("Impossible de sérialiser la demande Motion : {error}"))?;
            if serialized.len() > 1024 * 1024 {
                return Err("La demande Motion dépasse 1 Mio.".to_owned());
            }
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&request_path)
                .map_err(|error| format!("Impossible d’écrire la demande Motion : {error}"))?;
            file.write_all(&serialized)
                .and_then(|_| file.sync_all())
                .map_err(|error| format!("Écriture de la demande Motion incomplète : {error}"))?;
            Ok(request_path)
        })();
        match result {
            Ok(request_path) => {
                let script_id = "video.motion-template-preflight";
                self.workspaces.motion_template_workspace.request_path = Some(request_path.clone());
                self.workspaces.motion_template_workspace.request_id = request_id;
                self.workspaces
                    .motion_template_workspace
                    .registered_run_id
                    .clear();
                self.shell.module_action_id = script_id.to_owned();
                self.scripts.selected_id = script_id.to_owned();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path.display().to_string());
                self.scripts.plan = None;
                self.workspaces.motion_template_workspace.notice = Some("Demande v1 créée dans agent-inputs; le précontrôle HyperFrames est disponible dans les actions allowlistées ci-dessous.".to_owned());
            }
            Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
        }
    }

    fn prepare_motion_template_render_action(&mut self) {
        let Some(request_path) = self
            .workspaces
            .motion_template_workspace
            .request_path
            .clone()
        else {
            self.workspaces.motion_template_workspace.error = Some(
                "Créez une demande Motion et terminez son précontrôle avant de préparer le MP4."
                    .to_owned(),
            );
            return;
        };
        let ready = self
            .workspaces
            .motion_template_workspace
            .preflight
            .as_ref()
            .is_some_and(|preflight| {
                preflight.get("ready").and_then(Value::as_bool) == Some(true)
                    && preflight.get("projectId").and_then(Value::as_str)
                        == Some(self.shell.project_id.as_str())
                    && preflight.get("quality").and_then(Value::as_str)
                        == Some(self.workspaces.motion_template_workspace.quality.as_str())
                    && preflight.get("requestId").and_then(Value::as_str)
                        == Some(
                            self.workspaces
                                .motion_template_workspace
                                .request_id
                                .as_str(),
                        )
            });
        if !ready {
            self.workspaces.motion_template_workspace.error = Some("Le précontrôle exécuté ne correspond pas au projet, à la qualité ou à la demande active.".to_owned());
            return;
        }
        let script_id = "video.motion-template-render";
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path.display().to_string());
        self.scripts.plan = None;
        self.send_script_request("module-action.plan", "plan", json!({"script_id":script_id,"inputs":{"requestPath":request_path.display().to_string()}}));
    }

    pub(super) fn process_motion_template_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "video.motion-template-preflight" | "video.motion-template-render"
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
            });
        if script_id == "video.motion-template-preflight" {
            if status != "completed" {
                self.workspaces.motion_template_workspace.preflight = None;
                self.workspaces.motion_template_workspace.error = Some(
                    run.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Le précontrôle Motion a échoué.")
                        .to_owned(),
                );
                return;
            }
            let Some(preflight) = receipt else {
                self.workspaces.motion_template_workspace.error =
                    Some("Le précontrôle Motion s’est terminé sans reçu JSON.".to_owned());
                return;
            };
            let path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
                == self
                    .workspaces
                    .motion_template_workspace
                    .request_path
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string())
                    .as_deref();
            let valid = preflight.get("format").and_then(Value::as_str)
                == Some("track-content-motion-template-preflight-v1")
                && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                && preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
                && preflight.get("expectedRevision").and_then(Value::as_i64)
                    == Some(self.workspaces.motion_template_workspace.expected_revision)
                && preflight.get("quality").and_then(Value::as_str)
                    == Some(self.workspaces.motion_template_workspace.quality.as_str())
                && preflight.get("requestId").and_then(Value::as_str)
                    == Some(
                        self.workspaces
                            .motion_template_workspace
                            .request_id
                            .as_str(),
                    )
                && path_matches;
            if valid {
                self.workspaces.motion_template_workspace.preflight = Some(preflight);
                self.workspaces.motion_template_workspace.error = None;
                self.workspaces.motion_template_workspace.notice = Some("Précontrôle HyperFrames réussi; dépendances, médias, destination et bail d’admission vérifiés.".to_owned());
            } else {
                self.workspaces.motion_template_workspace.preflight = None;
                self.workspaces.motion_template_workspace.error = Some("Le reçu du précontrôle ne correspond pas à la demande, au projet ou à la révision.".to_owned());
            }
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty()
            || self.workspaces.motion_template_workspace.registered_run_id == run_id
        {
            return;
        }
        self.workspaces.motion_template_workspace.registered_run_id = run_id.to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let request_path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
            == self
                .workspaces
                .motion_template_workspace
                .request_path
                .as_ref()
                .map(|path| path.to_string_lossy().to_string())
                .as_deref();
        let result =
            if status == "completed" && project_id == self.shell.project_id && request_path_matches
            {
                receipt
                    .as_ref()
                    .ok_or_else(|| "Le renderer Motion s’est terminé sans reçu MP4.".to_owned())
                    .and_then(|receipt| {
                        crate::motion_templates::save_render_receipt(
                            project_id,
                            &self.workspaces.motion_template_workspace.request_id,
                            run_id,
                            self.workspaces.motion_template_workspace.expected_revision,
                            self.draft_id_if_project(project_id),
                            receipt,
                            run.get("startedAt").and_then(parse_run_timestamp_ms),
                            run.get("completedAt").and_then(parse_run_timestamp_ms),
                        )
                    })
            } else {
                Err(run
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Le rendu Motion a échoué ou le contexte du projet a changé.")
                    .to_owned())
            };
        match result {
            Ok(operation_id) => {
                self.workspaces.motion_template_workspace.error = None;
                self.workspaces.motion_template_workspace.notice = Some(format!(
                    "MP4 vérifié et inscrit dans l’opération {operation_id}."
                ));
                if let Ok(artifacts) =
                    Database::open().and_then(|database| database.list_artifacts(project_id))
                {
                    self.shell.artifacts = artifacts;
                }
                self.refresh_operations();
            }
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(error.clone());
                self.record_motion_template_failed_operation(run, &error);
            }
        }
        self.workspaces.motion_template_workspace.request_path = None;
        self.workspaces.motion_template_workspace.preflight = None;
        if self.shell.module_action_id == "video.motion-template-render" {
            self.shell.module_action_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
    }

    fn record_motion_template_failed_operation(&mut self, run: &Value, reason: &str) {
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            return;
        }
        let created_at = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or("run-inconnu");
        let operation = OperationRecord {
            operation_id: format!("motion-template-render-{run_id}"),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "motion".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({"quality":self.workspaces.motion_template_workspace.quality,"templateId":self.workspaces.motion_template_workspace.draft.as_ref().map(|draft| draft.template_id.as_str())}),
            inputs: json!({"requestId":self.workspaces.motion_template_workspace.request_id,"requestPath":run.pointer("/inputs/requestPath")}),
            outputs: json!({}),
            error: Some(reason.to_owned()),
            created_at_ms: created_at,
            started_at_ms: started_at,
            completed_at_ms: completed_at,
            duration_ms: started_at
                .zip(completed_at)
                .map(|(start, end)| (end - start).max(0)),
        };
        if let Err(error) =
            Database::open().and_then(|mut database| database.save_operation_record(&operation))
        {
            self.workspaces.motion_template_workspace.error = Some(format!(
                "{reason} · l’échec n’a pas pu être inscrit dans SQLite : {error}"
            ));
        } else {
            self.refresh_operations();
        }
    }

    fn import_motion_template_media(&mut self, kind: &'static str, slot_index: Option<usize>) {
        let (label, extensions) = match kind {
            "image" => ("Images PNG/JPEG/WebP", vec!["png", "jpg", "jpeg", "webp"]),
            "video" => ("Vidéo MP4/WebM", vec!["mp4", "webm"]),
            _ => (
                "Audio MP3/WAV/M4A/OGG/AAC",
                vec!["mp3", "wav", "m4a", "ogg", "aac"],
            ),
        };
        let files = if kind == "image" && slot_index.is_none() {
            rfd::FileDialog::new()
                .set_title("Importer les images du storyboard")
                .add_filter(label, &extensions)
                .pick_files()
        } else {
            rfd::FileDialog::new()
                .set_title(format!("Choisir {label}"))
                .add_filter(label, &extensions)
                .pick_file()
                .map(|path| vec![path])
        };
        let Some(files) = files.filter(|files| !files.is_empty()) else {
            return;
        };
        let project_id = self.shell.project_id.clone();
        if kind == "image" && slot_index.is_none() {
            let empty_slots = self
                .workspaces
                .motion_template_workspace
                .draft
                .as_ref()
                .map(|draft| {
                    draft
                        .slots
                        .iter()
                        .filter(|slot| slot.media_id.is_empty())
                        .count()
                })
                .unwrap_or_default();
            if files.len() > empty_slots {
                self.workspaces.motion_template_workspace.error = Some(format!(
                    "{} images sélectionnées pour {empty_slots} emplacement(s) vide(s). Importez moins d’images ou augmentez la durée.",
                    files.len()
                ));
                return;
            }
        }
        let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() else {
            return;
        };
        let empty_slot_indices: Vec<usize> = if kind == "image" && slot_index.is_none() {
            draft
                .slots
                .iter()
                .enumerate()
                .filter_map(|(index, slot)| slot.media_id.is_empty().then_some(index))
                .collect()
        } else {
            Vec::new()
        };
        let mut imported = 0usize;
        let mut error = None;
        for source in files {
            let asset = match copy_motion_template_asset(&source, &project_id, kind) {
                Ok(asset) => asset,
                Err(reason) => {
                    error = Some(reason);
                    break;
                }
            };
            match kind {
                "image" => {
                    let index = slot_index.unwrap_or_else(|| {
                        empty_slot_indices
                            .get(imported)
                            .copied()
                            .unwrap_or(draft.slots.len())
                    });
                    let Some(slot) = draft.slots.get_mut(index) else {
                        error = Some(
                            "Le nombre d’images importées dépasse les emplacements du storyboard."
                                .to_owned(),
                        );
                        break;
                    };
                    slot.media_id = asset.asset_id;
                    slot.media_name = asset.name;
                    slot.width = asset.width;
                    slot.height = asset.height;
                    slot.aspect_ratio = if asset.height > 0 {
                        asset.width as f64 / asset.height as f64
                    } else {
                        0.0
                    };
                }
                "video" => {
                    draft.background_video_asset_id = asset.asset_id;
                    draft.background_video_name = asset.name;
                    draft.background_mode = "video".to_owned();
                }
                _ => {
                    draft.voice_asset_id = asset.asset_id;
                    draft.voice_name = asset.name;
                }
            }
            imported += 1;
        }
        draft.updated_at = format!(
            "unix-ms:{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        self.persist_motion_template_draft();
        if let Some(error) = error {
            self.workspaces.motion_template_workspace.error = Some(error);
        } else {
            self.workspaces.motion_template_workspace.notice = Some(format!(
                "{imported} média(s) vérifié(s) et copié(s) dans la bibliothèque Desktop du projet."
            ));
        }
    }

    fn export_motion_template_slot_media(&mut self, slot_index: usize) {
        let Some(project_id) =
            (!self.shell.project_id.is_empty()).then_some(self.shell.project_id.as_str())
        else {
            return;
        };
        let Some(slot) = self
            .workspaces
            .motion_template_workspace
            .draft
            .as_ref()
            .and_then(|draft| draft.slots.get(slot_index))
            .cloned()
        else {
            self.workspaces.motion_template_workspace.error =
                Some("Emplacement image introuvable.".to_owned());
            return;
        };
        if slot.media_id.is_empty() || !slot.media_id.starts_with("media-") {
            self.workspaces.motion_template_workspace.error =
                Some("Cet emplacement ne contient pas d’image Desktop à enregistrer.".to_owned());
            return;
        }
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.workspaces.motion_template_workspace.error =
                Some("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned());
            return;
        };
        let media_root = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("motion-media");
        let data_path = media_root.join(format!("{}.bin", slot.media_id));
        let metadata_path = media_root.join(format!("{}.json", slot.media_id));
        let checked = (|| -> Result<(PathBuf, String), String> {
            let root = media_root
                .canonicalize()
                .map_err(|error| format!("Bibliothèque de médias inaccessible : {error}"))?;
            let data = data_path
                .canonicalize()
                .map_err(|error| format!("Image Desktop introuvable : {error}"))?;
            let metadata = std::fs::symlink_metadata(&metadata_path)
                .map_err(|error| format!("Métadonnées de l’image absentes : {error}"))?;
            if !data.starts_with(&root)
                || !metadata.is_file()
                || metadata.file_type().is_symlink()
                || metadata.len() > 64 * 1024
            {
                return Err(
                    "Le média n’est pas un fichier Desktop ordinaire ou sort de sa bibliothèque."
                        .to_owned(),
                );
            }
            let info = std::fs::symlink_metadata(&data)
                .map_err(|error| format!("Métadonnées image indisponibles : {error}"))?;
            if !info.is_file()
                || info.file_type().is_symlink()
                || info.len() == 0
                || info.len() > 10 * 1024 * 1024
            {
                return Err(
                    "L’image Desktop est vide, trop grande ou n’est pas un fichier ordinaire."
                        .to_owned(),
                );
            }
            let stored: Value =
                serde_json::from_slice(&std::fs::read(&metadata_path).map_err(|error| {
                    format!("Lecture des métadonnées image impossible : {error}")
                })?)
                .map_err(|error| format!("Métadonnées image invalides : {error}"))?;
            let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
            if stored.get("assetId").and_then(Value::as_str) != Some(slot.media_id.as_str())
                || stored.get("projectIdHash").and_then(Value::as_str) != Some(&project_hash[..32])
                || stored.get("sha256").and_then(Value::as_str).is_none()
            {
                return Err(
                    "L’image ou ses métadonnées ne correspondent pas au projet actif.".to_owned(),
                );
            }
            let bytes = std::fs::read(&data)
                .map_err(|error| format!("Lecture image impossible : {error}"))?;
            let digest = format!("{:x}", Sha256::digest(&bytes));
            if stored.get("sha256").and_then(Value::as_str) != Some(digest.as_str()) {
                return Err(
                    "L’empreinte de l’image Desktop ne correspond plus à son reçu.".to_owned(),
                );
            }
            let file_name = stored
                .get("fileName")
                .and_then(Value::as_str)
                .filter(|name| {
                    PathBuf::from(name)
                        .file_name()
                        .and_then(|part| part.to_str())
                        == Some(*name)
                })
                .unwrap_or(&slot.media_name)
                .to_owned();
            Ok((data, file_name))
        })();
        let (source, file_name) = match checked {
            Ok(result) => result,
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(error);
                return;
            }
        };
        let Some(destination) = rfd::FileDialog::new()
            .set_title("Enregistrer une copie vérifiée de l’image")
            .set_file_name(&file_name)
            .save_file()
        else {
            return;
        };
        match std::fs::copy(&source, &destination) {
            Ok(_) => {
                self.workspaces.motion_template_workspace.notice = Some(format!(
                    "Image vérifiée enregistrée dans {}.",
                    destination.display()
                ))
            }
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(format!(
                    "Impossible d’enregistrer la copie d’image : {error}"
                ))
            }
        }
    }

    pub(super) fn motion_templates_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_motion_template_draft_loaded();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Retour à Motion · 53 séquences").clicked() {
                self.workspaces.motion_template_workspace.active = false;
            }
            ui.heading("Templates vidéo HyperFrames");
        });
        ui.label(format!(
            "{} templates · projectId {} · draftId CapCut {}",
            crate::motion_templates::templates()
                .map(|items| items.len())
                .unwrap_or_default(),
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
        if self.shell.project_id.is_empty() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Sélectionnez un projet natif pour créer un storyboard HyperFrames.",
            );
            if ui.button("Choisir un projet…").clicked() {
                self.shell.screen = Screen::Projects;
            }
            return;
        }
        if let Some(error) = &self.workspaces.motion_template_workspace.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.workspaces.motion_template_workspace.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        ui.horizontal(|ui| {
            ui.label("Qualité de rendu");
            let mut selected = self.workspaces.motion_template_workspace.quality.clone();
            egui::ComboBox::from_id_salt("motion-template-quality")
                .selected_text(if selected == "final" {
                    "Final · 1080p"
                } else {
                    "Aperçu · 540p"
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected, "preview".to_owned(), "Aperçu · 540p");
                    ui.selectable_value(&mut selected, "final".to_owned(), "Final · 1080p");
                });
            if selected != self.workspaces.motion_template_workspace.quality {
                self.workspaces.motion_template_workspace.quality = selected;
                self.workspaces.motion_template_workspace.request_path = None;
                self.workspaces.motion_template_workspace.request_id.clear();
                self.workspaces.motion_template_workspace.preflight = None;
            }
        });
        if let Some(request_path) = &self.workspaces.motion_template_workspace.request_path {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Demande agent : {}", request_path.display()));
                if ui.button("Copier le chemin de demande").clicked() {
                    ui.ctx().copy_text(request_path.display().to_string());
                }
            });
        }
        if let Some(path) = self
            .workspaces
            .motion_template_workspace
            .last_export_path
            .clone()
        {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(path.display().to_string());
                if ui.button("Copier le manifeste").clicked() {
                    match std::fs::read_to_string(&path) {
                        Ok(raw) if raw.len() <= 4 * 1024 * 1024 => ui.ctx().copy_text(raw),
                        Ok(_) => {
                            self.workspaces.motion_template_workspace.error = Some(
                                "Manifeste supérieur à la limite de copie de 4 Mio.".to_owned(),
                            )
                        }
                        Err(error) => {
                            self.workspaces.motion_template_workspace.error =
                                Some(error.to_string())
                        }
                    }
                }
                if ui.button("Résultats >").clicked() {
                    self.shell.screen = Screen::History;
                    self.shell.operations_search = "motion".to_owned();
                    self.refresh_operations();
                }
            });
        }
        let Ok(all_templates) = crate::motion_templates::templates() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Catalogue de templates indisponible.",
            );
            return;
        };
        let categories = crate::motion_templates::catalog()
            .ok()
            .and_then(|catalog| catalog.get("categories").and_then(Value::as_array).cloned())
            .unwrap_or_default();
        let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le brouillon n’a pas pu être chargé.",
            );
            return;
        };
        let mut changed = false;
        let mut do_export = false;
        let mut do_recipe_export = false;
        let mut do_history = false;
        let mut do_prepare_request = false;
        let mut do_prepare_render = false;
        let mut do_add_slot = false;
        let mut remove_slot_index: Option<usize> = None;
        let mut move_slot: Option<(usize, isize)> = None;
        let mut export_media_slot: Option<usize> = None;
        let mut import_media: Option<(&'static str, Option<usize>)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(&mut self.workspaces.motion_template_workspace.search)
                    .hint_text("nom, catégorie, usage, tags…")
                    .desired_width(260.0),
            );
            egui::ComboBox::from_id_salt("motion-template-category")
                .selected_text(
                    if self
                        .workspaces
                        .motion_template_workspace
                        .category_id
                        .is_empty()
                    {
                        "Toutes les catégories"
                    } else {
                        categories
                            .iter()
                            .find(|category| {
                                category.get("id").and_then(Value::as_str)
                                    == Some(
                                        self.workspaces
                                            .motion_template_workspace
                                            .category_id
                                            .as_str(),
                                    )
                            })
                            .and_then(|category| category.get("name"))
                            .and_then(Value::as_str)
                            .unwrap_or("Catégorie")
                    },
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.workspaces.motion_template_workspace.category_id,
                        String::new(),
                        "Toutes les catégories",
                    );
                    for category in &categories {
                        let id = category
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let name = category.get("name").and_then(Value::as_str).unwrap_or(id);
                        ui.selectable_value(
                            &mut self.workspaces.motion_template_workspace.category_id,
                            id.to_owned(),
                            name,
                        );
                    }
                });
            if self.workspaces.motion_template_workspace.category_id == "multi-tool-pipeline" {
                self.workspaces.motion_template_workspace.catalog_mode = "specialized".to_owned();
            } else if !self
                .workspaces
                .motion_template_workspace
                .category_id
                .is_empty()
                && self.workspaces.motion_template_workspace.catalog_mode == "specialized"
            {
                self.workspaces.motion_template_workspace.catalog_mode = "motion".to_owned();
            }
            if ui.button("Importer plusieurs images…").clicked() {
                import_media = Some(("image", None));
            }
            if ui.button("Vidéo de fond…").clicked() {
                import_media = Some(("video", None));
            }
            if ui.button("Audio / narration…").clicked() {
                import_media = Some(("audio", None));
            }
        });
        let query = self
            .workspaces
            .motion_template_workspace
            .search
            .trim()
            .to_lowercase();
        let category_id = self
            .workspaces
            .motion_template_workspace
            .category_id
            .clone();
        let catalog_mode = self
            .workspaces
            .motion_template_workspace
            .catalog_mode
            .clone();
        let pipeline_count = all_templates
            .iter()
            .filter(|item| item.get("pipeline").is_some_and(Value::is_object))
            .count();
        let classic_count = all_templates.len().saturating_sub(pipeline_count);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.workspaces.motion_template_workspace.catalog_mode,
                "motion".to_owned(),
                format!("Templates Motion classiques · {classic_count}"),
            );
            ui.selectable_value(
                &mut self.workspaces.motion_template_workspace.catalog_mode,
                "specialized".to_owned(),
                format!("Chaînes multi-outils · {pipeline_count}"),
            );
            ui.selectable_value(
                &mut self.workspaces.motion_template_workspace.catalog_mode,
                "all".to_owned(),
                format!("Tout · {}", all_templates.len()),
            );
        });
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("motion-template-picker")
                .selected_text(
                    crate::motion_templates::template(&draft.template_id)
                        .ok()
                        .and_then(|item| {
                            item.get("name").and_then(Value::as_str).map(str::to_owned)
                        })
                        .unwrap_or_else(|| draft.template_id.clone()),
                )
                .show_ui(ui, |ui| {
                    for item in all_templates.iter().filter(|item| {
                        let same_category = category_id.is_empty()
                            || item.get("categoryId").and_then(Value::as_str)
                                == Some(category_id.as_str());
                        let is_pipeline = item.get("pipeline").is_some_and(Value::is_object);
                        let same_collection =
                            catalog_mode == "all" || (catalog_mode == "specialized") == is_pipeline;
                        let description = serde_json::to_string(item)
                            .unwrap_or_default()
                            .to_lowercase();
                        same_category
                            && same_collection
                            && (query.is_empty() || description.contains(&query))
                    }) {
                        let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
                        let name = item.get("name").and_then(Value::as_str).unwrap_or(id);
                        if ui.selectable_label(draft.template_id == id, name).clicked()
                            && draft.template_id != id
                        {
                            match draft.switch_template(id) {
                                Ok(()) => changed = true,
                                Err(error) => {
                                    self.workspaces.motion_template_workspace.error = Some(error)
                                }
                            }
                        }
                    }
                });
        });
        if let Ok(template) = crate::motion_templates::template(&draft.template_id) {
            ui.label(
                template
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            let motion_profile = template
                .get("motionProfile")
                .and_then(|value| value.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("Profil non renseigné");
            ui.small(format!(
                "Mouvement {} · profil {} · transition {} · effet {} · disposition {}",
                template
                    .get("motion")
                    .and_then(Value::as_str)
                    .unwrap_or("—"),
                motion_profile,
                template
                    .get("transition")
                    .and_then(Value::as_str)
                    .unwrap_or("—"),
                template
                    .get("effect")
                    .and_then(Value::as_str)
                    .unwrap_or("—"),
                template
                    .get("layout")
                    .and_then(Value::as_str)
                    .unwrap_or("—")
            ));
            if let Some(automation) = template.get("automation") {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(format!(
                        "Automatisation · {} · {}",
                        automation
                            .get("label")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        automation
                            .get("level")
                            .and_then(Value::as_str)
                            .unwrap_or("direct")
                    ));
                    ui.label(
                        automation
                            .get("shortDescription")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                    );
                    ui.small(format!(
                        "Déclencheur : {} · série {} · {} action(s) manuelle(s) estimée(s)",
                        automation
                            .get("trigger")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        if automation
                            .get("batchable")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                        {
                            "prête"
                        } else {
                            "guidée"
                        },
                        automation
                            .get("estimatedManualActions")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    ui.columns(3, |columns| {
                        for (column, key, heading) in [
                            (0, "inputs", "Entrées"),
                            (1, "outputs", "Sorties automatiques"),
                            (2, "parameters", "Paramètres"),
                        ] {
                            columns[column].vertical(|ui| {
                                ui.strong(heading);
                                for item in automation
                                    .get(key)
                                    .and_then(Value::as_array)
                                    .into_iter()
                                    .flatten()
                                    .filter_map(Value::as_str)
                                {
                                    ui.label(format!("• {item}"));
                                }
                            });
                        }
                    });
                });
            }
            if let Some(pipeline) = template.get("pipeline") {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(
                        pipeline
                            .get("label")
                            .and_then(Value::as_str)
                            .unwrap_or("Chaîne multi-outils"),
                    );
                    ui.label(
                        pipeline
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                    );
                    for (index, stage) in pipeline
                        .get("stages")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        ui.small(format!(
                            "{:02}. {} · {} -> {} · {}",
                            index + 1,
                            stage
                                .get("label")
                                .and_then(Value::as_str)
                                .unwrap_or("Outil"),
                            stage
                                .get("role")
                                .and_then(Value::as_str)
                                .unwrap_or("Rôle non renseigné"),
                            stage
                                .get("output")
                                .and_then(Value::as_str)
                                .unwrap_or("Sortie non renseignée"),
                            if stage.get("activation").and_then(Value::as_str) == Some("toujours") {
                                "toujours actif"
                            } else {
                                "selon module"
                            }
                        ));
                    }
                    ui.colored_label(crate::ui_theme::warning(ui), "La chaîne décrit les outils et sorties attendus; chaque moteur spécialisé doit être précontrôlé séparément avant exécution.");
                });
            }
        }
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.heading("Réglages de production");
                ui.label("Titre");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.title)
                            .char_limit(160)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                let mut duration = draft.duration_seconds;
                if ui
                    .add(egui::Slider::new(&mut duration, 5..=180).text("Durée · secondes"))
                    .changed()
                {
                    match draft.set_duration(duration) {
                        Ok(()) => changed = true,
                        Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
                    }
                }
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("motion-template-format")
                        .selected_text(&draft.format)
                        .show_ui(ui, |ui| {
                            for option in ["9:16", "16:9"] {
                                changed |= ui
                                    .selectable_value(&mut draft.format, option.to_owned(), option)
                                    .changed();
                            }
                        });
                    egui::ComboBox::from_id_salt("motion-template-image-mode")
                        .selected_text(if draft.image_mode == "fixed-cadence" {
                            "Storyboard · 2 images/s"
                        } else {
                            "Images fournies"
                        })
                        .show_ui(ui, |ui| {
                            for (value, label) in [
                                ("fixed-cadence", "2 images/s"),
                                ("provided-images", "Images fournies"),
                            ] {
                                if ui
                                    .selectable_label(draft.image_mode == value, label)
                                    .clicked()
                                    && draft.image_mode != value
                                {
                                    match draft.set_image_mode(value) {
                                        Ok(()) => changed = true,
                                        Err(error) => {
                                            self.workspaces.motion_template_workspace.error =
                                                Some(error)
                                        }
                                    }
                                }
                            }
                        });
                });
                egui::ComboBox::from_id_salt("motion-template-bg-mode")
                    .selected_text(if draft.background_mode == "video" {
                        "Fond vidéo"
                    } else {
                        "Série d’images"
                    })
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(
                                &mut draft.background_mode,
                                "image-series".to_owned(),
                                "Série d’images",
                            )
                            .changed();
                        changed |= ui
                            .selectable_value(
                                &mut draft.background_mode,
                                "video".to_owned(),
                                "Fond vidéo",
                            )
                            .changed();
                    });
                changed |= ui
                    .checkbox(&mut draft.show_subtitles, "Afficher le sous-titre")
                    .changed();
                ui.label("Sous-titre");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.subtitle)
                            .char_limit(600)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Accent");
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut draft.accent).desired_width(100.0))
                        .changed();
                    ui.label("Fond");
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut draft.background).desired_width(100.0))
                        .changed();
                });
                ui.label("Texte d’automatisation");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.automation_text)
                            .char_limit(180)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Repère");
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut draft.automation_anchor)
                                .char_limit(180)
                                .desired_width(170.0),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut draft.automation_variant, 1..=3)
                                .text("Variante"),
                        )
                        .changed();
                });
                if draft.background_mode == "video" {
                    ui.label(format!(
                        "Vidéo : {}",
                        if draft.background_video_name.is_empty() {
                            "aucune"
                        } else {
                            &draft.background_video_name
                        }
                    ));
                    changed |= ui
                        .add(
                            egui::Slider::new(
                                &mut draft.background_video_duration_seconds,
                                0.0..=180.0,
                            )
                            .text("Durée · secondes"),
                        )
                        .changed();
                }
                if !draft.voice_name.is_empty() {
                    ui.label(format!("Audio : {}", draft.voice_name));
                }
            });
            columns[1].group(|ui| {
                ui.heading(format!("Storyboard · {} emplacement(s)", draft.slots.len()));
                ui.small(if draft.image_mode == "fixed-cadence" {
                    format!(
                        "{} images requises pour {} s, à 2 images par seconde.",
                        draft.duration_seconds * 2,
                        draft.duration_seconds
                    )
                } else {
                    "Les images fournies sont réparties sur la durée.".to_owned()
                });
                if draft.image_mode == "provided-images"
                    && ui.button("Ajouter un emplacement image").clicked()
                {
                    do_add_slot = true;
                }
                let total_slots = draft.slots.len();
                egui::ScrollArea::vertical()
                    .max_height(370.0)
                    .show(ui, |ui| {
                        for (slot_index, slot) in draft.slots.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{:03} · {}", slot.index, slot.role));
                                if slot.media_name.is_empty() {
                                    ui.colored_label(
                                        crate::ui_theme::warning(ui),
                                        "image manquante",
                                    );
                                } else {
                                    ui.label(&slot.media_name);
                                }
                                if ui.small_button("Choisir image").clicked() {
                                    import_media = Some(("image", Some(slot_index)));
                                }
                                if !slot.media_id.is_empty()
                                    && ui.small_button("Enregistrer copie…").clicked()
                                {
                                    export_media_slot = Some(slot_index);
                                }
                                if ui
                                    .small_button("↑")
                                    .on_hover_text("Déplacer cette image vers le haut")
                                    .clicked()
                                    && slot_index > 0
                                {
                                    move_slot = Some((slot_index, -1));
                                }
                                if ui
                                    .small_button("↓")
                                    .on_hover_text("Déplacer cette image vers le bas")
                                    .clicked()
                                    && slot_index + 1 < total_slots
                                {
                                    move_slot = Some((slot_index, 1));
                                }
                                if draft.image_mode == "provided-images"
                                    && ui.small_button("Retirer").clicked()
                                {
                                    remove_slot_index = Some(slot_index);
                                }
                                egui::ComboBox::from_id_salt(("motion-template-crop", slot.index))
                                    .selected_text(&slot.crop_mode)
                                    .show_ui(ui, |ui| {
                                        changed |= ui
                                            .selectable_value(
                                                &mut slot.crop_mode,
                                                "cover".to_owned(),
                                                "cover · remplir",
                                            )
                                            .changed();
                                        changed |= ui
                                            .selectable_value(
                                                &mut slot.crop_mode,
                                                "contain".to_owned(),
                                                "contain · tout voir",
                                            )
                                            .changed();
                                    });
                            });
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut slot.caption)
                                        .char_limit(240)
                                        .hint_text("Légende de cette image")
                                        .desired_width(f32::INFINITY),
                                )
                                .changed();
                        }
                    });
            });
        });
        match draft.preflight() {
            Ok(preflight) => {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(if preflight.ready {
                        "Précontrôle local · prêt"
                    } else {
                        "Précontrôle local · à compléter"
                    });
                    ui.label(format!(
                        "{} image(s) reçue(s) · cible {} · 30 fps",
                        preflight.supplied_image_count, preflight.expected_image_count
                    ));
                    for blocker in preflight.blockers {
                        ui.colored_label(crate::ui_theme::error(ui), blocker);
                    }
                    for warning in preflight.warnings {
                        ui.colored_label(crate::ui_theme::warning(ui), warning);
                    }
                });
            }
            Err(error) => {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        };
        let local_render_ready = draft.preflight().is_ok_and(|preflight| preflight.ready);
        if ui
            .add_enabled(
                local_render_ready,
                egui::Button::new("Créer la demande v1 et précontrôler HyperFrames"),
            )
            .clicked()
        {
            do_prepare_request = true;
        }
        if let Some(preflight) = &self.workspaces.motion_template_workspace.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.strong("Précontrôle moteur terminé");
                ui.label(format!(
                    "{} · {} × {} · {} s",
                    preflight
                        .get("templateName")
                        .and_then(Value::as_str)
                        .unwrap_or("Template"),
                    preflight.get("width").and_then(Value::as_u64).unwrap_or(0),
                    preflight.get("height").and_then(Value::as_u64).unwrap_or(0),
                    preflight
                        .get("durationSeconds")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if let Some(disk) = preflight.get("disk") {
                    ui.small(format!(
                        "Espace : {} Mio libres · estimation {} Mio",
                        disk.get("availableMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        disk.get("requiredFreeMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                }
                if ui.button("Préparer le plan de rendu allowlisté…").clicked() {
                    do_prepare_render = true;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le manifeste").clicked() {
                match draft.manifest() {
                    Ok(manifest) => ui
                        .ctx()
                        .copy_text(serde_json::to_string_pretty(&manifest).unwrap_or_default()),
                    Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
                }
            }
            if ui
                .button("Enregistrer le manifeste dans les résultats")
                .clicked()
            {
                do_export = true;
            }
            if ui.button("Copier la recette d’automatisation").clicked() {
                match draft.automation_recipe() {
                    Ok(recipe) => ui
                        .ctx()
                        .copy_text(serde_json::to_string_pretty(&recipe).unwrap_or_default()),
                    Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
                }
            }
            if ui
                .button("Enregistrer la recette dans les résultats")
                .clicked()
            {
                do_recipe_export = true;
            }
            if ui.button("Historique Motion >").clicked() {
                do_history = true;
            }
        });
        draft.updated_at = format!(
            "unix-ms:{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        if changed {
            self.persist_motion_template_draft();
        }
        if do_add_slot {
            if let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() {
                if let Err(error) = draft.add_provided_slot() {
                    self.workspaces.motion_template_workspace.error = Some(error);
                } else {
                    self.persist_motion_template_draft();
                }
            }
        }
        if let Some(index) = remove_slot_index {
            if let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() {
                if let Err(error) = draft.remove_provided_slot(index) {
                    self.workspaces.motion_template_workspace.error = Some(error);
                } else {
                    self.persist_motion_template_draft();
                }
            }
        }
        if let Some((index, offset)) = move_slot {
            if let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() {
                if let Err(error) = draft.move_slot(index, offset) {
                    self.workspaces.motion_template_workspace.error = Some(error);
                } else {
                    self.persist_motion_template_draft();
                }
            }
        }
        if let Some((kind, index)) = import_media {
            self.import_motion_template_media(kind, index);
        }
        if let Some(index) = export_media_slot {
            self.export_motion_template_slot_media(index);
        }
        if do_export {
            self.export_motion_template_manifest();
        }
        if do_recipe_export {
            self.export_motion_template_recipe();
        }
        if do_prepare_request {
            self.prepare_motion_template_request();
        }
        if do_prepare_render {
            self.prepare_motion_template_render_action();
        }
        if do_history {
            self.shell.screen = Screen::History;
            self.shell.operations_search = "motion".to_owned();
            self.refresh_operations();
        }
        let motion_artifacts = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id && artifact.tool_id == "motion"
            })
            .cloned()
            .collect::<Vec<_>>();
        if !motion_artifacts.is_empty() {
            ui.add_space(8.0);
            ui.heading(format!(
                "Résultats Motion consultables · {}",
                motion_artifacts.len()
            ));
            for artifact in motion_artifacts {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    self.module_artifact_actions(ui, &artifact);
                });
            }
        }
        self.artifact_video_preview_screen(ui);
        self.render_module_action_form(ui, "motion");
    }
}
