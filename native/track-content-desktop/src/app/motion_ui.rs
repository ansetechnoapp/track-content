//! Native Motion sequence workspace, result handling and egui presentation.
//!
//! Draft state stays on TrackContentApp and SQLite remains the persistence authority.

use super::{
    Screen, TrackContentApp, copy_motion_asset, paint_motion_preview, parse_hex_color,
    parse_run_timestamp_ms,
};
use crate::storage::{Database, OperationRecord};
use eframe::egui;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

impl TrackContentApp {
    fn ensure_motion_workspace_loaded(&mut self) {
        if self.workspaces.motion_workspace.loaded_project_id == self.shell.project_id {
            return;
        }
        self.workspaces.motion_workspace.loaded_project_id = self.shell.project_id.clone();
        self.workspaces.motion_workspace.pending_import = None;
        self.workspaces.motion_workspace.error = None;
        self.workspaces.motion_workspace.notice = None;
        self.workspaces.motion_workspace.last_export_path = None;
        self.workspaces.motion_workspace.request_path = None;
        self.workspaces.motion_workspace.request_id.clear();
        self.workspaces.motion_workspace.request_sha256.clear();
        self.workspaces.motion_workspace.preflight = None;
        self.workspaces.motion_workspace.registered_run_id.clear();
        self.workspaces.motion_workspace.playing_since = None;
        self.workspaces.motion_workspace.preview_progress = 0.0;
        if self.shell.project_id.is_empty() {
            self.workspaces.motion_workspace.expected_revision = 0;
            self.workspaces.motion_workspace.snapshot =
                Some(crate::motion::MotionSnapshot::empty(""));
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.workspaces.motion_workspace.expected_revision = 0;
            self.workspaces.motion_workspace.snapshot =
                Some(crate::motion::MotionSnapshot::empty(&self.shell.project_id));
            self.workspaces.motion_workspace.error = Some(
                "Le projet natif actif n’est pas chargé dans la bibliothèque Desktop.".to_owned(),
            );
            return;
        };
        self.workspaces.motion_workspace.expected_revision = project.current_revision;
        let key = format!("motion-snapshot:{}", self.shell.project_id);
        match Database::open().and_then(|database| database.setting_text(&key)) {
            Ok(Some(raw)) => match serde_json::from_str::<crate::motion::MotionSnapshot>(&raw)
                .and_then(|snapshot| {
                    snapshot.validate(&self.shell.project_id).map_err(|error| {
                        serde_json::Error::io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            error,
                        ))
                    })?;
                    Ok(snapshot)
                }) {
                Ok(snapshot) => self.workspaces.motion_workspace.snapshot = Some(snapshot),
                Err(error) => {
                    self.workspaces.motion_workspace.snapshot =
                        Some(crate::motion::MotionSnapshot::empty(&self.shell.project_id));
                    self.workspaces.motion_workspace.error =
                        Some(format!("Brouillon Motion enregistré illisible : {error}"));
                }
            },
            Ok(None) => {
                self.workspaces.motion_workspace.snapshot =
                    Some(crate::motion::MotionSnapshot::empty(&self.shell.project_id))
            }
            Err(error) => {
                self.workspaces.motion_workspace.snapshot =
                    Some(crate::motion::MotionSnapshot::empty(&self.shell.project_id));
                self.workspaces.motion_workspace.error = Some(error);
            }
        }
        self.restore_motion_sequence_request();
    }

    fn persist_motion_snapshot(&mut self) {
        let Some(snapshot) = self.workspaces.motion_workspace.snapshot.as_ref() else {
            return;
        };
        if let Err(error) = snapshot.validate(&self.shell.project_id) {
            self.workspaces.motion_workspace.error = Some(error);
            return;
        }
        let serialized = match serde_json::to_string(snapshot) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.workspaces.motion_workspace.error = Some(format!(
                    "Impossible de sérialiser le brouillon Motion : {error}"
                ));
                return;
            }
        };
        self.invalidate_stale_motion_sequence_request(&serialized);
        let key = format!("motion-snapshot:{}", self.shell.project_id);
        match Database::open().and_then(|mut database| database.set_setting_text(&key, &serialized))
        {
            Ok(()) => self.workspaces.motion_workspace.error = None,
            Err(error) => self.workspaces.motion_workspace.error = Some(error),
        }
    }

    fn restore_motion_sequence_request(&mut self) {
        let active_key = format!("motion-sequence-active-request:{}", self.shell.project_id);
        let saved = Database::open().and_then(|database| database.setting_text(&active_key));
        let Ok(Some(raw)) = saved else {
            return;
        };
        let saved: Value = match serde_json::from_str(&raw) {
            Ok(saved) => saved,
            Err(_) => return,
        };
        let Some(path) = saved.get("requestPath").and_then(Value::as_str) else {
            return;
        };
        let (request, request_sha256) = match crate::motion::read_sequence_render_request(path) {
            Ok(request) => request,
            Err(_) => return,
        };
        let current_snapshot = self
            .workspaces
            .motion_workspace
            .snapshot
            .as_ref()
            .and_then(|snapshot| serde_json::to_value(snapshot).ok());
        let request_snapshot = serde_json::to_value(&request.snapshot).ok();
        if request.project_id != self.shell.project_id
            || request.expected_revision != self.workspaces.motion_workspace.expected_revision
            || saved.get("requestId").and_then(Value::as_str) != Some(request.request_id.as_str())
            || saved.get("requestSha256").and_then(Value::as_str) != Some(request_sha256.as_str())
            || current_snapshot != request_snapshot
        {
            return;
        }
        self.workspaces.motion_workspace.request_path = Some(path.into());
        self.workspaces.motion_workspace.request_id = request.request_id.clone();
        self.workspaces.motion_workspace.request_sha256 = request_sha256.clone();
        let preflight_key = format!(
            "motion-sequence-preflight:{}:{}",
            request.project_id, request.request_id
        );
        let saved_preflight = Database::open()
            .and_then(|database| database.setting_text(&preflight_key))
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
        self.workspaces.motion_workspace.preflight = saved_preflight.filter(|preflight| {
            crate::motion::validate_sequence_preflight(&request, &request_sha256, preflight).is_ok()
        });
    }

    fn invalidate_stale_motion_sequence_request(&mut self, serialized_snapshot: &str) {
        let Some(path) = self.workspaces.motion_workspace.request_path.clone() else {
            return;
        };
        let current_snapshot: Value = match serde_json::from_str(serialized_snapshot) {
            Ok(snapshot) => snapshot,
            Err(_) => return,
        };
        let still_matches =
            crate::motion::read_sequence_render_request(&path.display().to_string())
                .ok()
                .and_then(|(request, request_sha256)| {
                    let request_snapshot = serde_json::to_value(request.snapshot).ok()?;
                    Some(
                        request.project_id == self.shell.project_id
                            && request.request_id == self.workspaces.motion_workspace.request_id
                            && request_sha256 == self.workspaces.motion_workspace.request_sha256
                            && request.expected_revision
                                == self.workspaces.motion_workspace.expected_revision
                            && request_snapshot == current_snapshot,
                    )
                })
                .unwrap_or(false);
        if still_matches {
            return;
        }
        self.workspaces.motion_workspace.request_path = None;
        self.workspaces.motion_workspace.request_id.clear();
        self.workspaces.motion_workspace.request_sha256.clear();
        self.workspaces.motion_workspace.preflight = None;
        self.workspaces.motion_workspace.registered_run_id.clear();
        if matches!(
            self.shell.module_action_id.as_str(),
            "video.motion-sequence-preflight" | "video.motion-sequence-render"
        ) {
            self.scripts.plan = None;
            self.scripts.pending_approval = None;
        }
        let active_key = format!("motion-sequence-active-request:{}", self.shell.project_id);
        if let Err(error) =
            Database::open().and_then(|mut database| database.set_setting_text(&active_key, ""))
        {
            self.workspaces.motion_workspace.error = Some(format!(
                "Le brouillon Motion a changé; l’ancien précontrôle est invalidé. Le marqueur de reprise n’a pas pu être effacé : {error}"
            ));
        } else {
            self.workspaces.motion_workspace.notice = Some(
                "Le brouillon Motion a changé; créez une nouvelle demande et relancez le précontrôle avant de rendre.".to_owned(),
            );
        }
    }

    fn import_motion_configuration(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Importer une configuration Motion")
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        let result = std::fs::metadata(&path)
            .map_err(|error| format!("Impossible de lire la configuration : {error}"))
            .and_then(|metadata| {
                if metadata.len() > 2 * 1024 * 1024 {
                    return Err("La configuration Motion dépasse la limite de 2 Mio.".to_owned());
                }
                std::fs::read(&path)
                    .map_err(|error| format!("Impossible de lire la configuration : {error}"))
            })
            .and_then(|bytes| crate::motion::import_configuration(&bytes, &self.shell.project_id));
        match result {
            Ok((snapshot, needs_media_relink)) => {
                self.workspaces.motion_workspace.pending_import = Some(snapshot);
                self.workspaces.motion_workspace.error = None;
                self.workspaces.motion_workspace.notice = Some(if needs_media_relink {
                    "Aperçu prêt. Les noms de médias de l’ancien export web sont conservés; resélectionnez les fichiers locaux avant le rendu.".to_owned()
                } else {
                    "Aperçu de configuration prêt; confirmez pour remplacer le brouillon Motion de ce projet.".to_owned()
                });
            }
            Err(error) => self.workspaces.motion_workspace.error = Some(error),
        }
    }

    fn export_motion_configuration(&mut self) {
        let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
            return;
        };
        let request = crate::motion::MotionExportRequest {
            schema_version: 1,
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_workspace.expected_revision,
            snapshot,
        };
        match crate::motion::save_outputs(&request) {
            Ok(saved) => {
                let path = saved.result_dir.join(&saved.artifact.name);
                self.workspaces.motion_workspace.last_export_path = Some(path.clone());
                self.workspaces.motion_workspace.error = None;
                self.workspaces.motion_workspace.notice = Some(format!(
                    "Configuration sauvegardée comme artefact {} · SHA-256 {}.",
                    saved.artifact.artifact_id,
                    &saved.artifact.sha256[..12]
                ));
                self.refresh_operations();
            }
            Err(error) => {
                self.workspaces.motion_workspace.error =
                    Some(format!("L’export Motion a échoué : {error}"))
            }
        }
    }

    fn prepare_motion_sequence_request(&mut self) {
        self.workspaces.motion_workspace.error = None;
        let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
            self.workspaces.motion_workspace.error =
                Some("Le brouillon Motion n’est pas chargé.".to_owned());
            return;
        };
        if self.shell.project_id.trim().is_empty() {
            self.workspaces.motion_workspace.error =
                Some("Sélectionnez un projet natif avant de préparer un rendu Motion.".to_owned());
            return;
        }
        self.persist_motion_snapshot();
        if self.workspaces.motion_workspace.error.is_some() {
            return;
        }
        let request = crate::motion::MotionSequenceRenderRequest {
            format: "track-content-motion-sequence-render-v1".to_owned(),
            schema_version: 1,
            request_id: uuid::Uuid::new_v4().to_string(),
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_workspace.expected_revision,
            snapshot,
        };
        if let Err(error) = crate::motion::validate_sequence_render_request(&request) {
            self.workspaces.motion_workspace.error = Some(error);
            return;
        }
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.workspaces.motion_workspace.error =
                Some("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible de préparer le rendu Motion.".to_owned());
            return;
        };
        let request_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("agent-inputs");
        let request_path = request_dir.join(format!("motion-sequence-{}.json", request.request_id));
        let result = (|| -> Result<String, String> {
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
            let metadata = std::fs::symlink_metadata(&request_dir)
                .map_err(|error| format!("Impossible de contrôler agent-inputs : {error}"))?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err("agent-inputs doit être un dossier local ordinaire.".to_owned());
            }
            let serialized = serde_json::to_vec_pretty(&request)
                .map_err(|error| format!("Impossible de sérialiser la demande Motion : {error}"))?;
            if serialized.len() > 4 * 1024 * 1024 {
                return Err("La demande Motion dépasse 4 Mio.".to_owned());
            }
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&request_path)
                .map_err(|error| {
                    format!("Impossible de créer le fichier de demande Motion : {error}")
                })?;
            if let Err(error) = file.write_all(&serialized).and_then(|_| file.sync_all()) {
                drop(file);
                let cleanup = std::fs::remove_file(&request_path).err();
                return Err(match cleanup {
                    Some(cleanup) => format!(
                        "Écriture de la demande Motion incomplète : {error}; le fichier partiel n’a pas pu être supprimé : {cleanup}"
                    ),
                    None => format!("Écriture de la demande Motion incomplète : {error}"),
                });
            }
            Ok(format!("{:x}", Sha256::digest(&serialized)))
        })();
        let request_sha256 = match result {
            Ok(hash) => hash,
            Err(error) => {
                self.workspaces.motion_workspace.error = Some(error);
                return;
            }
        };
        let active_request_key =
            format!("motion-sequence-active-request:{}", self.shell.project_id);
        let active_request = json!({
            "requestPath": request_path.display().to_string(),
            "requestId": request.request_id,
            "requestSha256": request_sha256,
        });
        let saved_active_request = serde_json::to_string(&active_request)
            .map_err(|error| error.to_string())
            .and_then(|serialized| {
                Database::open()?.set_setting_text(&active_request_key, &serialized)
            });
        if let Err(error) = saved_active_request {
            let cleanup = std::fs::remove_file(&request_path).err();
            self.workspaces.motion_workspace.error = Some(match cleanup {
                Some(cleanup) => format!(
                    "La demande Motion n’a pas pu être reprise : {error}; fichier partiel conservé à {} ({cleanup})",
                    request_path.display()
                ),
                None => format!("La demande Motion n’a pas pu être reprise : {error}"),
            });
            return;
        }
        self.workspaces.motion_workspace.request_path = Some(request_path.clone());
        self.workspaces.motion_workspace.request_id = request.request_id;
        self.workspaces.motion_workspace.request_sha256 = request_sha256;
        self.workspaces.motion_workspace.preflight = None;
        self.workspaces.motion_workspace.registered_run_id.clear();
        let script_id = "video.motion-sequence-preflight";
        let request_path_text = request_path.display().to_string();
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path_text.clone());
        self.scripts.plan = None;
        self.workspaces.motion_workspace.notice = Some("Demande Motion v1 créée et enregistrée dans agent-inputs. Vérifiez maintenant le précontrôle local.".to_owned());
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({
                "script_id": script_id,
                "inputs": {"requestPath": request_path_text},
            }),
        );
    }

    fn prepare_motion_sequence_render_action(&mut self) {
        let Some(request_path) = self.workspaces.motion_workspace.request_path.clone() else {
            self.workspaces.motion_workspace.error = Some(
                "Créez une nouvelle demande Motion et terminez son précontrôle avant le rendu."
                    .to_owned(),
            );
            return;
        };
        let (request, request_sha256) = match crate::motion::read_sequence_render_request(
            &request_path.display().to_string(),
        ) {
            Ok(request) => request,
            Err(error) => {
                self.workspaces.motion_workspace.error = Some(error);
                return;
            }
        };
        let current_snapshot = self
            .workspaces
            .motion_workspace
            .snapshot
            .as_ref()
            .and_then(|snapshot| serde_json::to_value(snapshot).ok());
        let request_snapshot = serde_json::to_value(&request.snapshot).ok();
        let Some(preflight) = self.workspaces.motion_workspace.preflight.as_ref() else {
            self.workspaces.motion_workspace.error =
                Some("Le précontrôle Motion doit réussir avant de préparer le rendu.".to_owned());
            return;
        };
        if request.request_id != self.workspaces.motion_workspace.request_id
            || request_sha256 != self.workspaces.motion_workspace.request_sha256
            || request.project_id != self.shell.project_id
            || request.expected_revision != self.workspaces.motion_workspace.expected_revision
            || current_snapshot != request_snapshot
        {
            self.workspaces.motion_workspace.error = Some("Le projet, le brouillon ou la demande a changé depuis le précontrôle; préparez une nouvelle demande.".to_owned());
            return;
        }
        if let Err(error) =
            crate::motion::validate_sequence_preflight(&request, &request_sha256, preflight)
        {
            self.workspaces.motion_workspace.error = Some(error);
            return;
        }
        let script_id = "video.motion-sequence-render";
        let request_path_text = request_path.display().to_string();
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path_text.clone());
        self.scripts.plan = None;
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({
                "script_id": script_id,
                "inputs": {"requestPath": request_path_text},
            }),
        );
    }

    pub(super) fn process_motion_sequence_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "video.motion-sequence-preflight" | "video.motion-sequence-render"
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
        let run_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let request_path = run
            .pointer("/inputs/requestPath")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if script_id == "video.motion-sequence-preflight" {
            if status != "completed" {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.preflight = None;
                    self.workspaces.motion_workspace.error = Some(
                        run.get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("Le précontrôle Motion a échoué.")
                            .to_owned(),
                    );
                }
                return;
            }
            let Some(preflight) = run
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
            else {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.error =
                        Some("Le précontrôle Motion s’est terminé sans reçu JSON.".to_owned());
                }
                return;
            };
            let Ok((request, request_sha256)) =
                crate::motion::read_sequence_render_request(request_path)
            else {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.error = Some(
                        "La demande Motion du précontrôle est illisible ou périmée.".to_owned(),
                    );
                }
                return;
            };
            let valid_run_identity = !run_project_id.is_empty()
                && request.project_id == run_project_id
                && run
                    .get("runId")
                    .and_then(Value::as_str)
                    .is_some_and(|id| !id.is_empty());
            if !valid_run_identity {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.error = Some(
                        "Le précontrôle Motion appartient à un autre projet ou run.".to_owned(),
                    );
                }
                return;
            }
            if let Err(error) =
                crate::motion::validate_sequence_preflight(&request, &request_sha256, &preflight)
            {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.preflight = None;
                    self.workspaces.motion_workspace.error = Some(error);
                }
                return;
            }
            let serialized = match serde_json::to_string(&preflight) {
                Ok(serialized) => serialized,
                Err(error) => {
                    if self.shell.project_id == run_project_id {
                        self.workspaces.motion_workspace.error = Some(format!(
                            "Impossible d’enregistrer le précontrôle Motion : {error}"
                        ));
                    }
                    return;
                }
            };
            let preflight_key = format!(
                "motion-sequence-preflight:{}:{}",
                request.project_id, request.request_id
            );
            if let Err(error) = Database::open()
                .and_then(|mut database| database.set_setting_text(&preflight_key, &serialized))
            {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.error = Some(format!(
                        "Le précontrôle Motion a réussi mais n’a pas pu être conservé : {error}"
                    ));
                }
                return;
            }
            if self.shell.project_id == run_project_id
                && self.workspaces.motion_workspace.request_id == request.request_id
                && self.workspaces.motion_workspace.request_sha256 == request_sha256
            {
                self.workspaces.motion_workspace.preflight = Some(preflight);
                self.workspaces.motion_workspace.error = None;
                self.workspaces.motion_workspace.notice = Some("Précontrôle Motion réussi : demande, médias, runtime, destination et ressources vérifiés.".to_owned());
            }
            return;
        }

        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty() || self.workspaces.motion_workspace.registered_run_id == run_id {
            return;
        }
        let run_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let operation_id = format!("motion-sequence-render-{run_id}");
        if !run_project_id.is_empty()
            && Database::open()
                .and_then(|database| {
                    database.has_operation(&operation_id, run_project_id, "motion")
                })
                .unwrap_or(false)
        {
            if self.shell.project_id == run_project_id {
                self.workspaces.motion_workspace.registered_run_id = run_id.to_owned();
            }
            return;
        }
        let request_result = crate::motion::read_sequence_render_request(request_path);
        let request_for_failure = request_result
            .as_ref()
            .ok()
            .map(|(request, _)| request.clone());
        let result = if status == "completed" {
            request_result
                .clone()
                .and_then(|(request, request_sha256)| {
                    if request.project_id != run_project_id {
                        return Err(
                            "Le reçu Motion appartient à un autre projet que l’exécution Desktop."
                                .to_owned(),
                        );
                    }
                    let preflight_key = format!(
                        "motion-sequence-preflight:{}:{}",
                        request.project_id, request.request_id
                    );
                    let preflight = Database::open()
                        .and_then(|database| database.setting_text(&preflight_key))?
                        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                        .ok_or_else(|| {
                            "Le précontrôle approuvé Motion est absent; relancez le précontrôle."
                                .to_owned()
                        })?;
                    let receipt = run
                        .get("logs")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .rev()
                        .filter(|entry| {
                            entry.get("stream").and_then(Value::as_str) == Some("stdout")
                        })
                        .find_map(|entry| {
                            entry
                                .get("message")
                                .and_then(Value::as_str)
                                .and_then(|line| serde_json::from_str::<Value>(line).ok())
                        })
                        .ok_or_else(|| {
                            "Le renderer Motion s’est terminé sans reçu WebM JSON.".to_owned()
                        })?;
                    let expected_resources = run.get("resources").ok_or_else(|| {
                        "Le plan de ressources enregistré pour ce rendu Motion est absent."
                            .to_owned()
                    })?;
                    crate::motion::save_sequence_render_receipt(
                        &request,
                        &request_sha256,
                        &preflight,
                        &receipt,
                        expected_resources,
                        run_id,
                        run.get("startedAt").and_then(parse_run_timestamp_ms),
                        run.get("completedAt").and_then(parse_run_timestamp_ms),
                    )
                })
        } else {
            Err(run
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Le rendu Motion a échoué ou a été annulé.")
                .to_owned())
        };
        match result {
            Ok(saved) => {
                self.workspaces.motion_workspace.registered_run_id = run_id.to_owned();
                if self.shell.project_id == saved.operation.project_id {
                    self.workspaces.motion_workspace.error = None;
                    self.workspaces.motion_workspace.notice = Some(format!(
                        "WebM vérifié et inscrit dans l’opération {} · SHA-256 {}.",
                        saved.operation.operation_id,
                        &saved.artifact.sha256[..12]
                    ));
                    if let Ok(artifacts) = Database::open()
                        .and_then(|database| database.list_artifacts(&self.shell.project_id))
                    {
                        self.shell.artifacts = artifacts;
                    }
                    self.refresh_operations();
                }
            }
            Err(error) => {
                let saved_failure =
                    self.record_motion_sequence_failed_operation(run, &error, request_for_failure);
                if saved_failure {
                    self.workspaces.motion_workspace.registered_run_id = run_id.to_owned();
                }
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.error = Some(if saved_failure {
                        error
                    } else {
                        format!("{error} · l’état terminal n’a pas pu être inscrit dans SQLite.")
                    });
                    self.refresh_operations();
                }
            }
        }
        if matches!(
            self.shell.module_action_id.as_str(),
            "video.motion-sequence-preflight" | "video.motion-sequence-render"
        ) {
            self.shell.module_action_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
    }

    fn record_motion_sequence_failed_operation(
        &mut self,
        run: &Value,
        reason: &str,
        request: Option<crate::motion::MotionSequenceRenderRequest>,
    ) -> bool {
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if project_id.is_empty()
            || project_id == "desktop-global"
            || run_id.is_empty()
            || run_id.len() > 150
            || !run_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return false;
        }
        let created_at = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let operation = OperationRecord {
            operation_id: format!("motion-sequence-render-{run_id}"),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "motion".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({
                "action": "render-sequences-webm",
                "format": request.as_ref().map(|request| request.snapshot.format.as_str()),
                "sceneKeys": request.as_ref().map(|request| if request.snapshot.active_view == "montage" { request.snapshot.montage.clone() } else { vec![request.snapshot.selected_key.clone()] }),
            }),
            inputs: json!({
                "requestId": request.as_ref().map(|request| request.request_id.as_str()),
                "expectedRevision": request.as_ref().map(|request| request.expected_revision),
                "requestPath": run.pointer("/inputs/requestPath"),
            }),
            outputs: json!({}),
            error: Some(reason.to_owned()),
            created_at_ms: created_at,
            started_at_ms: started_at,
            completed_at_ms: completed_at,
            duration_ms: started_at
                .zip(completed_at)
                .map(|(start, end)| end.saturating_sub(start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => true,
            Err(error) => {
                if self.shell.project_id == project_id {
                    self.workspaces.motion_workspace.error =
                        Some(format!("{reason} · l’échec SQLite : {error}"));
                }
                false
            }
        }
    }

    fn import_motion_media(&mut self, kind: &str) {
        let filter = match kind {
            "image" => ("Images", vec!["png", "jpg", "jpeg", "webp"]),
            "video" => ("Vidéos", vec!["mp4", "mov", "webm"]),
            _ => ("Audio", vec!["mp3", "wav", "m4a", "flac"]),
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(format!("Ajouter un média Motion · {kind}"))
            .add_filter(filter.0, &filter.1)
            .pick_file()
        else {
            return;
        };
        let result = copy_motion_asset(&path, &self.shell.project_id, kind);
        match result {
            Ok(asset) => {
                if let Some(snapshot) = self.workspaces.motion_workspace.snapshot.as_mut() {
                    if let Some(draft) = snapshot.selected_draft_mut() {
                        match kind {
                            "image" => draft.image = Some(asset.clone()),
                            "video" => draft.video = Some(asset.clone()),
                            _ => draft.audio = Some(asset.clone()),
                        }
                    }
                }
                self.workspaces.motion_workspace.notice = Some(format!(
                    "Média copié dans Desktop · {} · SHA-256 {}.",
                    asset.name,
                    &asset.sha256[..12]
                ));
                self.workspaces.motion_workspace.error = None;
                self.persist_motion_snapshot();
            }
            Err(error) => self.workspaces.motion_workspace.error = Some(error),
        }
    }

    pub(super) fn tick_motion_preview(&mut self, ctx: &egui::Context) {
        let Some(started) = self.workspaces.motion_workspace.playing_since else {
            return;
        };
        let duration = self
            .workspaces
            .motion_workspace
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.selected_draft())
            .map(|draft| draft.duration as f64)
            .unwrap_or(1.0)
            .max(0.1);
        let elapsed = started.elapsed().as_secs_f64();
        self.workspaces.motion_workspace.preview_progress =
            (elapsed / duration).clamp(0.0, 1.0) as f32;
        if elapsed >= duration {
            self.workspaces.motion_workspace.playing_since = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    pub(super) fn motion_module_screen(&mut self, ui: &mut egui::Ui) {
        if self.workspaces.motion_template_workspace.active {
            self.motion_templates_screen(ui);
            return;
        }
        self.ensure_motion_workspace_loaded();
        let project_id = self.shell.project_id.clone();
        let draft_id = self.shell.draft_id.clone();
        let mut persist = false;
        let mut do_export = false;
        let mut do_import = false;
        let mut do_prepare_sequence_request = false;
        let mut do_prepare_sequence_render = false;
        let mut confirm_import = false;
        let mut cancel_import = false;
        let mut pick_media: Option<&'static str> = None;
        ui.heading("Motion Studio");
        ui.label("Éditeur natif · brouillon isolé par projectId · 53 séquences · médias conservés dans Desktop");
        if ui
            .button("Ouvrir les 123 templates vidéo HyperFrames >")
            .clicked()
        {
            self.workspaces.motion_template_workspace.active = true;
            self.ensure_motion_template_draft_loaded();
            return;
        }
        let has_active_project = self
            .project_catalog
            .projects
            .iter()
            .any(|project| project.project_id == project_id);
        if !has_active_project {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new("CONTEXTE REQUIS")
                        .small()
                        .color(crate::ui_theme::warning(ui)),
                );
                ui.heading("Aucun projet Motion actif");
                ui.label(
                    "Les séquences et le brouillon Motion sont enregistrés séparément pour chaque projet. Aucun projet n’est sélectionné.",
                );
                if ui.button("Choisir un projet natif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            return;
        }
        ui.label(format!(
            "projectId : {} · draftId CapCut : {}",
            project_id,
            if draft_id.is_empty() {
                "aucun"
            } else {
                draft_id.as_str()
            }
        ));
        let workspace = &mut self.workspaces.motion_workspace;
        if let Some(error) = &workspace.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &workspace.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(path) = workspace.last_export_path.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Dernier résultat : {}", path.display()));
                if ui.button("Copier le JSON").clicked() {
                    match std::fs::read_to_string(&path) {
                        Ok(raw) if raw.len() <= 4 * 1024 * 1024 => { ui.ctx().copy_text(raw); workspace.notice = Some("JSON Motion copié dans le presse-papiers.".to_owned()); }
                        Ok(_) => workspace.error = Some("Le JSON dépasse la limite de copie de 4 Mio; utilisez le fichier d’artefact.".to_owned()),
                        Err(error) => workspace.error = Some(format!("Impossible de lire l’artefact Motion : {error}")),
                    }
                }
                if ui.button("Ouvrir le dossier du résultat").clicked() {
                    if let Some(parent) = path.parent() {
                        if let Err(error) = Command::new("explorer.exe").arg(parent).spawn() { workspace.error = Some(format!("Impossible d’ouvrir le dossier du résultat : {error}")); }
                    }
                }
            });
        }
        let Some(snapshot) = workspace.snapshot.as_mut() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le brouillon Motion n’a pas pu être chargé.",
            );
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button("Preset pro · Maison 5 s").clicked() {
                let _ = snapshot.select("house-5s-pro");
                snapshot.format = "9:16".to_owned();
                snapshot.montage = vec!["house-5s-pro".to_owned()];
                snapshot.active_view = "editor".to_owned();
                persist = true;
            }
            if ui
                .selectable_label(snapshot.active_view == "editor", "Éditeur de séquence")
                .clicked()
            {
                snapshot.active_view = "editor".to_owned();
                persist = true;
            }
            if ui
                .selectable_label(
                    snapshot.active_view == "montage",
                    format!("Montage · {}", snapshot.montage.len()),
                )
                .clicked()
            {
                snapshot.active_view = "montage".to_owned();
                persist = true;
            }
            egui::ComboBox::from_id_salt("motion-format")
                .selected_text(&snapshot.format)
                .show_ui(ui, |ui| {
                    for format in &crate::motion::catalog().formats {
                        if ui
                            .selectable_value(&mut snapshot.format, format.clone(), format)
                            .changed()
                        {
                            persist = true;
                        }
                    }
                });
            if ui.button("Importer une configuration").clicked() {
                do_import = true;
            }
            if ui.button("Exporter la configuration").clicked() {
                do_export = true;
            }
            if ui
                .add_enabled(
                    snapshot.validate(&project_id).is_ok(),
                    egui::Button::new("Préparer un rendu WebM…"),
                )
                .clicked()
            {
                do_prepare_sequence_request = true;
            }
        });
        if let Some(preflight) = workspace.preflight.as_ref() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Précontrôle du rendu WebM");
                let scenes = preflight
                    .get("scene_keys")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" · ")
                    })
                    .unwrap_or_else(|| "Séquences inconnues".to_owned());
                ui.label(format!(
                    "{} · {} × {} · {} fps · {:.2} s",
                    scenes,
                    preflight.get("width").and_then(Value::as_u64).unwrap_or(0),
                    preflight.get("height").and_then(Value::as_u64).unwrap_or(0),
                    preflight.get("fps").and_then(Value::as_u64).unwrap_or(0),
                    preflight
                        .get("duration_seconds")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                ));
                if let Some(disk) = preflight.get("disk") {
                    ui.small(format!(
                        "Disque : {} Mio libres · estimation {} Mio",
                        disk.get("available_mib")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        disk.get("required_free_mib")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    ));
                }
                if ui.button("Préparer le plan de rendu WebM…").clicked() {
                    do_prepare_sequence_render = true;
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Rechercher une animation");
            persist |= ui.text_edit_singleline(&mut workspace.search).changed();
        });
        let query = workspace.search.trim().to_lowercase();
        let families: Vec<String> = crate::motion::catalog()
            .sequences
            .iter()
            .map(|item| item.family.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        egui::ScrollArea::horizontal()
            .max_height(92.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for family in &families {
                        let mut header = false;
                        for sequence in crate::motion::catalog()
                            .sequences
                            .iter()
                            .filter(|item| item.family == *family)
                        {
                            if !query.is_empty()
                                && !format!(
                                    "{} {} {}",
                                    sequence.title, sequence.family, sequence.description
                                )
                                .to_lowercase()
                                .contains(&query)
                            {
                                continue;
                            }
                            if !header {
                                ui.separator();
                                ui.strong(family);
                                header = true;
                            }
                            if ui
                                .selectable_label(
                                    snapshot.selected_key == sequence.key,
                                    &sequence.title,
                                )
                                .clicked()
                            {
                                let _ = snapshot.select(&sequence.key);
                                persist = true;
                            }
                        }
                    }
                });
            });

        if snapshot.active_view == "montage" {
            ui.heading("Montage de séquences");
            let montage_items = snapshot.montage.clone();
            ui.horizontal_wrapped(|ui| {
                for (index, key) in montage_items.iter().enumerate() {
                    if let Some(sequence) = crate::motion::sequence(key) {
                        let title = sequence.title.clone();
                        let duration = snapshot
                            .drafts
                            .get(key)
                            .map(|draft| draft.duration)
                            .unwrap_or(sequence.duration);
                        let item_label =
                            format!("{:02} · {} · {:.1} s", index + 1, title, duration);
                        let item_key = key.clone();
                        crate::ui_theme::workspace_panel(ui, |ui| {
                            if ui.button(item_label).clicked() {
                                let _ = snapshot.select(&item_key);
                                snapshot.active_view = "editor".to_owned();
                                persist = true;
                            }
                            ui.horizontal(|ui| {
                                if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() {
                                    snapshot.montage.swap(index, index - 1);
                                    persist = true;
                                }
                                if ui
                                    .add_enabled(
                                        index + 1 < snapshot.montage.len(),
                                        egui::Button::new("↓"),
                                    )
                                    .clicked()
                                {
                                    snapshot.montage.swap(index, index + 1);
                                    persist = true;
                                }
                                if ui
                                    .add_enabled(
                                        snapshot.montage.len() > 1,
                                        egui::Button::new("Retirer"),
                                    )
                                    .clicked()
                                {
                                    snapshot.montage.remove(index);
                                    persist = true;
                                }
                            });
                        });
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Ajouter la séquence sélectionnée au montage")
                    .clicked()
                    && !snapshot.selected_key.is_empty()
                    && snapshot.montage.len() < 100
                {
                    snapshot.montage.push(snapshot.selected_key.clone());
                    persist = true;
                }
                ui.label(format!(
                    "Durée totale : {:.1} s",
                    snapshot
                        .montage
                        .iter()
                        .map(|key| snapshot
                            .drafts
                            .get(key)
                            .map(|draft| draft.duration)
                            .or_else(|| crate::motion::sequence(key).map(|item| item.duration))
                            .unwrap_or_default())
                        .sum::<f32>()
                ));
            });
        } else if let Some(sequence) = snapshot.selected_sequence().cloned() {
            let selected_key = snapshot.selected_key.clone();
            let snapshot_format = snapshot.format.clone();
            ui.horizontal_wrapped(|ui| {
                if ui.button("+ Ajouter au montage").clicked() && snapshot.montage.len() < 100 {
                    snapshot.montage.push(selected_key.clone());
                    persist = true;
                }
                if ui.button("Lire / rejouer").clicked() {
                    workspace.preview_progress = 0.0;
                    workspace.playing_since = Some(Instant::now());
                }
                if workspace.playing_since.is_some() {
                    if ui.button("Pause").clicked() {
                        workspace.playing_since = None;
                    }
                } else if workspace.preview_progress < 1.0
                    && workspace.preview_progress > 0.0
                    && ui.button("Reprendre").clicked()
                {
                    let duration = snapshot
                        .selected_draft()
                        .map(|draft| draft.duration as f64)
                        .unwrap_or(3.0)
                        .max(0.1);
                    workspace.playing_since = Instant::now().checked_sub(Duration::from_secs_f64(
                        duration * workspace.preview_progress as f64,
                    ));
                }
                ui.label(format!(
                    "Scène : {} · {:.1} s",
                    sequence.title,
                    snapshot
                        .selected_draft()
                        .map(|draft| draft.duration)
                        .unwrap_or(sequence.duration)
                ));
            });
            if let Some(draft) = snapshot.selected_draft_mut() {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.heading("Aperçu animé natif");
                    paint_motion_preview(ui, &sequence, draft, workspace.preview_progress);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Format {} · style {}/6 · mouvement {} · intensité {}%", snapshot_format, draft.style_variant, draft.animation_mode, draft.intensity));
                        ui.label("Aperçu egui des textes, couleurs, format et timing; la composition spécialisée de chaque WebM reste à porter.");
                    });
                });
                ui.columns(2, |columns| {
                    columns[0].group(|ui| {
                        ui.heading("Contenu et médias");
                        for (key, label, multiline) in crate::motion::sequence_fields(&sequence.key)
                        {
                            let value = draft.values.entry(key.to_owned()).or_default();
                            ui.label(label);
                            if multiline {
                                persist |= ui
                                    .add_sized(
                                        [ui.available_width(), 64.0],
                                        egui::TextEdit::multiline(value),
                                    )
                                    .changed();
                            } else {
                                persist |= ui.text_edit_singleline(value).changed();
                            }
                        }
                        if sequence.key == "house-5s-pro"
                            && ui
                                .button(format!(
                                    "{} vidéo réelle (5 s)",
                                    draft
                                        .video
                                        .as_ref()
                                        .map(|asset| asset.name.as_str())
                                        .unwrap_or("Choisir vidéo")
                                ))
                                .clicked()
                        {
                            pick_media = Some("video");
                        }
                        if matches!(
                            sequence.key.as_str(),
                            "house-5s-pro"
                                | "image-markers"
                                | "before-after"
                                | "split-image-text"
                                | "card-neon"
                                | "card-soft"
                        ) && ui
                            .button(format!(
                                "{}",
                                draft
                                    .image
                                    .as_ref()
                                    .map(|asset| format!("Image · {}", asset.name))
                                    .unwrap_or_else(|| "Ajouter une image".to_owned())
                            ))
                            .clicked()
                        {
                            pick_media = Some("image");
                        }
                        if ui
                            .button(format!(
                                "{}",
                                draft
                                    .audio
                                    .as_ref()
                                    .map(|asset| format!("Audio · {}", asset.name))
                                    .unwrap_or_else(|| "Ajouter une piste audio".to_owned())
                            ))
                            .clicked()
                        {
                            pick_media = Some("audio");
                        }
                    });
                    columns[1].group(|ui| {
                        ui.heading("Style et timing");
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Variante");
                            for variant in 1..=6 {
                                if ui
                                    .selectable_value(
                                        &mut draft.style_variant,
                                        variant,
                                        variant.to_string(),
                                    )
                                    .changed()
                                {
                                    persist = true;
                                }
                            }
                        });
                        egui::ComboBox::from_id_salt("motion-palette")
                            .selected_text(
                                &crate::motion::catalog().palettes[draft.palette_index].name,
                            )
                            .show_ui(ui, |ui| {
                                for (index, palette) in
                                    crate::motion::catalog().palettes.iter().enumerate()
                                {
                                    if ui
                                        .selectable_value(
                                            &mut draft.palette_index,
                                            index,
                                            &palette.name,
                                        )
                                        .changed()
                                    {
                                        draft.background_color = palette.background.clone();
                                        draft.accent_color = palette.colors[0].clone();
                                        draft.secondary_color = palette.colors[3].clone();
                                        persist = true;
                                    }
                                }
                            });
                        egui::ComboBox::from_id_salt("motion-font")
                            .selected_text(&draft.font)
                            .show_ui(ui, |ui| {
                                for font in &crate::motion::catalog().fonts {
                                    if ui
                                        .selectable_value(&mut draft.font, font.clone(), font)
                                        .changed()
                                    {
                                        persist = true;
                                    }
                                }
                            });
                        egui::ComboBox::from_id_salt("motion-background-mode")
                            .selected_text(&draft.background_mode)
                            .show_ui(ui, |ui| {
                                for mode in &crate::motion::catalog().background_modes {
                                    if ui
                                        .selectable_value(
                                            &mut draft.background_mode,
                                            mode.clone(),
                                            mode,
                                        )
                                        .changed()
                                    {
                                        draft.transparent = mode == "transparent";
                                        persist = true;
                                    }
                                }
                            });
                        egui::ComboBox::from_id_salt("motion-animation-mode")
                            .selected_text(&draft.animation_mode)
                            .show_ui(ui, |ui| {
                                for mode in &crate::motion::catalog().animation_modes {
                                    if ui
                                        .selectable_value(
                                            &mut draft.animation_mode,
                                            mode.clone(),
                                            mode,
                                        )
                                        .changed()
                                    {
                                        persist = true;
                                    }
                                }
                            });
                        ui.horizontal(|ui| {
                            ui.label("Fond");
                            let mut color = parse_hex_color(&draft.background_color)
                                .unwrap_or(egui::Color32::BLACK);
                            if ui.color_edit_button_srgba(&mut color).changed() {
                                draft.background_color =
                                    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                                persist = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Accent");
                            let mut color = parse_hex_color(&draft.accent_color)
                                .unwrap_or(egui::Color32::WHITE);
                            if ui.color_edit_button_srgba(&mut color).changed() {
                                draft.accent_color =
                                    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                                persist = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Secondaire");
                            let mut color = parse_hex_color(&draft.secondary_color)
                                .unwrap_or(egui::Color32::WHITE);
                            if ui.color_edit_button_srgba(&mut color).changed() {
                                draft.secondary_color =
                                    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                                persist = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Durée");
                            persist |= ui
                                .add(egui::Slider::new(&mut draft.duration, 1.0..=8.0).suffix(" s"))
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Intensité");
                            persist |= ui
                                .add(egui::Slider::new(&mut draft.intensity, 10..=100).suffix("%"))
                                .changed();
                        });
                        persist |= ui
                            .checkbox(&mut draft.transparent, "Exporter avec fond transparent")
                            .changed();
                        if draft.transparent {
                            draft.background_mode = "transparent".to_owned();
                        }
                        if ui
                            .button("Réinitialiser les réglages de cette scène")
                            .clicked()
                        {
                            *draft = crate::motion::MotionSceneDraft::for_sequence(&sequence);
                            persist = true;
                        }
                    });
                });
            }
        } else {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aucune séquence active");
                ui.label(
                    "Recherchez dans la bibliothèque puis choisissez l’une des 53 animations.",
                );
            });
        }
        let pending_import_preview = workspace.pending_import.clone();
        if let Some(snapshot) = pending_import_preview.as_ref() {
            ui.separator();
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aperçu de l’import");
                ui.label(format!(
                    "Projet {} · séquence {} · format {} · {} entrée(s) de montage",
                    snapshot.project_id,
                    snapshot
                        .selected_sequence()
                        .map(|item| item.title.as_str())
                        .unwrap_or("aucune"),
                    snapshot.format,
                    snapshot.montage.len()
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button("Confirmer et remplacer le brouillon courant")
                        .clicked()
                    {
                        confirm_import = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel_import = true;
                    }
                });
            });
        }
        if cancel_import {
            workspace.pending_import = None;
        }
        let imported_snapshot = if confirm_import {
            workspace.pending_import.take()
        } else {
            None
        };
        let _ = workspace;
        if persist {
            self.persist_motion_snapshot();
        }
        if do_import {
            self.import_motion_configuration();
        }
        if do_export {
            self.export_motion_configuration();
        }
        if do_prepare_sequence_request {
            self.prepare_motion_sequence_request();
        }
        if do_prepare_sequence_render {
            self.prepare_motion_sequence_render_action();
        }
        if let Some(imported) = imported_snapshot {
            self.workspaces.motion_workspace.snapshot = Some(imported);
            self.persist_motion_snapshot();
            self.workspaces.motion_workspace.notice = Some(
                "Configuration importée et sauvegardée dans SQLite pour ce projet.".to_owned(),
            );
        }
        if let Some(kind) = pick_media {
            self.import_motion_media(kind);
        }
        ui.separator();
        ui.label("Les 53 séquences Motion disposent d’un précontrôle et d’un rendu WebM HyperFrames approuvé, avec validation du reçu et historique SQLite. Les 123 templates HyperFrames sont disponibles dans leur écran dédié; les commandes d’overlay restent accessibles ci-dessous.");
        self.render_module_action_shortcuts(ui, "motion");
    }
}
