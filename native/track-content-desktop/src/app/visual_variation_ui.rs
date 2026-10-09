//! Visual variation request, result, and review UI.

use super::{
    ArtifactRecord, BTreeSet, Command, Database, Digest, OperationRecord, PathBuf, Screen, Sha256,
    TrackContentApp, Value, egui, json, local_desktop_artifact_path, local_voice_request_metadata,
    local_voice_sync_request, parse_run_timestamp_ms, saved_voice_auditions, script_stdout_json,
    visual_watcher_heartbeat_is_stale, visual_watcher_heartbeat_label, visual_watcher_status_label,
    voice_tts_batch_result_artifacts, voice_tts_preflight_matches, voice_tts_preflight_request_id,
    voice_tts_result_artifacts,
};

impl TrackContentApp {
    pub(super) fn sync_visual_variation_inputs(&mut self) {
        if self.visual_variation.loaded_project_id != self.shell.project_id {
            self.visual_variation.loaded_project_id = self.shell.project_id.clone();
            self.visual_variation.report = None;
            self.visual_variation.preflight = None;
            self.visual_variation.selected_ids.clear();
            self.visual_variation.watcher_receipt = None;
            self.visual_variation.error = None;
            self.visual_variation.notice = None;
            self.visual_variation.registered_run_id.clear();
            self.scripts.plan = None;
            self.scripts.inputs.clear();
        }
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        self.scripts
            .inputs
            .insert("projectId".to_owned(), self.shell.project_id.clone());
        self.scripts.inputs.insert(
            "draftId".to_owned(),
            project
                .and_then(|item| item.draft_id.clone())
                .unwrap_or_default(),
        );
        self.scripts.inputs.insert(
            "projectTitle".to_owned(),
            project.map(|item| item.title.clone()).unwrap_or_default(),
        );
        let media_ids: Vec<&str> = self
            .visual_variation
            .selected_ids
            .iter()
            .map(String::as_str)
            .collect();
        self.scripts.inputs.insert(
            "mediaIds".to_owned(),
            serde_json::to_string(&media_ids).unwrap_or_else(|_| "[]".to_owned()),
        );
    }

    pub(super) fn sync_vectorize_script_inputs(&mut self) {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let title = project
            .map(|project| project.title.clone())
            .unwrap_or_default();
        let draft_id = project
            .and_then(|project| project.draft_id.clone())
            .unwrap_or_default();
        let revision = project
            .map(|project| project.current_revision.max(0).to_string())
            .unwrap_or_default();
        let mut values = vec![
            ("projectId", self.shell.project_id.clone()),
            ("draftId", draft_id),
            ("projectTitle", title),
            ("expectedRevision", revision),
        ];
        if matches!(
            self.shell.module_action_id.as_str(),
            "vectorize.preflight" | "vectorize.run"
        ) {
            values.extend([
                ("sourceMediaId", self.vectorize.selected_media_id.clone()),
                ("profile", self.vectorize.profile.clone()),
                ("prompt", self.vectorize.prompt.trim().to_owned()),
            ]);
        }
        if self.shell.module_action_id == "vectorize.export" {
            values.push(("jobId", self.vectorize.job_id.clone()));
        }
        let relevant_ids: BTreeSet<&str> = values.iter().map(|(id, _)| *id).collect();
        let changed = self.scripts.inputs.iter().any(|(id, old)| {
            !relevant_ids.contains(id.as_str())
                || values
                    .iter()
                    .find(|(value_id, _)| *value_id == id)
                    .is_some_and(|(_, value)| value != old)
        }) || values
            .iter()
            .any(|(id, _)| !self.scripts.inputs.contains_key(*id));
        self.scripts
            .inputs
            .retain(|id, _| relevant_ids.contains(id.as_str()));
        for (id, value) in values {
            self.scripts.inputs.insert(id.to_owned(), value);
        }
        if changed {
            self.scripts.plan = None;
        }
    }

    pub(super) fn invalidate_vectorize_preflight(&mut self) {
        self.vectorize.preflight = None;
        self.scripts.plan = None;
    }

    pub(super) fn vectorize_link_ready(&self) -> bool {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .is_some_and(|project| {
                !self.shell.project_id.is_empty()
                    && !self.shell.draft_id.is_empty()
                    && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            })
    }

    pub(super) fn vectorize_selected_photo_available(&self) -> bool {
        let Some(report) = self.vectorize.sources_report.as_ref() else {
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
        if report.get("projectId").and_then(Value::as_str) != Some(self.shell.project_id.as_str())
            || report.get("draftId").and_then(Value::as_str) != Some(self.shell.draft_id.as_str())
            || report.get("name").and_then(Value::as_str) != Some(project.title.as_str())
        {
            return false;
        }
        report
            .get("images")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|image| {
                image.get("mediaId").and_then(Value::as_str)
                    == Some(self.vectorize.selected_media_id.as_str())
                    && image.get("kind").and_then(Value::as_str) == Some("photo")
                    && image.get("available").and_then(Value::as_bool) == Some(true)
            })
    }

    pub(super) fn vectorize_preflight_matches_current(&self) -> bool {
        let Some(preflight) = self.vectorize.preflight.as_ref() else {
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
        let expected_revision = project.current_revision;
        let expected_prompt_hash = format!(
            "{:x}",
            Sha256::digest(self.vectorize.prompt.trim().as_bytes())
        );
        preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("draftId").and_then(Value::as_str)
                == Some(self.shell.draft_id.as_str())
            && preflight.get("expectedRevision").and_then(Value::as_i64) == Some(expected_revision)
            && preflight.get("sourceMediaId").and_then(Value::as_str)
                == Some(self.vectorize.selected_media_id.as_str())
            && preflight.get("profile").and_then(Value::as_str)
                == Some(self.vectorize.profile.as_str())
            && preflight.get("promptSha256").and_then(Value::as_str)
                == Some(expected_prompt_hash.as_str())
            && self.vectorize_link_ready()
            && self.vectorize_selected_photo_available()
    }

    pub(super) fn vectorize_result_matches_current(&self) -> bool {
        let Some(result) = self.vectorize.result.as_ref() else {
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
        result.get("format").and_then(Value::as_str) == Some("track-content-vectorize-result-v1")
            && result.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && result.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && result.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
            && result.get("expectedRevision").and_then(Value::as_i64)
                == Some(project.current_revision)
            && result.get("jobId").and_then(Value::as_str) == Some(self.vectorize.job_id.as_str())
            && self.vectorize_link_ready()
    }

    pub(super) fn visual_variation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.sync_visual_variation_inputs();
        ui.heading("Variations visuelles");
        ui.label("Inspection, précontrôle, rendu MP4 image-only et ajout transactionnel d’une piste miroir au brouillon CapCut lié.");
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && !self.shell.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte verrouillé").strong());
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
                ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet dont le draftId est lié et dont les titres Studio et CapCut correspondent exactement.");
            }
            if ui.button("Changer de projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Médias vidéo du brouillon").strong());
            ui.small("Inspecte d’abord le brouillon. Coche explicitement chaque vidéo à traiter comme média réutilisé ou hybride; aucune vidéo n’est sélectionnée par défaut.");
            let media = self
                .visual_variation
                .report
                .as_ref()
                .and_then(|report| report.get("media"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucun rapport chargé. Utilise l’action d’inspection ci-dessous.");
            } else {
                let mut changed = false;
                egui::ScrollArea::vertical()
                    .max_height(240.0)
                    .show(ui, |ui| {
                        for item in &media {
                            let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else {
                                continue;
                            };
                            let mut selected =
                                self.visual_variation.selected_ids.contains(media_id);
                            let label = format!(
                                "{} · {} occurrence(s) · {}",
                                item.get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Vidéo sans nom"),
                                item.get("occurrenceCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                if item.get("available").and_then(Value::as_bool) == Some(true) {
                                    "source disponible"
                                } else {
                                    "source absente"
                                }
                            );
                            if ui.checkbox(&mut selected, label).changed() {
                                if selected {
                                    self.visual_variation
                                        .selected_ids
                                        .insert(media_id.to_owned());
                                } else {
                                    self.visual_variation.selected_ids.remove(media_id);
                                }
                                changed = true;
                            }
                            ui.small(format!(
                                "{} · {} · miroir {}",
                                item.get("fileName").and_then(Value::as_str).unwrap_or("—"),
                                item.get("duration")
                                    .and_then(Value::as_f64)
                                    .map(|value| format!("{value:.1} s"))
                                    .unwrap_or_else(|| "durée inconnue".to_owned()),
                                if item.get("mirrored").and_then(Value::as_bool) == Some(true) {
                                    "actif"
                                } else {
                                    "inactif ou mixte"
                                }
                            ));
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.visual_variation.selected_ids = media
                            .iter()
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        changed = true;
                    }
                    if ui.button("Tout désélectionner").clicked() {
                        self.visual_variation.selected_ids.clear();
                        changed = true;
                    }
                    ui.label(format!(
                        "{} sélectionnée(s)",
                        self.visual_variation.selected_ids.len()
                    ));
                });
                if changed {
                    self.visual_variation.preflight = None;
                    self.scripts.plan = None;
                    self.scripts.inputs.insert(
                        "mediaIds".to_owned(),
                        serde_json::to_string(
                            &self
                                .visual_variation
                                .selected_ids
                                .iter()
                                .collect::<Vec<_>>(),
                        )
                        .unwrap_or_else(|_| "[]".to_owned()),
                    );
                }
            }
        });

        if let Some(preflight) = &self.visual_variation.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                let ready = preflight.get("status").and_then(Value::as_str) == Some("ready");
                ui.label(
                    egui::RichText::new(if ready {
                        "Précontrôle prêt"
                    } else {
                        "Précontrôle bloqué"
                    })
                    .strong(),
                );
                ui.label(format!(
                    "Action : {} · recette : {}",
                    preflight
                        .get("action")
                        .and_then(Value::as_str)
                        .unwrap_or("—"),
                    preflight
                        .get("recipeId")
                        .and_then(Value::as_str)
                        .unwrap_or("—")
                ));
                if let Some(blockers) = preflight.get("blockers").and_then(Value::as_array) {
                    for blocker in blockers.iter().filter_map(Value::as_str) {
                        ui.colored_label(crate::ui_theme::error(ui), blocker);
                    }
                }
                if let Some(ffmpeg) = preflight.get("ffmpeg") {
                    ui.small(format!(
                        "FFmpeg : {} · encodeur {}",
                        ffmpeg
                            .get("version")
                            .and_then(Value::as_str)
                            .unwrap_or("non requis ou indisponible"),
                        ffmpeg.get("encoder").and_then(Value::as_str).unwrap_or("—")
                    ));
                }
                ui.small(format!(
                    "Taille estimée : {:.1} Mio · espace libre : {}",
                    preflight
                        .get("estimatedOutputBytes")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                        / 1_048_576.0,
                    preflight
                        .get("freeBytes")
                        .and_then(Value::as_f64)
                        .map(|bytes| format!("{:.1} Mio", bytes / 1_048_576.0))
                        .unwrap_or_else(|| "non vérifié".to_owned())
                ));
            });
        }

        self.render_module_action_shortcuts(ui, "visual-variation");

        let watcher_receipt = self.visual_variation.watcher_receipt.clone();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Surveillance miroir persistante").strong());
            ui.small("Le watcher ne traite que les médias explicitement choisis. Son état est conservé dans SQLite et son worker est relancé au démarrage de Desktop.");
            if ui.button("Choisir l’action « Consulter l’état »").clicked() {
                self.shell.module_action_id = "capcut.visual-variation-watch-status".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
                self.scripts.pending_approval = None;
            }
            if let Some(receipt) = watcher_receipt {
                ui.separator();
                if let Some(watcher) = receipt.get("watcher").filter(|value| !value.is_null()) {
                    let status = watcher
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown");
                    ui.label(format!("État : {}", visual_watcher_status_label(status)));
                    ui.small(format!(
                        "Médias suivis : {} · dernier append : {}",
                        watcher
                            .get("mediaIds")
                            .and_then(Value::as_array)
                            .map(Vec::len)
                            .unwrap_or(0),
                        watcher
                            .get("lastOperationId")
                            .and_then(Value::as_str)
                            .unwrap_or("aucun")
                    ));
                    let stale_binding = watcher.get("draftId").and_then(Value::as_str)
                        != Some(self.shell.draft_id.as_str())
                        || watcher.get("projectTitle").and_then(Value::as_str)
                            != active.as_ref().map(|project| project.title.as_str());
                    if stale_binding
                        && watcher.get("enabled").and_then(Value::as_bool) == Some(true)
                    {
                        ui.colored_label(crate::ui_theme::warning(ui), "Cette configuration active pointe vers un ancien draft ou titre. Arrête-la avant de démarrer la surveillance sur la liaison actuelle.");
                    } else if stale_binding {
                        ui.small(
                            "Configuration conservée pour un ancien draft; elle est inactive.",
                        );
                    }
                    if let Some(error) = watcher
                        .get("error")
                        .and_then(Value::as_str)
                        .filter(|error| !error.is_empty())
                    {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                    if let Some(last_result) = watcher.get("lastResult") {
                        ui.small(format!(
                            "Dernier résultat : {}",
                            last_result
                                .get("status")
                                .and_then(Value::as_str)
                                .unwrap_or("reçu conservé")
                        ));
                    }
                } else {
                    ui.label("Aucune surveillance enregistrée pour ce projet.");
                }
                if let Some(service) = receipt.get("service") {
                    let running = service.get("running").and_then(Value::as_bool) == Some(true);
                    let heartbeat_at = service.get("heartbeatAtMs").and_then(Value::as_i64);
                    let heartbeat_stale =
                        heartbeat_at.is_some_and(visual_watcher_heartbeat_is_stale);
                    let worker_label = if !running {
                        "arrêté ou non démarré"
                    } else if heartbeat_stale {
                        "processus joignable, signal ancien — worker possiblement bloqué"
                    } else {
                        "actif"
                    };
                    ui.label(format!("Worker : {worker_label}"));
                    if let Some(pid) = service.get("workerPid").and_then(Value::as_u64) {
                        ui.small(format!("PID {pid}"));
                    }
                    if let Some(heartbeat) = heartbeat_at {
                        ui.small(format!(
                            "Dernier signal : {}",
                            visual_watcher_heartbeat_label(heartbeat)
                        ));
                    }
                }
                if receipt.get("pendingAppend").and_then(Value::as_bool) == Some(true) {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Un append déjà engagé se termine ou restaure sa sauvegarde avant l’arrêt.",
                    );
                }
                if receipt
                    .get("pendingResourceAdmission")
                    .and_then(Value::as_bool)
                    == Some(true)
                {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Arrêt en attente : le worker quitte avant de demander un bail d’écriture.",
                    );
                }
            } else {
                ui.label("État non chargé. Sélectionne « Consulter l’état » dans les actions natives, puis exécute l’action de lecture.");
            }
        });

        if let Some(error) = &self.visual_variation.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.visual_variation.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }

        let stored = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id
                    && artifact.tool_id == "visual-variation"
            })
            .cloned()
            .collect::<Vec<_>>();
        if !stored.is_empty() {
            ui.heading(format!(
                "Résultats et rapports enregistrés · {}",
                stored.len()
            ));
            for artifact in stored {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} · {}", artifact.name, artifact.kind));
                    if ui.small_button("Copier le chemin").clicked() {
                        ui.ctx().copy_text(artifact.storage_ref.clone());
                    }
                    if ui
                        .small_button(if artifact.mime_type == "video/mp4" {
                            "Lire / ouvrir"
                        } else {
                            "Ouvrir"
                        })
                        .clicked()
                    {
                        let path = PathBuf::from(&artifact.storage_ref);
                        if let Err(error) = Command::new("explorer.exe").arg(path).spawn() {
                            self.visual_variation.error =
                                Some(format!("Impossible d’ouvrir l’artefact : {error}"));
                        }
                    }
                });
            }
        }
        if let Some(report) = &self.visual_variation.report {
            let mut text = serde_json::to_string_pretty(report).unwrap_or_default();
            if ui.button("Copier le rapport d’inspection").clicked() {
                ui.ctx().copy_text(text.clone());
            }
            egui::CollapsingHeader::new("Rapport complet d’inspection").show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .interactive(false)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        }
    }

    pub(super) fn process_voice_tts_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(script_id, "audio.tts-preflight" | "audio.tts-generate") {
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
        if run_id.is_empty() || !self.voice.tts_registered_runs.insert(run_id.to_owned()) {
            return;
        }
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let request_metadata = run
            .pointer("/inputs/requestPath")
            .and_then(Value::as_str)
            .and_then(local_voice_request_metadata);
        let expected_request_id = request_metadata
            .as_ref()
            .map(|metadata| metadata.request_id.as_str());
        let expected_purpose = request_metadata
            .as_ref()
            .map(|metadata| metadata.purpose.as_str())
            .unwrap_or("audition");
        let expected_approved_audition_id = request_metadata
            .as_ref()
            .and_then(|metadata| metadata.approved_audition_id.as_deref());
        let expected_request_sha256 = request_metadata
            .as_ref()
            .map(|metadata| metadata.request_sha256.as_str());
        let draft_id = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .and_then(|project| project.draft_id.clone());
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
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
        let mut receipt_error = None;
        let mut artifacts = Vec::new();
        let mut saved_partial_batch = false;
        let mut validated_tts_receipt = false;
        let mut operation_status = if status == "completed" {
            "completed"
        } else {
            "failed"
        };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);

        if status == "completed" {
            match receipt.as_ref() {
                None => {
                    operation_status = "failed";
                    operation_error =
                        Some("La commande vocale s’est terminée sans reçu JSON.".to_owned());
                }
                Some(receipt) if script_id == "audio.tts-preflight" => {
                    if !request_metadata.as_ref().is_some_and(|metadata| {
                        voice_tts_preflight_matches(receipt, metadata, &project_id)
                    }) {
                        operation_status = "failed";
                        operation_error = Some("Le reçu Edge TTS ne correspond pas au projet, à la demande ou au précontrôle v1/v2.".to_owned());
                    }
                }
                Some(receipt)
                    if script_id == "audio.tts-generate"
                        && receipt.get("format").and_then(Value::as_str)
                            == Some("track-content-voice-tts-batch-result-v1") =>
                {
                    let validated = request_metadata.as_ref().filter(|metadata| {
                        metadata.schema_version == 2
                            && metadata.purpose == "audition"
                            && metadata.project_id == project_id
                            && Some(metadata.request_id.as_str()) == expected_request_id
                    }).ok_or_else(|| "Le reçu batch Edge TTS n’est lié à aucune demande v2 Desktop.".to_owned())
                    .and_then(|metadata| {
                        let local_app_data = crate::desktop_data::local_root_os()
                            .map(PathBuf::from)
                            .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le reçu TTS ne peut pas être vérifié.".to_owned())?;
                        let validated = voice_tts_batch_result_artifacts(
                            receipt, metadata, &local_app_data, created_at_ms,
                        )?;
                        if receipt.get("status").and_then(Value::as_str) == Some("partial") {
                            saved_partial_batch = true;
                            operation_status = "failed";
                            let completed = receipt.get("completedProfileCount").and_then(Value::as_u64).unwrap_or(0);
                            operation_error = Some(format!(
                                "Le batch a conservé {completed} audition(s) vérifiée(s); un profil a échoué et les profils suivants n’ont pas été lancés."
                            ));
                        }
                        Ok(validated)
                    });
                    match validated {
                        Ok(validated) => {
                            artifacts = validated;
                            validated_tts_receipt = true;
                        }
                        Err(error) => {
                            operation_status = "failed";
                            operation_error = Some(error);
                        }
                    }
                }
                Some(receipt)
                    if script_id == "audio.tts-generate"
                        && receipt.get("format").and_then(Value::as_str)
                            == Some("track-content-voice-tts-result-v1") =>
                {
                    let validated = request_metadata
                        .as_ref()
                        .filter(|metadata| {
                            metadata.schema_version == 1
                                && metadata.project_id == project_id
                                && metadata.request_id == expected_request_id.unwrap_or_default()
                        })
                        .map(|metadata| {
                            let profile = metadata.profiles.first().ok_or_else(|| {
                                "La demande TTS vérifiée ne contient aucun profil.".to_owned()
                            })?;
                            let local_app_data = crate::desktop_data::local_root_os()
                                .map(PathBuf::from)
                                .ok_or_else(|| {
                                    "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le reçu TTS ne peut pas être vérifié."
                                        .to_owned()
                                })?;
                            voice_tts_result_artifacts(
                                receipt,
                                &metadata.project_id,
                                &metadata.request_id,
                                &metadata.request_sha256,
                                profile,
                                &metadata.voice,
                                &metadata.language,
                                &metadata.purpose,
                                metadata.approved_audition_id.as_deref(),
                                &local_app_data,
                                created_at_ms,
                            )
                        });
                    match validated {
                        Some(Ok(validated)) => {
                            artifacts = validated;
                            validated_tts_receipt = true;
                        }
                        Some(Err(error)) => {
                            operation_status = "failed";
                            operation_error = Some(error);
                        }
                        None => {
                            operation_status = "failed";
                            operation_error = Some("Le reçu TTS individuel ne correspond à aucune demande v1 vérifiable.".to_owned());
                        }
                    }
                }
                Some(receipt) => {
                    let artifacts_json = receipt.get("artifacts").and_then(Value::as_array);
                    if receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-voice-tts-result-v1")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("status").and_then(Value::as_str) != Some("completed")
                        || receipt.get("projectId").and_then(Value::as_str)
                            != Some(project_id.as_str())
                        || receipt.get("requestId").and_then(Value::as_str)
                            != expected_request_id.as_deref()
                        || receipt.get("requestSha256").and_then(Value::as_str)
                            != expected_request_sha256
                        || receipt.get("purpose").and_then(Value::as_str) != Some(expected_purpose)
                        || receipt
                            .get("approvedAuditionRequestId")
                            .and_then(Value::as_str)
                            != expected_approved_audition_id
                        || artifacts_json.is_none_or(|items| items.len() != 3)
                    {
                        operation_status = "failed";
                        operation_error = Some(
                            "Le reçu de narration ne correspond pas au projet ou au schéma v1."
                                .to_owned(),
                        );
                    } else if let Some(items) = artifacts_json {
                        let request_id = expected_request_id.as_deref().unwrap_or_default();
                        let project_key =
                            format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
                        let expected_dir = crate::desktop_data::local_root_os()
                            .map(PathBuf::from)
                            .map(|root| {
                                root.join("TrackContent")
                                    .join("Desktop")
                                    .join("artifacts")
                                    .join("voice")
                                    .join(&project_key[..24])
                                    .join(format!("tts-{request_id}"))
                            })
                            .and_then(|path| path.canonicalize().ok());
                        if expected_dir.is_none() {
                            operation_status = "failed";
                            operation_error = Some("Le dossier de résultats Edge TTS est absent de la bibliothèque Desktop attendue.".to_owned());
                        }
                        let mut registered_kinds = BTreeSet::new();
                        for (index, item) in items.iter().enumerate() {
                            if operation_status == "failed" {
                                break;
                            }
                            let storage_ref = item
                                .get("storageRef")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            let artifact_path = match local_desktop_artifact_path(storage_ref) {
                                Ok(path) => path,
                                Err(error) => {
                                    receipt_error = Some(error);
                                    break;
                                }
                            };
                            let kind = item.get("kind").and_then(Value::as_str).unwrap_or_default();
                            let expected_name = match kind {
                                "audio" => "narration.mp3",
                                "subtitle" => "narration-mot-par-mot.srt",
                                "report" => "rapport.json",
                                _ => "",
                            };
                            if expected_name.is_empty()
                                || artifact_path.parent() != expected_dir.as_deref()
                                || artifact_path.file_name().and_then(|name| name.to_str())
                                    != Some(expected_name)
                                || !registered_kinds.insert(kind.to_owned())
                            {
                                receipt_error = Some(format!(
                                    "La sortie vocale {} ne correspond pas au dossier ou au nom attendu.",
                                    index + 1
                                ));
                                break;
                            }
                            let bytes = match std::fs::read(&artifact_path) {
                                Ok(bytes) => bytes,
                                Err(error) => {
                                    receipt_error = Some(format!(
                                        "Impossible de lire {} : {error}",
                                        artifact_path.display()
                                    ));
                                    break;
                                }
                            };
                            let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
                            let expected_sha = item
                                .get("sha256")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            if expected_sha.len() != 64
                                || !actual_sha.eq_ignore_ascii_case(expected_sha)
                                || item.get("sizeBytes").and_then(Value::as_u64)
                                    != Some(bytes.len() as u64)
                            {
                                receipt_error = Some(format!(
                                    "La taille ou l’empreinte SHA-256 de la sortie vocale {} ne correspond pas au reçu.",
                                    index + 1
                                ));
                                break;
                            }
                            let mut metadata = item
                                .get("metadata")
                                .and_then(Value::as_object)
                                .cloned()
                                .unwrap_or_default();
                            metadata.insert("requestId".to_owned(), json!(request_id));
                            metadata.insert("sizeBytes".to_owned(), json!(bytes.len()));
                            artifacts.push(ArtifactRecord {
                                artifact_id: format!(
                                    "voice-tts-{}-{index}",
                                    receipt
                                        .get("requestId")
                                        .and_then(Value::as_str)
                                        .unwrap_or(run_id)
                                ),
                                project_id: project_id.clone(),
                                tool_id: "voice".to_owned(),
                                kind: kind.to_owned(),
                                name: item
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Résultat voix")
                                    .to_owned(),
                                mime_type: item
                                    .get("mimeType")
                                    .and_then(Value::as_str)
                                    .unwrap_or("application/octet-stream")
                                    .to_owned(),
                                storage_ref: artifact_path.to_string_lossy().into_owned(),
                                sha256: actual_sha,
                                prompt: None,
                                metadata: Value::Object(metadata),
                                created_at_ms,
                                updated_at_ms: created_at_ms,
                            });
                        }
                        if let Some(error) = receipt_error.take() {
                            artifacts.clear();
                            operation_status = "failed";
                            operation_error = Some(error);
                        }
                        if operation_status != "failed"
                            && registered_kinds
                                != BTreeSet::from([
                                    "audio".to_owned(),
                                    "subtitle".to_owned(),
                                    "report".to_owned(),
                                ])
                        {
                            artifacts.clear();
                            operation_status = "failed";
                            operation_error = Some("Le reçu Edge TTS ne contient pas exactement un MP3, un SRT et un rapport.".to_owned());
                        }
                    }
                }
            }
        }

        let outputs = receipt.clone().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id: format!("voice-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id,
            tool_id: "voice".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id, "purpose": expected_purpose, "approvedAuditionRequestId": expected_approved_audition_id, "requestSha256": expected_request_sha256, "receiptValidated": validated_tts_receipt}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs,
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
                    let refreshed_voice_tts_auditions = (script_id == "audio.tts-generate"
                        && (operation_status == "completed" || saved_partial_batch)
                        && expected_purpose == "audition")
                        .then(|| saved_voice_auditions(&operations));
                    self.shell.operations = operations;
                    self.voice.tts_artifacts = registered_artifacts
                        .into_iter()
                        .filter(|artifact| artifact.tool_id == "voice")
                        .collect();
                    self.voice.tts_error = operation_error;
                    if script_id == "audio.tts-preflight" && operation_status == "completed" {
                        if let Some(receipt) = receipt.as_ref() {
                            if voice_tts_preflight_request_id(receipt)
                                == Some(self.voice.tts_request_id.as_str())
                            {
                                self.voice.tts_preflight = Some(receipt.clone());
                                self.voice.tts_notice = Some("Edge TTS, FFmpeg, destination et bail partagé vérifiés. Le texte n’a pas été transmis.".to_owned());
                            }
                        }
                    } else if script_id == "audio.tts-generate"
                        && (operation_status == "completed" || saved_partial_batch)
                    {
                        self.voice.tts_request_stale = true;
                        self.voice.tts_preflight = None;
                        if expected_purpose == "audition" {
                            self.voice.tts_audition_history =
                                refreshed_voice_tts_auditions.unwrap_or_default();
                            self.voice.tts_audition_result =
                                self.voice.tts_audition_history.first().cloned();
                            self.voice.tts_audition_opened_request_id = None;
                            self.voice.tts_approved_signature = None;
                            self.voice.tts_approved_audition_request_id = None;
                            self.voice.tts_batch_mode = false;
                            self.voice.tts_notice = Some(if saved_partial_batch {
                                "Batch partiel enregistré. Les auditions terminées restent disponibles dans l’historique; ouvre et écoute un profil avant de le valider pour la narration.".to_owned()
                            } else if receipt.as_ref().is_some_and(|receipt| {
                                receipt.get("format").and_then(Value::as_str)
                                    == Some("track-content-voice-tts-batch-result-v1")
                            }) {
                                "Les quatre auditions vérifiées sont enregistrées. Ouvre et écoute le profil choisi dans l’historique avant de le valider pour la narration.".to_owned()
                            } else {
                                "Audition enregistrée. Ouvre et écoute le MP3, puis valide explicitement la voix avant toute narration complète.".to_owned()
                            });
                        } else {
                            self.voice.tts_result = receipt.clone();
                            self.voice.tts_notice = Some("La narration complète, son SRT et son rapport ont été vérifiés et enregistrés dans les résultats du projet.".to_owned());
                        }
                    }
                }
            }
            Err(error) => {
                if let Ok(mut database) = Database::open() {
                    let mut failed = operation.clone();
                    failed.status = "failed".to_owned();
                    failed.error =
                        Some(format!("Résultat vocal non inscrit dans SQLite : {error}"));
                    let _ = database.save_operation_record(&failed);
                }
                if project_id == self.shell.project_id {
                    self.voice.tts_error = Some(format!(
                        "Le résultat n’a pas été inscrit dans SQLite : {error}"
                    ));
                }
            }
        }
    }

    pub(super) fn process_voice_sync_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "audio.capcut-sync-preflight" | "audio.capcut-sync-apply"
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
        if run_id.is_empty() || !self.voice.tts_registered_runs.insert(run_id.to_owned()) {
            return;
        }
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let request_path = run
            .pointer("/inputs/requestPath")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let request_sha256 = run
            .pointer("/inputs/requestSha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let request = local_voice_sync_request(request_path, request_sha256);
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id);
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let receipt = script_stdout_json(run);
        let mut operation_status = if status == "completed" {
            "completed"
        } else {
            "failed"
        };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let mut artifacts = Vec::new();
        let mut preflight_fingerprint = run
            .pointer("/inputs/preflightFingerprint")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();

        let result = (|| -> Result<(), String> {
            let request = request.as_ref().ok_or_else(|| "La demande de synchronisation est absente, hors de Desktop, modifiée ou illisible.".to_owned())?;
            if request.get("project_id").and_then(Value::as_str) != Some(project_id.as_str()) {
                return Err(
                    "projectId du run et de la demande de synchronisation diffèrent.".to_owned(),
                );
            }
            let project =
                project.ok_or_else(|| "Le projet du run n’existe plus dans Desktop.".to_owned())?;
            let draft_id = request
                .get("draft_id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let title = request
                .get("project_title")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let revision = request
                .get("expected_revision")
                .and_then(Value::as_i64)
                .unwrap_or_default();
            if project.draft_id.as_deref() != Some(draft_id)
                || project.title != title
                || project.capcut_title.as_deref() != Some(title)
                || project.current_revision != revision
            {
                return Err("Le reçu ne correspond plus au draftId, au titre exact ou à la révision du projet Desktop.".to_owned());
            }
            let receipt = receipt.as_ref().ok_or_else(|| {
                "La synchronisation CapCut s’est terminée sans reçu JSON.".to_owned()
            })?;
            match script_id {
                "audio.capcut-sync-preflight" => {
                    let fingerprint = receipt
                        .get("fingerprint")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-capcut-voice-sync-preflight-v1")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("ready").and_then(Value::as_bool) != Some(true)
                        || receipt.get("projectId").and_then(Value::as_str)
                            != Some(project_id.as_str())
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("projectTitle").and_then(Value::as_str) != Some(title)
                        || receipt.get("expectedRevision").and_then(Value::as_i64) != Some(revision)
                        || receipt.get("operationId").and_then(Value::as_str)
                            != request.get("operation_id").and_then(Value::as_str)
                        || fingerprint.len() != 64
                        || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
                    {
                        return Err("Le reçu du précontrôle ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
                    }
                    preflight_fingerprint = fingerprint.to_owned();
                }
                "audio.capcut-sync-apply" => {
                    if preflight_fingerprint.len() != 64
                        || !preflight_fingerprint
                            .bytes()
                            .all(|byte| byte.is_ascii_hexdigit())
                        || receipt.get("format").and_then(Value::as_str)
                            != Some("track-content-capcut-voice-sync-result-v1")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("status").and_then(Value::as_str) != Some("completed")
                        || receipt.get("projectId").and_then(Value::as_str)
                            != Some(project_id.as_str())
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("projectTitle").and_then(Value::as_str) != Some(title)
                        || receipt.get("expectedRevision").and_then(Value::as_i64) != Some(revision)
                        || receipt.get("operationId").and_then(Value::as_str)
                            != request.get("operation_id").and_then(Value::as_str)
                        || receipt.get("fingerprint").and_then(Value::as_str)
                            != Some(preflight_fingerprint.as_str())
                        || receipt.get("safeCopy").and_then(Value::as_bool) != Some(false)
                        || receipt.get("changedCurrentDraft").and_then(Value::as_bool) != Some(true)
                        || receipt
                            .get("preservedExistingTracks")
                            .and_then(Value::as_bool)
                            != Some(true)
                        || receipt
                            .pointer("/timelineAudit/ok")
                            .and_then(Value::as_bool)
                            != Some(true)
                        || receipt
                            .pointer("/timelineAudit/count")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                            == 0
                    {
                        return Err("Le reçu d’écriture n’atteste pas les pistes append-only et l’audit du brouillon courant.".to_owned());
                    }
                    let items = receipt
                        .get("artifacts")
                        .and_then(Value::as_array)
                        .filter(|items| items.len() == 1)
                        .ok_or_else(|| {
                            "Le reçu doit contenir exactement le rapport de synchronisation."
                                .to_owned()
                        })?;
                    let item = &items[0];
                    if item.get("kind").and_then(Value::as_str) != Some("report")
                        || item.get("mimeType").and_then(Value::as_str) != Some("application/json")
                        || item
                            .get("metadata")
                            .and_then(|metadata| metadata.get("operationId"))
                            .and_then(Value::as_str)
                            != request.get("operation_id").and_then(Value::as_str)
                        || item
                            .get("metadata")
                            .and_then(|metadata| metadata.get("draftId"))
                            .and_then(Value::as_str)
                            != Some(draft_id)
                    {
                        return Err(
                            "L’artefact du reçu n’est pas le rapport attendu de ce brouillon."
                                .to_owned(),
                        );
                    }
                    let audio_artifact_id = request
                        .get("audio_artifact_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let report_artifact_id = request
                        .get("report_artifact_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let source_artifacts = Database::open()
                        .and_then(|database| database.list_artifacts(&project_id))?;
                    let source_request_id = source_artifacts.iter().find(|artifact| artifact.artifact_id == audio_artifact_id
                        && artifact.tool_id == "voice" && artifact.kind == "audio").and_then(|artifact| artifact.metadata.get("requestId")).and_then(Value::as_str)
                        .filter(|request_id| source_artifacts.iter().any(|artifact| artifact.artifact_id == report_artifact_id
                            && artifact.tool_id == "voice" && artifact.kind == "report"
                            && artifact.metadata.get("requestId").and_then(Value::as_str) == Some(*request_id)))
                        .ok_or_else(|| "Les artefacts Edge TTS source ne sont plus liés à une même génération du projet.".to_owned())?;
                    if item.pointer("/metadata/requestId").and_then(Value::as_str)
                        != Some(source_request_id)
                    {
                        return Err("Le rapport de synchronisation ne référence pas la génération Edge TTS sélectionnée.".to_owned());
                    }
                    let storage_ref = item
                        .get("storageRef")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let artifact_path = local_desktop_artifact_path(storage_ref)?;
                    let local_app_data = crate::desktop_data::local_root_os()
                        .map(PathBuf::from)
                        .ok_or_else(|| {
                            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport Desktop est indisponible."
                                .to_owned()
                        })?;
                    let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()));
                    let expected_path = local_app_data
                        .join("TrackContent")
                        .join("Desktop")
                        .join("artifacts")
                        .join("voice")
                        .join(&project_key[..24])
                        .join(format!(
                            "capcut-sync-{}",
                            request
                                .get("operation_id")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                        ))
                        .join("rapport.json");
                    if artifact_path
                        != expected_path.canonicalize().map_err(|error| {
                            format!("Le dossier du rapport de synchronisation est absent : {error}")
                        })?
                    {
                        return Err("Le rapport ne se trouve pas dans le dossier de résultats Desktop attendu.".to_owned());
                    }
                    let info = std::fs::symlink_metadata(&artifact_path).map_err(|error| {
                        format!("Lecture du rapport CapCut impossible : {error}")
                    })?;
                    if !info.is_file()
                        || info.file_type().is_symlink()
                        || info.len() == 0
                        || info.len() > 8 * 1024 * 1024
                        || item.get("sizeBytes").and_then(Value::as_u64) != Some(info.len())
                    {
                        return Err(
                            "Le rapport CapCut est absent, lié ou dépasse la limite de 8 Mio."
                                .to_owned(),
                        );
                    }
                    let bytes = std::fs::read(&artifact_path).map_err(|error| {
                        format!("Lecture du rapport CapCut impossible : {error}")
                    })?;
                    let actual_sha256 = format!("{:x}", Sha256::digest(&bytes));
                    if item
                        .get("sha256")
                        .and_then(Value::as_str)
                        .is_none_or(|expected| !expected.eq_ignore_ascii_case(&actual_sha256))
                    {
                        return Err(
                            "L’empreinte du rapport de synchronisation ne correspond pas au reçu."
                                .to_owned(),
                        );
                    }
                    let report: Value = serde_json::from_slice(&bytes).map_err(|error| {
                        format!("Le rapport de synchronisation n’est pas un JSON valide : {error}")
                    })?;
                    if report.get("format").and_then(Value::as_str)
                        != Some("track-content-capcut-voice-sync-result-v1")
                        || report.get("operationId").and_then(Value::as_str)
                            != request.get("operation_id").and_then(Value::as_str)
                        || report.get("projectId").and_then(Value::as_str)
                            != Some(project_id.as_str())
                        || report.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || report.get("fingerprint").and_then(Value::as_str)
                            != Some(preflight_fingerprint.as_str())
                        || report.get("safeCopy").and_then(Value::as_bool) != Some(false)
                        || report.get("changedCurrentDraft").and_then(Value::as_bool) != Some(true)
                        || report
                            .get("preservedExistingTracks")
                            .and_then(Value::as_bool)
                            != Some(true)
                        || report.pointer("/timelineAudit/ok").and_then(Value::as_bool)
                            != Some(true)
                    {
                        return Err("Le contenu du rapport CapCut ne correspond pas au reçu de synchronisation.".to_owned());
                    }
                    let created = completed_at_ms.unwrap_or(created_at_ms);
                    artifacts.push(ArtifactRecord {
                        artifact_id: format!("voice-capcut-sync-{}", request.get("operation_id").and_then(Value::as_str).unwrap_or_default()),
                        project_id: project_id.clone(), tool_id: "voice".to_owned(), kind: "report".to_owned(),
                        name: item.get("name").and_then(Value::as_str).unwrap_or("Rapport de synchronisation voix CapCut").to_owned(),
                        mime_type: "application/json".to_owned(), storage_ref: artifact_path.to_string_lossy().into_owned(),
                        sha256: actual_sha256, prompt: None,
                        metadata: json!({"requestId": source_request_id,
                            "operationId": request.get("operation_id"), "draftId": draft_id, "sizeBytes": bytes.len()}),
                        created_at_ms: created, updated_at_ms: created,
                    });
                }
                _ => unreachable!(),
            }
            Ok(())
        })();

        if let Err(error) = result {
            operation_status = "failed";
            operation_error = Some(error);
            artifacts.clear();
        }
        if status != "completed" {
            operation_status = "failed";
        }
        let draft_id = request
            .as_ref()
            .and_then(|request| request.get("draft_id"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let completed_receipt = receipt.clone().unwrap_or(Value::Null);
        let operation = OperationRecord {
            operation_id: format!("voice-capcut-sync-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id,
            tool_id: "voice".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id, "requestSha256": request_sha256, "preflightFingerprint": preflight_fingerprint}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: completed_receipt,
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
                    self.voice.tts_artifacts = registered_artifacts
                        .into_iter()
                        .filter(|artifact| artifact.tool_id == "voice")
                        .collect();
                    if operation_status == "completed" && script_id == "audio.capcut-sync-preflight"
                    {
                        self.voice.sync_preflight = receipt.clone();
                        if self
                            .voice
                            .sync_request_path
                            .as_ref()
                            .is_some_and(|path| path.to_string_lossy() == request_path)
                            && self.voice.sync_request_sha256 == request_sha256
                        {
                            self.shell.module_action_id = "audio.capcut-sync-apply".to_owned();
                            self.scripts.selected_id = self.shell.module_action_id.clone();
                            self.scripts.inputs.clear();
                            self.scripts
                                .inputs
                                .insert("requestPath".to_owned(), request_path.to_owned());
                            self.scripts
                                .inputs
                                .insert("requestSha256".to_owned(), request_sha256.to_owned());
                            self.scripts.inputs.insert(
                                "preflightFingerprint".to_owned(),
                                preflight_fingerprint.clone(),
                            );
                            self.scripts.plan = None;
                        }
                        self.voice.tts_notice = Some("Précontrôle prêt : identité du projet, brouillon, artefacts, CapCut fermé, miroirs, FFmpeg et espace vérifiés. Prépare le plan puis confirme l’écriture dans Desktop.".to_owned());
                    } else if operation_status == "completed" {
                        self.voice.tts_notice = Some("Synchronisation terminée : les nouvelles pistes et le rapport vérifié sont disponibles dans les résultats Desktop.".to_owned());
                    }
                    self.voice.tts_error = operation_error;
                }
            }
            Err(error) => {
                if let Ok(mut database) = Database::open() {
                    let mut failed = operation.clone();
                    failed.status = "failed".to_owned();
                    failed.error = Some(format!(
                        "Résultat de synchronisation non inscrit dans SQLite : {error}"
                    ));
                    let _ = database.save_operation_record(&failed);
                }
                if project_id == self.shell.project_id {
                    self.voice.tts_error = Some(format!(
                        "Le résultat de synchronisation n’a pas été inscrit dans SQLite : {error}"
                    ));
                }
            }
        }
    }

    pub(super) fn process_visual_variation_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("capcut.visual-variation-") {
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
        if run_id.is_empty() || self.visual_variation.registered_run_id == run_id {
            return;
        }
        self.visual_variation.registered_run_id = run_id.to_owned();

        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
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

        let registration = (|| -> Result<(OperationRecord, Vec<ArtifactRecord>), String> {
            if status != "completed" {
                return Err(run
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("L’action de variation visuelle s’est interrompue.")
                    .to_owned());
            }
            let receipt = receipt
                .as_ref()
                .ok_or_else(|| "Le script s’est terminé sans reçu JSON consultable.".to_owned())?;
            let expected_project = run
                .pointer("/inputs/projectId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let expected_title = run
                .pointer("/inputs/projectTitle")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let linked = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == project_id);
            if project_id.is_empty()
                || expected_project != project_id
                || linked.is_none_or(|project| {
                    project.draft_id.as_deref() != Some(draft_id)
                        || project.title != expected_title
                        || project.capcut_title.as_deref() != Some(expected_title)
                })
            {
                return Err("Le reçu ne correspond pas au projectId, au draftId et aux titres Studio/CapCut liés.".to_owned());
            }

            match script_id {
                "capcut.visual-variation-watch-status"
                | "capcut.visual-variation-watch-start"
                | "capcut.visual-variation-watch-stop" => {
                    let expected_action = match script_id {
                        "capcut.visual-variation-watch-status" => "watch-status",
                        "capcut.visual-variation-watch-start" => "watch-start",
                        _ => "watch-stop",
                    };
                    if receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-visual-variation-watch-v1")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("action").and_then(Value::as_str) != Some(expected_action)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("projectTitle").and_then(Value::as_str)
                            != Some(expected_title)
                        || receipt
                            .pointer("/service/running")
                            .and_then(Value::as_bool)
                            .is_none()
                    {
                        return Err("Le reçu du watcher ne correspond pas à l’action, au projet lié ou au schéma v1.".to_owned());
                    }
                    let watcher = receipt.get("watcher").filter(|value| !value.is_null());
                    let watcher_binding_matches = watcher.is_some_and(|watcher| {
                        watcher.get("projectId").and_then(Value::as_str) == Some(project_id)
                            && watcher.get("draftId").and_then(Value::as_str) == Some(draft_id)
                            && watcher.get("projectTitle").and_then(Value::as_str)
                                == Some(expected_title)
                    });
                    let actual_stale_binding = watcher.is_some() && !watcher_binding_matches;
                    let watcher_status_known = watcher.is_none_or(|watcher| {
                        watcher
                            .get("status")
                            .and_then(Value::as_str)
                            .is_some_and(|status| {
                                matches!(
                                    status,
                                    "watching"
                                        | "waiting-stability"
                                        | "waiting-capcut-close"
                                        | "waiting-resources"
                                        | "processing"
                                        | "stopping"
                                        | "up-to-date"
                                        | "needs-media-selection"
                                        | "error"
                                        | "stopped"
                                )
                            })
                    });
                    if watcher.is_some_and(|watcher| {
                        watcher.get("projectId").and_then(Value::as_str) != Some(project_id)
                    }) || !watcher_status_known
                    {
                        return Err("La configuration persistée du watcher cible un autre projet ou un état inconnu.".to_owned());
                    }
                    match script_id {
                        "capcut.visual-variation-watch-status" => {
                            if receipt.get("watcherConfigured").and_then(Value::as_bool)
                                != Some(watcher.is_some())
                                || receipt.get("staleBinding").and_then(Value::as_bool)
                                    != Some(actual_stale_binding)
                            {
                                return Err("Le statut du watcher n’annonce pas correctement l’absence de configuration ou une liaison obsolète.".to_owned());
                            }
                        }
                        "capcut.visual-variation-watch-start" => {
                            if watcher.is_none()
                                || !watcher_binding_matches
                                || watcher.is_some_and(|watcher| {
                                    watcher.get("enabled").and_then(Value::as_bool) != Some(true)
                                })
                            {
                                return Err("Le démarrage n’a pas renvoyé une configuration active pour la liaison exacte.".to_owned());
                            }
                        }
                        "capcut.visual-variation-watch-stop" => {
                            if watcher.is_none()
                                || watcher.is_some_and(|watcher| {
                                    watcher.get("enabled").and_then(Value::as_bool) != Some(false)
                                })
                                || receipt.get("stopRequested").and_then(Value::as_bool)
                                    != Some(true)
                            {
                                return Err("L’arrêt n’a pas renvoyé une configuration désactivée et un reçu de demande d’arrêt.".to_owned());
                            }
                        }
                        _ => unreachable!("les actions watcher sont filtrées avant ce bras"),
                    }
                    let created_at_ms = run
                        .get("createdAt")
                        .and_then(parse_run_timestamp_ms)
                        .unwrap_or_default();
                    return Ok((
                        OperationRecord {
                            operation_id: format!("visual-variation-watcher-{run_id}"),
                            project_id: project_id.to_owned(),
                            draft_id: Some(draft_id.to_owned()),
                            tool_id: "visual-variation".to_owned(),
                            status: "completed".to_owned(),
                            settings: json!({"scriptId": script_id, "action": expected_action}),
                            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
                            outputs: receipt.clone(),
                            error: None,
                            created_at_ms,
                            started_at_ms,
                            completed_at_ms,
                            duration_ms: started_at_ms
                                .zip(completed_at_ms)
                                .map(|(start, end)| (end - start).max(0)),
                        },
                        Vec::new(),
                    ));
                }
                "capcut.visual-variation-inspect" => {
                    if receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-visual-variation-inspect")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.pointer("/report/draftId").and_then(Value::as_str)
                            != Some(draft_id)
                        || receipt.pointer("/report/name").and_then(Value::as_str)
                            != Some(expected_title)
                    {
                        return Err("Le reçu d’inspection ne correspond pas au brouillon actif ou au schéma v1.".to_owned());
                    }
                    if project_id == self.shell.project_id {
                        self.visual_variation.report = receipt.get("report").cloned();
                        self.visual_variation.preflight = None;
                        let ids: BTreeSet<String> = self
                            .visual_variation
                            .report
                            .as_ref()
                            .and_then(|report| report.get("media"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        self.visual_variation
                            .selected_ids
                            .retain(|id| ids.contains(id));
                    }
                }
                "capcut.visual-variation-preflight" => {
                    if receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-visual-variation-preflight")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("projectTitle").and_then(Value::as_str)
                            != Some(expected_title)
                    {
                        return Err("Le reçu du précontrôle ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
                    }
                    if let Some(report) = receipt.get("report") {
                        if report.get("draftId").and_then(Value::as_str) != Some(draft_id) {
                            return Err("Le précontrôle contient un rapport d’un autre brouillon."
                                .to_owned());
                        }
                        if project_id == self.shell.project_id {
                            self.visual_variation.report = Some(report.clone());
                        }
                    }
                    if project_id == self.shell.project_id {
                        self.visual_variation.preflight = Some(receipt.clone());
                    }
                }
                "capcut.visual-variation-mirror" | "capcut.visual-variation-render" => {
                    if receipt.get("format").and_then(Value::as_str)
                        != Some("track-content-visual-variation-result")
                        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
                        || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || receipt.get("status").and_then(Value::as_str) != Some("completed")
                    {
                        return Err("Le reçu de variation ne correspond pas au projet, au brouillon ou au schéma v1.".to_owned());
                    }
                    if script_id == "capcut.visual-variation-mirror" {
                        if receipt.get("action").and_then(Value::as_str) != Some("mirror") {
                            return Err(
                                "Le reçu n’annonce pas l’action miroir demandée.".to_owned()
                            );
                        }
                        let result = receipt
                            .get("result")
                            .ok_or_else(|| "Le rapport miroir est absent.".to_owned())?;
                        let already_applied =
                            result.get("alreadyApplied").and_then(Value::as_bool) == Some(true);
                        if result.get("safeAppend").and_then(Value::as_bool) != Some(true)
                            || result.pointer("/target/draftId").and_then(Value::as_str)
                                != Some(draft_id)
                            || result.pointer("/target/name").and_then(Value::as_str)
                                != Some(expected_title)
                            || result.pointer("/audit/sameDraft").and_then(Value::as_bool)
                                != Some(true)
                            || result
                                .pointer("/audit/existingTracksPreserved")
                                .and_then(Value::as_bool)
                                != Some(true)
                            || result
                                .pointer("/audit/timelinesInSync")
                                .and_then(Value::as_bool)
                                != Some(true)
                            || (!already_applied
                                && result
                                    .pointer("/audit/appendedTrackVerified")
                                    .and_then(Value::as_bool)
                                    != Some(true))
                        {
                            return Err("La piste miroir n’a pas passé l’audit du draft lié, des pistes existantes et des timelines synchronisées.".to_owned());
                        }
                    } else if receipt.get("action").and_then(Value::as_str) != Some("render") {
                        return Err("Le reçu n’annonce pas l’action de rendu demandée.".to_owned());
                    }
                }
                _ => {
                    return Ok((
                        OperationRecord {
                            operation_id: format!("visual-variation-agent-{run_id}"),
                            project_id: project_id.to_owned(),
                            draft_id: Some(draft_id.to_owned()),
                            tool_id: "visual-variation".to_owned(),
                            status: "failed".to_owned(),
                            settings: json!({"scriptId": script_id}),
                            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
                            outputs: Value::Null,
                            error: Some("Commande de variation visuelle inconnue.".to_owned()),
                            created_at_ms: run
                                .get("createdAt")
                                .and_then(parse_run_timestamp_ms)
                                .unwrap_or_default(),
                            started_at_ms,
                            completed_at_ms,
                            duration_ms: started_at_ms
                                .zip(completed_at_ms)
                                .map(|(a, b)| (b - a).max(0)),
                        },
                        Vec::new(),
                    ));
                }
            }

            let created_at_ms = run
                .get("createdAt")
                .and_then(parse_run_timestamp_ms)
                .unwrap_or_default();
            let artifacts_json = receipt
                .get("artifacts")
                .and_then(Value::as_array)
                .ok_or_else(|| "Le reçu ne déclare aucun artefact.".to_owned())?;
            if artifacts_json.is_empty() {
                return Err("Le reçu ne déclare aucun artefact.".to_owned());
            }
            let mut artifacts = Vec::with_capacity(artifacts_json.len());
            for (index, item) in artifacts_json.iter().enumerate() {
                let storage_ref =
                    item.get("storageRef")
                        .and_then(Value::as_str)
                        .ok_or_else(|| {
                            format!("L’artefact {} n’a pas de chemin Desktop.", index + 1)
                        })?;
                let path = local_desktop_artifact_path(storage_ref)?;
                let bytes = std::fs::read(&path)
                    .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
                let actual_sha = format!("{:x}", sha2::Sha256::digest(&bytes));
                let expected_sha = item
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if expected_sha.len() != 64
                    || !actual_sha.eq_ignore_ascii_case(expected_sha)
                    || item.get("sizeBytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
                {
                    return Err(format!(
                        "La taille ou l’empreinte SHA-256 de l’artefact {} ne correspond pas au reçu.",
                        index + 1
                    ));
                }
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Résultat de variation")
                    .to_owned();
                let kind = item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("report")
                    .to_owned();
                let mime_type = item
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("application/json")
                    .to_owned();
                artifacts.push(ArtifactRecord {
                    artifact_id: format!("visual-variation-agent-{run_id}-{index}"),
                    project_id: project_id.to_owned(),
                    tool_id: "visual-variation".to_owned(),
                    kind,
                    name,
                    mime_type,
                    storage_ref: path.to_string_lossy().into_owned(),
                    sha256: actual_sha,
                    prompt: None,
                    metadata: item
                        .get("metadata")
                        .cloned()
                        .unwrap_or_else(|| json!({"agentRunId": run_id})),
                    created_at_ms,
                    updated_at_ms: created_at_ms,
                });
            }
            let receipt_status = if script_id == "capcut.visual-variation-preflight"
                && receipt.get("status").and_then(Value::as_str) == Some("blocked")
            {
                "blocked"
            } else {
                "completed"
            };
            let operation = OperationRecord {
                operation_id: format!("visual-variation-agent-{run_id}"),
                project_id: project_id.to_owned(),
                draft_id: Some(draft_id.to_owned()),
                tool_id: "visual-variation".to_owned(),
                status: receipt_status.to_owned(),
                settings: json!({"scriptId": script_id, "recipeId": run.pointer("/inputs/recipeId"), "targetAction": run.pointer("/inputs/targetAction"), "desiredHorizontal": run.pointer("/inputs/desiredHorizontal")}),
                inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
                outputs: receipt.clone(),
                error: None,
                created_at_ms,
                started_at_ms,
                completed_at_ms,
                duration_ms: started_at_ms
                    .zip(completed_at_ms)
                    .map(|(start, end)| (end - start).max(0)),
            };
            Ok((operation, artifacts))
        })();

        match registration {
            Ok((operation, artifacts)) => {
                let save = Database::open().and_then(|mut database| {
                    if artifacts.is_empty() {
                        database.save_operation_record(&operation)
                    } else {
                        database.save_operation_and_artifacts(&operation, &artifacts)
                    }
                });
                match save {
                    Ok(()) => {
                        self.visual_variation.error = None;
                        if operation.outputs.get("format").and_then(Value::as_str)
                            == Some("track-content-visual-variation-watch-v1")
                            && project_id == self.shell.project_id
                        {
                            self.visual_variation.watcher_receipt = Some(operation.outputs.clone());
                        }
                        self.visual_variation.notice = Some(
                            if script_id == "capcut.visual-variation-watch-start" {
                                "Surveillance activée : configuration enregistrée et état visible dans ce module.".to_owned()
                            } else if script_id == "capcut.visual-variation-watch-stop" {
                                "Arrêt demandé; consulte l’état pour vérifier la fin de transaction ou l’arrêt du worker.".to_owned()
                            } else if script_id == "capcut.visual-variation-watch-status" {
                                "État du watcher actualisé depuis SQLite.".to_owned()
                            } else if operation.status == "blocked" {
                                "Précontrôle enregistré : une ou plusieurs gardes bloquent cette action.".to_owned()
                            } else if project_id == self.shell.project_id {
                                "Résultat vérifié, empreintes contrôlées et enregistrés dans le projet actif.".to_owned()
                            } else {
                                format!(
                                    "Résultat vérifié et enregistré dans le projet {project_id}."
                                )
                            },
                        );
                        self.refresh_operations();
                    }
                    Err(error) => self.record_visual_variation_failure(
                        run,
                        &format!("Le résultat n’a pas pu être enregistré dans SQLite : {error}"),
                    ),
                }
            }
            Err(error) => self.record_visual_variation_failure(run, &error),
        }
    }

    fn record_visual_variation_failure(&mut self, run: &Value, reason: &str) {
        self.visual_variation.error = Some(reason.to_owned());
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            return;
        }
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let operation = OperationRecord {
            operation_id: format!(
                "visual-variation-agent-{}",
                run.get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or("run-inconnu")
            ),
            project_id: project_id.to_owned(),
            draft_id: self.draft_id_if_project(project_id).map(str::to_owned),
            tool_id: "visual-variation".to_owned(),
            status: if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({"scriptId": run.get("scriptId")}),
            inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
            outputs: Value::Null,
            error: Some(reason.to_owned()),
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(start, end)| (end - start).max(0)),
        };
        match Database::open().and_then(|mut database| database.save_operation_record(&operation)) {
            Ok(()) => self.refresh_operations(),
            Err(error) => {
                self.visual_variation.error = Some(format!(
                    "{reason} · et la consignation de cet échec a aussi échoué : {error}"
                ))
            }
        }
    }
}
