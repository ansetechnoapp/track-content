//! Voice generation, review, and comparison UI.

use super::{
    ArtifactAction, ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OpenOptions,
    Path, PathBuf, Read, Receiver, Screen, Sha256, TrackContentApp, TryRecvError,
    VOICE_TTS_DEFAULT_VOICE, Value, VoiceComparisonPlayer, VoiceComparisonPreview, Write,
    comparison_pick_file, egui, is_uuid_v4_identifier, json, local_desktop_artifact_path,
    local_voice_request_metadata, local_voice_tts_settings, mpsc, saved_voice_auditions,
    voice_polish_candidate_paths, voice_tts_default_batch_settings, voice_tts_default_settings,
    voice_tts_preflight_matches, voice_tts_preflight_request_id, voice_tts_profile_settings,
    voice_tts_signature,
};

impl TrackContentApp {
    fn ensure_voice_tts_loaded(&mut self) {
        if self.voice.tts_loaded_project_id == self.shell.project_id {
            return;
        }
        self.close_voice_comparison();
        self.voice.comparison_selection.clear();
        self.voice.tts_loaded_project_id = self.shell.project_id.clone();
        self.voice.tts_text.clear();
        self.voice.tts_purpose = "audition".to_owned();
        self.voice.tts_approved_audition_request_id = None;
        self.voice.tts_language = "auto".to_owned();
        self.voice.tts_voice = VOICE_TTS_DEFAULT_VOICE.to_owned();
        self.voice.tts_profile = "natural".to_owned();
        self.voice.tts_settings = voice_tts_default_settings();
        self.voice.tts_batch_mode = false;
        self.voice.tts_batch_settings = voice_tts_default_batch_settings();
        self.voice.tts_request_path = None;
        self.voice.tts_request_id.clear();
        self.voice.tts_request_sha256.clear();
        self.voice.tts_request_stale = false;
        self.voice.tts_preflight = None;
        self.voice.sync_offset_seconds = 0.0;
        self.voice.sync_request_path = None;
        self.voice.sync_request_sha256.clear();
        self.voice.sync_preflight = None;
        self.voice.tts_result = None;
        self.voice.tts_audition_result = None;
        self.voice.tts_audition_history.clear();
        self.voice.tts_audition_opened_request_id = None;
        self.voice.tts_approved_signature = None;
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
        if self.shell.project_id.is_empty() {
            self.voice.tts_artifacts.clear();
            return;
        }
        let loaded = (|| -> Result<(), String> {
            let database = Database::open()?;
            let operations = database.list_operations(&self.shell.project_id)?;
            self.voice.tts_artifacts = database
                .list_artifacts(&self.shell.project_id)?
                .into_iter()
                .filter(|artifact| artifact.tool_id == "voice")
                .collect();
            let latest_generation = operations.iter().find(|operation| {
                operation.tool_id == "voice"
                    && operation.settings.get("scriptId").and_then(Value::as_str)
                        == Some("audio.tts-generate")
                    && operation.status == "completed"
                    && operation.outputs.get("format").and_then(Value::as_str)
                        == Some("track-content-voice-tts-result-v1")
                    && operation.outputs.get("purpose").and_then(Value::as_str) == Some("narration")
            });
            if let Some(operation) = latest_generation {
                self.voice.tts_result = Some(operation.outputs.clone());
            }
            self.voice.tts_audition_history = saved_voice_auditions(&operations);
            self.voice.tts_audition_result = self.voice.tts_audition_history.first().cloned();
            let Some(operation) = operations.iter().find(|operation| {
                operation.tool_id == "voice"
                    && matches!(
                        operation.settings.get("scriptId").and_then(Value::as_str),
                        Some("audio.tts-preflight" | "audio.tts-generate")
                    )
            }) else {
                return Ok(());
            };
            let Some(request_path) = operation
                .inputs
                .get("requestPath")
                .and_then(Value::as_str)
                .map(PathBuf::from)
            else {
                return Ok(());
            };
            let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from)
            else {
                return Ok(());
            };
            let input_root = local_app_data
                .join("TrackContent")
                .join("Desktop")
                .join("agent-inputs");
            let canonical_root = input_root
                .canonicalize()
                .map_err(|error| format!("Demandes vocales Desktop inaccessibles : {error}"))?;
            let canonical_request = request_path
                .canonicalize()
                .map_err(|error| format!("Dernière demande vocale introuvable : {error}"))?;
            let info = std::fs::symlink_metadata(&canonical_request).map_err(|error| {
                format!("Métadonnées de la demande vocale indisponibles : {error}")
            })?;
            if !canonical_request.starts_with(&canonical_root)
                || !info.is_file()
                || info.file_type().is_symlink()
                || info.len() > 512 * 1024
            {
                return Err(
                    "La dernière demande vocale n’est pas un fichier Desktop valide.".to_owned(),
                );
            }
            let bytes = std::fs::read(&canonical_request)
                .map_err(|error| format!("Lecture de la demande vocale impossible : {error}"))?;
            self.voice.tts_request_sha256 = format!("{:x}", sha2::Sha256::digest(&bytes));
            let request: Value = serde_json::from_slice(&bytes)
                .map_err(|error| format!("La dernière demande vocale est illisible : {error}"))?;
            if request.get("project_id").and_then(Value::as_str)
                != Some(self.shell.project_id.as_str())
            {
                return Ok(());
            }
            let text = request
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if text.chars().count() > 20_000 {
                return Err("Le texte de la dernière demande dépasse la limite vocale.".to_owned());
            }
            self.voice.tts_text = text.to_owned();
            self.voice.tts_purpose = request
                .get("purpose")
                .and_then(Value::as_str)
                .unwrap_or("audition")
                .to_owned();
            self.voice.tts_language = request
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or("auto")
                .to_owned();
            self.voice.tts_voice = request
                .get("voice")
                .and_then(Value::as_str)
                .unwrap_or(VOICE_TTS_DEFAULT_VOICE)
                .to_owned();
            self.voice.tts_batch_mode =
                request.get("schema_version").and_then(Value::as_u64) == Some(2);
            if self.voice.tts_batch_mode {
                self.voice.tts_request_id = request
                    .get("batch_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.voice.tts_batch_settings = voice_tts_default_batch_settings();
                if let Some(profiles) = request.get("profiles").and_then(Value::as_array) {
                    for entry in profiles {
                        let Some(profile) = entry.get("profile").and_then(Value::as_str) else {
                            continue;
                        };
                        let Some(settings) =
                            local_voice_tts_settings(entry.get("settings").unwrap_or(&Value::Null))
                        else {
                            continue;
                        };
                        self.voice
                            .tts_batch_settings
                            .insert(profile.to_owned(), settings);
                    }
                }
                self.voice.tts_profile = "natural".to_owned();
                self.voice.tts_settings = self
                    .voice
                    .tts_batch_settings
                    .get("natural")
                    .cloned()
                    .unwrap_or_else(voice_tts_default_settings);
            } else {
                self.voice.tts_request_id = request
                    .get("request_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.voice.tts_profile = request
                    .get("profile")
                    .and_then(Value::as_str)
                    .unwrap_or("natural")
                    .to_owned();
                if let Some(settings) =
                    local_voice_tts_settings(request.get("settings").unwrap_or(&Value::Null))
                {
                    self.voice.tts_settings = settings;
                }
            }
            self.voice.tts_request_path = Some(canonical_request);
            if let Some(request_path) = self.voice.tts_request_path.clone() {
                self.shell.module_action_id = "audio.tts-preflight".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path.display().to_string());
                self.scripts.inputs.insert(
                    "requestSha256".to_owned(),
                    self.voice.tts_request_sha256.clone(),
                );
            }
            self.voice.tts_notice = Some(
                "Dernière demande locale rechargée. Relance le précontrôle avant de générer."
                    .to_owned(),
            );
            Ok(())
        })();
        if let Err(error) = loaded {
            self.voice.tts_error = Some(error);
        }
    }

    fn voice_audition_candidates(&self) -> Vec<(Value, ArtifactRecord)> {
        self.voice
            .tts_audition_history
            .iter()
            .filter_map(|result| {
                let request_id = result.get("requestId").and_then(Value::as_str)?;
                let artifact = self
                    .voice
                    .tts_artifacts
                    .iter()
                    .find(|artifact| {
                        artifact.project_id == self.shell.project_id
                            && artifact.tool_id == "voice"
                            && artifact.kind == "audio"
                            && artifact.metadata.get("requestId").and_then(Value::as_str)
                                == Some(request_id)
                    })?
                    .clone();
                Some((result.clone(), artifact))
            })
            .collect()
    }

    fn approve_voice_tts_audition(&mut self, audition: &Value) {
        let Some(signature) = voice_tts_signature(&self.shell.project_id, audition) else {
            self.voice.tts_error = Some(
                "L’audition ne contient pas une signature voix/langue/profil vérifiable."
                    .to_owned(),
            );
            return;
        };
        let voice_id = audition
            .get("voiceId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let voice_label = audition
            .get("voiceLabel")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let voice = audition
            .get("voice")
            .and_then(Value::as_str)
            .filter(|voice| matches!(*voice, "male" | "female" | "henri"))
            .or_else(|| {
                if voice_id.ends_with("-HenriNeural") || voice_label.contains("Henri") {
                    Some("henri")
                } else if voice_label.starts_with("Voix féminine") {
                    Some("female")
                } else if voice_label.starts_with("Voix masculine") {
                    Some("male")
                } else {
                    None
                }
            });
        let language = audition
            .get("requestedLanguage")
            .and_then(Value::as_str)
            .filter(|language| {
                matches!(*language, "auto" | "fr" | "en" | "es" | "it" | "de" | "pt")
            })
            .or_else(|| {
                audition
                    .get("language")
                    .and_then(Value::as_str)
                    .filter(|language| matches!(*language, "fr" | "en" | "es" | "it" | "de" | "pt"))
            });
        let profile = audition
            .get("profile")
            .and_then(Value::as_str)
            .filter(|profile| matches!(*profile, "natural" | "warm" | "clear" | "dynamic"));
        let settings = audition.get("settings").and_then(local_voice_tts_settings);
        let Some((voice, language, profile, settings)) =
            voice.zip(language).zip(profile).zip(settings).map(
                |(((voice, language), profile), settings)| (voice, language, profile, settings),
            )
        else {
            self.voice.tts_error = Some("Impossible de reprendre la voix, la langue ou les réglages exacts de cette audition.".to_owned());
            return;
        };
        let request_id = audition
            .get("requestId")
            .and_then(Value::as_str)
            .filter(|request_id| is_uuid_v4_identifier(request_id));
        let Some(request_id) = request_id else {
            self.voice.tts_error =
                Some("L’identifiant de l’audition ne peut pas être validé.".to_owned());
            return;
        };
        self.voice.tts_voice = voice.to_owned();
        self.voice.tts_language = language.to_owned();
        self.voice.tts_profile = profile.to_owned();
        self.voice.tts_settings = settings.clone();
        self.voice
            .tts_batch_settings
            .insert(profile.to_owned(), settings);
        self.voice.tts_batch_mode = false;
        self.voice.tts_approved_signature = Some(signature);
        self.voice.tts_approved_audition_request_id = Some(request_id.to_owned());
        self.voice.tts_request_stale = true;
        self.voice.tts_preflight = None;
        self.voice.tts_error = None;
        self.voice.tts_notice = Some("Profil d’audition validé. La voix, la langue et les réglages exacts sont chargés pour une narration individuelle.".to_owned());
    }

    fn poll_voice_review_center(&mut self, ctx: &egui::Context) {
        if self.voice.review_loaded_project_id != self.shell.project_id {
            self.voice.review_loaded_project_id = self.shell.project_id.clone();
            self.voice.review_choices.clear();
            self.voice.review_error = None;
            self.voice.review_notice = None;
            self.voice.review_next_poll = Instant::now();
        }

        let poll_result = self
            .voice
            .review_poll
            .as_ref()
            .map(|(_, receiver)| receiver.try_recv());
        match poll_result {
            Some(Ok(result)) => {
                let (project_id, _) = self.voice.review_poll.take().unwrap();
                if project_id == self.shell.project_id {
                    match result {
                        Ok(choices) => {
                            self.voice.review_choices = choices;
                            self.voice.review_error = None;
                        }
                        Err(error) => self.voice.review_error = Some(error),
                    }
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.voice.review_poll = None;
                self.voice.review_error =
                    Some("La lecture du registre partagé s’est arrêtée sans réponse.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let decision_result = self
            .voice
            .review_decision
            .as_ref()
            .map(|(_, _, receiver)| receiver.try_recv());
        match decision_result {
            Some(Ok(result)) => {
                let (project_id, choice_id, _) = self.voice.review_decision.take().unwrap();
                self.voice.review_deciding = None;
                if project_id == self.shell.project_id {
                    match result {
                        Ok(()) => {
                            self.voice.review_error = None;
                            self.voice.review_notice = Some(
                                "Décision enregistrée dans le registre partagé. Le Web et Desktop la relisent automatiquement.".to_owned(),
                            );
                            let _ = choice_id;
                            self.voice.review_next_poll = Instant::now();
                        }
                        Err(error) => {
                            self.voice.review_error = Some(error);
                            self.voice.review_next_poll = Instant::now();
                        }
                    }
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.voice.review_decision = None;
                self.voice.review_deciding = None;
                self.voice.review_error =
                    Some("L’enregistrement de la décision s’est arrêté sans réponse.".to_owned());
                self.voice.review_next_poll = Instant::now();
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        if self.voice.review_poll.is_none()
            && self.voice.review_decision.is_none()
            && !self.shell.project_id.is_empty()
            && Instant::now() >= self.voice.review_next_poll
        {
            let project_id = self.shell.project_id.clone();
            let request_project_id = project_id.clone();
            let (sender, receiver) = mpsc::channel();
            self.voice.review_poll = Some((project_id, receiver));
            self.voice.review_next_poll = Instant::now() + Duration::from_millis(2500);
            std::thread::Builder::new()
                .name("desktop-voice-review-poll".to_owned())
                .spawn(move || {
                    let _ = sender.send(crate::voice_review::load(&request_project_id));
                })
                .ok();
        }
        if self.voice.review_poll.is_some() || self.voice.review_decision.is_some() {
            ctx.request_repaint_after(Duration::from_millis(180));
        }
    }

    fn submit_voice_review_decision(
        &mut self,
        choice: crate::voice_review::ReviewChoice,
        decision: &'static str,
    ) {
        if self.voice.review_decision.is_some()
            || choice.status != crate::voice_review::ReviewStatus::Pending
        {
            return;
        }
        let project_id = self.shell.project_id.clone();
        let group_id = choice.group_id.clone();
        let choice_id = choice.choice_id.clone();
        let request_project_id = project_id.clone();
        self.voice.review_deciding = Some((group_id.clone(), choice_id.clone()));
        self.voice.review_notice = None;
        self.voice.review_error = None;
        let (sender, receiver) = mpsc::channel();
        self.voice.review_decision = Some((project_id, choice_id, receiver));
        std::thread::Builder::new()
            .name("desktop-voice-review-decision".to_owned())
            .spawn(move || {
                let _ = sender.send(crate::voice_review::submit_decision(
                    &request_project_id,
                    &choice,
                    decision,
                ));
            })
            .ok();
    }

    pub(super) fn close_audio_previews(&mut self) -> Result<(), String> {
        self.close_audacity_comparison();
        let mut close_errors = self
            .audacity_comparison_error()
            .into_iter()
            .collect::<Vec<_>>();
        if let Err(error) = self.close_artifact_audio_preview() {
            close_errors.push(error);
        }
        if close_errors.is_empty() {
            Ok(())
        } else {
            Err(close_errors.join(" · "))
        }
    }

    fn start_voice_review_audio_preview(&mut self, artifact: crate::voice_review::ReviewArtifact) {
        if let Err(error) = self.close_audio_previews() {
            self.artifacts.audio_preview_name = Some(artifact.name.clone());
            self.artifacts.audio_preview_error = Some(error);
            return;
        }
        self.artifacts.audio_preview_name = Some(artifact.name.clone());
        self.artifacts.audio_preview_error = None;
        self.artifacts.audio_preview_notice = None;
        let ffmpeg = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => {
                self.artifacts.audio_preview_error = Some(error);
                return;
            }
        };
        let project_id = self.shell.project_id.clone();
        let (sender, receiver) = mpsc::channel();
        self.artifacts.audio_preview_receiver = Some(receiver);
        self.artifacts.audio_preview_loading = true;
        std::thread::Builder::new()
            .name("desktop-voice-review-audio".to_owned())
            .spawn(move || {
                let result = (|| {
                    let source = crate::voice_review::download_audio(&project_id, &artifact)?;
                    let expected_sha256 = (|| {
                        let mut file =
                            std::fs::File::open(&source).map_err(|error| error.to_string())?;
                        let mut hasher = Sha256::new();
                        let mut buffer = [0_u8; 64 * 1024];
                        loop {
                            let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
                            if read == 0 {
                                break;
                            }
                            hasher.update(&buffer[..read]);
                        }
                        Ok::<String, String>(format!("{:x}", hasher.finalize()))
                    })();
                    let expected_sha256 = match expected_sha256 {
                        Ok(value) => value,
                        Err(error) => {
                            let _ = std::fs::remove_file(&source);
                            return Err(format!(
                                "Impossible de vérifier l’audio téléchargé : {error}"
                            ));
                        }
                    };
                    let preview =
                        crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg);
                    let _ = std::fs::remove_file(&source);
                    preview
                })();
                if let Err(std::sync::mpsc::SendError(Ok(path))) = sender.send(result) {
                    let _ = std::fs::remove_file(path);
                }
            })
            .ok();
    }

    fn render_voice_review_center(&mut self, ui: &mut egui::Ui) {
        self.poll_voice_review_center(ui.ctx());
        let mut refresh = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("À écouter et valider");
                if ui.small_button("Actualiser").clicked() {
                    refresh = true;
                }
            });
            ui.label("Cet espace natif et l’espace Outils web partagent le même registre de décisions. Une validation dans l’un apparaît automatiquement dans l’autre.");
            if self.voice.review_poll.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Lecture des demandes partagées…");
                });
            }
            if self.voice.review_loaded_project_id.is_empty() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Choisissez un projet pour consulter ses demandes de validation.",
                );
            }
            if let Some(error) = &self.voice.review_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(notice) = &self.voice.review_notice {
                ui.colored_label(crate::ui_theme::success(ui), notice);
            }
        });
        if refresh {
            self.voice.review_next_poll = Instant::now();
            self.voice.review_error = None;
        }

        let pending = self
            .voice
            .review_choices
            .iter()
            .filter(|choice| choice.status == crate::voice_review::ReviewStatus::Pending)
            .cloned()
            .collect::<Vec<_>>();
        let decided = self
            .voice
            .review_choices
            .iter()
            .filter(|choice| choice.status != crate::voice_review::ReviewStatus::Pending)
            .take(8)
            .cloned()
            .collect::<Vec<_>>();
        let mut audio_request = None;
        let mut decision_request = None;
        let decision_busy = self.voice.review_decision.is_some();

        if pending.is_empty()
            && self.voice.review_error.is_none()
            && self.voice.review_poll.is_none()
            && !self.shell.project_id.is_empty()
        {
            ui.label("Aucune validation vocale en attente pour ce projet.");
        }
        for choice in pending {
            ui.add_space(6.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                let kind = if choice.action == "voice-narration" {
                    "Narration complète"
                } else {
                    "Audition de voix"
                };
                ui.strong(format!("{kind} · {}", choice.title));
                ui.colored_label(crate::ui_theme::warning(ui), "L’agent attend votre choix.");
                for artifact in &choice.artifacts {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&artifact.name);
                        if let Some(duration) = artifact.duration_seconds {
                            ui.label(format!("{duration:.2} s"));
                        }
                        if ui.small_button("Écouter dans Desktop").clicked() {
                            audio_request = Some(artifact.clone());
                        }
                    });
                    if let Some(warning) = &artifact.timing_warning {
                        ui.colored_label(crate::ui_theme::warning(ui), warning);
                    }
                    if artifact.audio_url.is_none() {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            "Le lien audio n’est pas disponible dans cet artefact.",
                        );
                    }
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!decision_busy, egui::Button::new("Valider ce choix"))
                        .clicked()
                    {
                        decision_request = Some((choice.clone(), "approved"));
                    }
                    if ui
                        .add_enabled(!decision_busy, egui::Button::new("Écarter ce choix"))
                        .clicked()
                    {
                        decision_request = Some((choice.clone(), "rejected"));
                    }
                    if self
                        .voice
                        .review_deciding
                        .as_ref()
                        .is_some_and(|(group, choice_id)| {
                            group == &choice.group_id && choice_id == &choice.choice_id
                        })
                    {
                        ui.spinner();
                        ui.label("Enregistrement dans le registre partagé…");
                    }
                });
            });
        }

        if !decided.is_empty() {
            egui::CollapsingHeader::new(format!("Décisions synchronisées ({})", decided.len()))
                .show(ui, |ui| {
                    for choice in &decided {
                        let color = match choice.status {
                            crate::voice_review::ReviewStatus::Approved => {
                                crate::ui_theme::success(ui)
                            }
                            crate::voice_review::ReviewStatus::Rejected => egui::Color32::GRAY,
                            crate::voice_review::ReviewStatus::Inconsistent => {
                                crate::ui_theme::error(ui)
                            }
                            crate::voice_review::ReviewStatus::Pending => {
                                crate::ui_theme::warning(ui)
                            }
                        };
                        ui.colored_label(
                            color,
                            format!("{} · {}", choice.status.label(), choice.title),
                        );
                    }
                });
        }

        if let Some(artifact) = audio_request {
            self.start_voice_review_audio_preview(artifact);
        }
        if let Some((choice, decision)) = decision_request {
            self.submit_voice_review_decision(choice, decision);
        }
        self.artifact_audio_preview_screen(ui);
    }

    fn start_voice_comparison(&mut self) {
        self.close_voice_comparison();
        self.voice.comparison_error = None;
        let candidates = self.voice_audition_candidates();
        let selected = candidates
            .into_iter()
            .filter(|(result, _)| {
                result
                    .get("requestId")
                    .and_then(Value::as_str)
                    .is_some_and(|id| self.voice.comparison_selection.contains(id))
            })
            .collect::<Vec<_>>();
        if !(2..=4).contains(&selected.len()) {
            self.voice.comparison_error = Some("Sélectionne de deux à quatre auditions disponibles pour lancer leur lecture simultanée.".to_owned());
            return;
        }
        let ffmpeg = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => {
                self.voice.comparison_error = Some(error);
                return;
            }
        };
        let mut inputs = Vec::new();
        for (result, artifact) in selected {
            let request_id = result
                .get("requestId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let label = format!(
                "{} · {}",
                result
                    .get("voiceLabel")
                    .and_then(Value::as_str)
                    .unwrap_or("Edge TTS"),
                result
                    .get("profile")
                    .and_then(Value::as_str)
                    .unwrap_or("profil inconnu")
            );
            let source = match local_desktop_artifact_path(&artifact.storage_ref) {
                Ok(path) => path,
                Err(error) => {
                    self.voice.comparison_error = Some(error);
                    return;
                }
            };
            match std::fs::metadata(&source) {
                Ok(metadata)
                    if metadata.is_file()
                        && metadata.len() > 0
                        && metadata.len() <= 32 * 1024 * 1024 => {}
                Ok(_) => {
                    self.voice.comparison_error = Some("Chaque audition doit être un fichier non vide de 32 Mio maximum pour le comparatif simultané.".to_owned());
                    return;
                }
                Err(error) => {
                    self.voice.comparison_error =
                        Some(format!("Impossible de lire une audition Desktop : {error}"));
                    return;
                }
            }
            inputs.push((request_id, label, source, artifact.sha256));
        }
        let (sender, receiver) = mpsc::channel();
        self.voice.comparison_receiver = Some(receiver);
        self.voice.comparison_loading = true;
        std::thread::spawn(move || {
            let mut prepared: Vec<VoiceComparisonPreview> = Vec::new();
            let mut total_preview_bytes = 0u64;
            let mut failure = None;
            for (request_id, label, source, expected_sha256) in inputs {
                match crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg) {
                    Ok(path) => match std::fs::metadata(&path) {
                        Ok(metadata)
                            if total_preview_bytes.saturating_add(metadata.len())
                                <= 64 * 1024 * 1024 =>
                        {
                            total_preview_bytes += metadata.len();
                            prepared.push((request_id, label, path));
                        }
                        Ok(_) => {
                            let _ = std::fs::remove_file(&path);
                            failure = Some("Le cache audio simultané dépasserait 64 Mio; réduis le nombre ou la durée des auditions.".to_owned());
                            break;
                        }
                        Err(error) => {
                            let _ = std::fs::remove_file(&path);
                            failure = Some(format!(
                                "Impossible de vérifier le cache d’une audition : {error}"
                            ));
                            break;
                        }
                    },
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = failure {
                for (_, _, path) in prepared {
                    let _ = std::fs::remove_file(path);
                }
                let _ = sender.send(Err(error));
            } else if let Err(std::sync::mpsc::SendError(Ok(prepared))) = sender.send(Ok(prepared))
            {
                for (_, _, path) in prepared {
                    let _ = std::fs::remove_file(path);
                }
            }
        });
    }

    pub(super) fn poll_voice_comparison(&mut self, ctx: &egui::Context) {
        if self.voice.comparison_loading {
            let received = self
                .voice
                .comparison_receiver
                .as_ref()
                .map(Receiver::try_recv);
            match received {
                Some(Ok(Ok(previews))) => {
                    self.voice.comparison_receiver = None;
                    self.voice.comparison_loading = false;
                    let mut pending_previews = previews.into_iter();
                    let mut open_error = None;
                    while let Some((request_id, label, wav_path)) = pending_previews.next() {
                        let mut player = crate::audio_preview::AudioPlayer::default();
                        match player.open(&wav_path) {
                            Ok(_) => self.voice.comparison_players.push(VoiceComparisonPlayer {
                                request_id,
                                label,
                                wav_path,
                                player,
                            }),
                            Err(error) => {
                                let _ = std::fs::remove_file(&wav_path);
                                open_error = Some(error);
                                break;
                            }
                        }
                    }
                    if let Some(error) = open_error {
                        let mut close_errors = Vec::new();
                        for (_, _, wav_path) in pending_previews {
                            let _ = std::fs::remove_file(wav_path);
                        }
                        for mut candidate in self.voice.comparison_players.drain(..) {
                            if let Err(close_error) = candidate.player.close() {
                                close_errors.push(close_error);
                            }
                            let _ = std::fs::remove_file(candidate.wav_path);
                        }
                        self.voice.comparison_error = Some(if close_errors.is_empty() {
                            error
                        } else {
                            format!(
                                "{error} Fermeture des lecteurs : {}",
                                close_errors.join(" · ")
                            )
                        });
                    } else if self.voice.comparison_players.len() < 2 {
                        let mut close_errors = Vec::new();
                        for mut candidate in self.voice.comparison_players.drain(..) {
                            if let Err(error) = candidate.player.close() {
                                close_errors.push(error);
                            }
                            let _ = std::fs::remove_file(candidate.wav_path);
                        }
                        let message = "Moins de deux lecteurs audio ont pu s’ouvrir; vérifie les auditions puis réessaie.";
                        self.voice.comparison_error = Some(if close_errors.is_empty() {
                            message.to_owned()
                        } else {
                            format!(
                                "{message} Fermeture des lecteurs : {}",
                                close_errors.join(" · ")
                            )
                        });
                    }
                }
                Some(Ok(Err(error))) => {
                    self.voice.comparison_receiver = None;
                    self.voice.comparison_loading = false;
                    self.voice.comparison_error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.voice.comparison_receiver = None;
                    self.voice.comparison_loading = false;
                    self.voice.comparison_error = Some(
                        "La préparation des auditions s’est arrêtée sans résultat.".to_owned(),
                    );
                }
                Some(Err(TryRecvError::Empty)) | None => {}
            }
        }
        for candidate in &mut self.voice.comparison_players {
            if let Err(error) = candidate.player.refresh() {
                self.voice.comparison_error = Some(error);
            }
        }
        if self.voice.comparison_loading {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self
            .voice
            .comparison_players
            .iter()
            .any(|candidate| candidate.player.is_playing())
        {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn play_voice_comparison(&mut self) {
        let mut errors = Vec::new();
        for candidate in &mut self.voice.comparison_players {
            if let Err(error) = candidate.player.stop() {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            for candidate in &mut self.voice.comparison_players {
                if let Err(error) = candidate.player.play() {
                    errors.push(error);
                }
            }
        }
        if !errors.is_empty() {
            for candidate in &mut self.voice.comparison_players {
                let _ = candidate.player.stop();
            }
        }
        self.voice.comparison_error = (!errors.is_empty()).then(|| errors.join(" · "));
    }

    fn stop_voice_comparison(&mut self) {
        let mut errors = Vec::new();
        for candidate in &mut self.voice.comparison_players {
            if let Err(error) = candidate.player.stop() {
                errors.push(error);
            }
        }
        self.voice.comparison_error = (!errors.is_empty()).then(|| errors.join(" · "));
    }

    pub(super) fn close_voice_comparison(&mut self) {
        self.voice.comparison_receiver = None;
        self.voice.comparison_loading = false;
        let mut close_errors = Vec::new();
        for mut candidate in self.voice.comparison_players.drain(..) {
            if let Err(error) = candidate.player.close() {
                close_errors.push(error);
            }
            let _ = std::fs::remove_file(&candidate.wav_path);
        }
        self.voice.comparison_error = (!close_errors.is_empty()).then(|| {
            format!(
                "Fermeture des lecteurs audio : {}",
                close_errors.join(" · ")
            )
        });
    }

    fn prepare_voice_tts_request(&mut self) {
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
        if self.scripts.run.as_ref().is_some_and(|run| {
            matches!(
                run.get("scriptId").and_then(Value::as_str),
                Some(
                    "audio.tts-preflight"
                        | "audio.tts-generate"
                        | "audio.capcut-sync-preflight"
                        | "audio.capcut-sync-apply"
                )
            ) && run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            self.voice.tts_error = Some("Attends la fin ou l’annulation de l’action vocale en cours avant de préparer une autre demande.".to_owned());
            return;
        }
        if self.shell.project_id.is_empty()
            || self.shell.project_id == "desktop-global"
            || !self
                .project_catalog
                .projects
                .iter()
                .any(|project| project.project_id == self.shell.project_id)
        {
            self.voice.tts_error =
                Some("Sélectionne un projet Desktop avant de préparer une narration.".to_owned());
            return;
        }
        let text = self.voice.tts_text.trim();
        let character_count = text.chars().count();
        let max_characters = if self.voice.tts_purpose == "audition" {
            1_500
        } else {
            20_000
        };
        if character_count == 0 || character_count > max_characters {
            self.voice.tts_error = Some(format!(
                "Le texte doit contenir de 1 à {max_characters} caractères (actuellement {character_count})."
            ));
            return;
        }
        if self.voice.tts_purpose == "audition" {
            let paragraphs: Vec<_> = text
                .lines()
                .map(str::trim)
                .filter(|paragraph| !paragraph.is_empty())
                .collect();
            if paragraphs.len() < 2 || !paragraphs[1].chars().any(char::is_numeric) {
                self.voice.tts_error = Some("L’audition doit contenir une ouverture, puis un second paragraphe avec un nombre écrit en chiffres.".to_owned());
                return;
            }
        } else if self.voice.tts_approved_audition_request_id.is_none()
            || self.voice.tts_approved_signature.is_none()
        {
            self.voice.tts_error = Some(
                "La narration complète doit référencer une audition que tu as écoutée et validée."
                    .to_owned(),
            );
            return;
        }
        if self.voice.tts_purpose == "narration" && self.voice.tts_batch_mode {
            self.voice.tts_error = Some("La narration complète utilise un seul profil validé; prépare une demande individuelle après avoir écouté une audition.".to_owned());
            return;
        }
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.voice.tts_error = Some(
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande Desktop ne peut pas être créée.".to_owned(),
            );
            return;
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let settings = json!({
            "rate": self.voice.tts_settings.get("rate").copied().unwrap_or(2),
            "pitch": self.voice.tts_settings.get("pitch").copied().unwrap_or(0),
            "volume": self.voice.tts_settings.get("volume").copied().unwrap_or(0),
            "bass": self.voice.tts_settings.get("bass").copied().unwrap_or(0),
            "presence": self.voice.tts_settings.get("presence").copied().unwrap_or(0),
            "brilliance": self.voice.tts_settings.get("brilliance").copied().unwrap_or(0),
        });
        let mut request = if self.voice.tts_batch_mode {
            let mut allocated_ids = BTreeSet::from([request_id.to_lowercase()]);
            let profiles: Vec<Value> = ["natural", "warm", "clear", "dynamic"]
                .into_iter()
                .map(|profile| {
                    let profile_settings = self
                        .voice
                        .tts_batch_settings
                        .get(profile)
                        .cloned()
                        .unwrap_or_else(|| voice_tts_profile_settings(profile));
                    let profile_request_id = loop {
                        let candidate = uuid::Uuid::new_v4().to_string();
                        if allocated_ids.insert(candidate.to_lowercase()) {
                            break candidate;
                        }
                    };
                    json!({
                        "request_id": profile_request_id,
                        "profile": profile,
                        "settings": profile_settings,
                    })
                })
                .collect();
            json!({
                "schema_version": 2,
                "batch_id": request_id,
                "project_id": self.shell.project_id,
                "purpose": "audition",
                "text": text,
                "language": self.voice.tts_language,
                "voice": self.voice.tts_voice,
                "profiles": profiles,
            })
        } else {
            json!({
                "schema_version": 1,
                "request_id": request_id,
                "project_id": self.shell.project_id,
                "purpose": self.voice.tts_purpose.as_str(),
                "text": text,
                "language": self.voice.tts_language,
                "voice": self.voice.tts_voice,
                "profile": self.voice.tts_profile,
                "settings": settings,
            })
        };
        let request_id = request_id;
        if self.voice.tts_purpose == "narration" {
            request["approved_audition_request_id"] =
                json!(self.voice.tts_approved_audition_request_id.as_deref());
        }
        let request_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("agent-inputs");
        let request_path = request_dir.join(format!("voice-tts-{request_id}.json"));
        let request_bytes = match serde_json::to_vec_pretty(&request) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.voice.tts_error = Some(format!(
                    "Impossible de sérialiser la demande vocale : {error}"
                ));
                return;
            }
        };
        let request_sha256 = format!("{:x}", sha2::Sha256::digest(&request_bytes));
        let saved = (|| -> Result<(), String> {
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de préparer agent-inputs : {error}"))?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&request_path)
                .map_err(|error| format!("Impossible d’écrire la demande vocale : {error}"))?;
            std::io::Write::write_all(&mut file, &request_bytes)
                .and_then(|_| file.sync_all())
                .map_err(|error| format!("Écriture de la demande vocale incomplète : {error}"))
        })();
        match saved {
            Ok(()) => {
                self.voice.tts_request_path = Some(request_path.clone());
                self.voice.tts_request_id = request_id;
                self.voice.tts_request_sha256 = request_sha256.clone();
                self.voice.tts_request_stale = false;
                self.voice.tts_preflight = None;
                if self.voice.tts_purpose == "narration" {
                    self.voice.tts_result = None;
                }
                self.shell.module_action_id = "audio.tts-preflight".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path.display().to_string());
                self.scripts
                    .inputs
                    .insert("requestSha256".to_owned(), request_sha256);
                self.scripts.plan = None;
                self.voice.tts_notice = Some("Demande versionnée enregistrée dans agent-inputs. Lance le précontrôle allowlisté ci-dessous.".to_owned());
            }
            Err(error) => self.voice.tts_error = Some(error),
        }
    }

    fn prepare_voice_tts_generation(&mut self) {
        let ready = self.voice.tts_preflight.as_ref().is_some_and(|preflight| {
            self.voice
                .tts_request_path
                .as_ref()
                .and_then(|path| local_voice_request_metadata(&path.to_string_lossy()))
                .is_some_and(|metadata| {
                    (metadata.schema_version == 2) == self.voice.tts_batch_mode
                        && metadata.request_id == self.voice.tts_request_id
                        && metadata.request_sha256 == self.voice.tts_request_sha256
                        && voice_tts_preflight_matches(preflight, &metadata, &self.shell.project_id)
                })
        });
        if self.voice.tts_request_stale || !ready {
            self.voice.tts_error = Some("Prépare une nouvelle demande puis termine son précontrôle avant de lancer Edge TTS.".to_owned());
            return;
        }
        if self.voice.tts_purpose == "narration" {
            let approved = self.voice.tts_approved_signature.as_deref();
            let current = self
                .voice
                .tts_preflight
                .as_ref()
                .and_then(|preflight| voice_tts_signature(&self.shell.project_id, preflight));
            let approved_id = self.voice.tts_approved_audition_request_id.as_deref();
            let preflight_id = self
                .voice
                .tts_preflight
                .as_ref()
                .and_then(|preflight| preflight.get("approvedAuditionRequestId"))
                .and_then(Value::as_str);
            if approved.is_none()
                || approved != current.as_deref()
                || approved_id.is_none()
                || approved_id != preflight_id
            {
                self.voice.tts_error = Some("Génère une audition courte, ouvre puis écoute son MP3 et valide explicitement cette même voix et ces réglages avant la narration complète.".to_owned());
                return;
            }
        }
        let Some(request_path) = self.voice.tts_request_path.clone() else {
            self.voice.tts_error = Some("Le chemin de la demande vocale est absent.".to_owned());
            return;
        };
        self.shell.module_action_id = "audio.tts-generate".to_owned();
        self.scripts.selected_id = self.shell.module_action_id.clone();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path.display().to_string());
        self.scripts.plan = None;
        self.voice.tts_result = None;
        self.voice.tts_error = None;
        self.voice.tts_notice = Some(if self.voice.tts_purpose == "audition" {
            "Le précontrôle correspond à l’extrait. La génération de l’audition demandera une confirmation explicite.".to_owned()
        } else {
            "Une audition écoutée et validée correspond à cette voix et à ces réglages. La narration complète demandera une confirmation explicite.".to_owned()
        });
    }

    pub(super) fn voice_tts_generation_allowed(&self) -> bool {
        if self.voice.tts_request_stale || self.voice.tts_request_path.is_none() {
            return false;
        }
        let Some(preflight) = self.voice.tts_preflight.as_ref() else {
            return false;
        };
        let expected_format = if self.voice.tts_batch_mode {
            "track-content-voice-tts-batch-preflight-v1"
        } else {
            "track-content-voice-tts-preflight-v1"
        };
        if preflight.get("format").and_then(Value::as_str) != Some(expected_format)
            || preflight.get("ready").and_then(Value::as_bool) != Some(true)
            || preflight.get("projectId").and_then(Value::as_str)
                != Some(self.shell.project_id.as_str())
            || voice_tts_preflight_request_id(preflight) != Some(self.voice.tts_request_id.as_str())
            || preflight.get("requestSha256").and_then(Value::as_str)
                != Some(self.voice.tts_request_sha256.as_str())
            || preflight.get("purpose").and_then(Value::as_str)
                != Some(self.voice.tts_purpose.as_str())
        {
            return false;
        }
        if self.voice.tts_purpose == "audition" {
            return true;
        }
        let Some(approved) = self.voice.tts_approved_signature.as_deref() else {
            return false;
        };
        let approved_id = self.voice.tts_approved_audition_request_id.as_deref();
        let preflight_id = preflight
            .get("approvedAuditionRequestId")
            .and_then(Value::as_str);
        approved_id.is_some()
            && approved_id == preflight_id
            && voice_tts_signature(&self.shell.project_id, preflight).as_deref() == Some(approved)
    }

    fn prepare_voice_sync_request(&mut self, audio: &ArtifactRecord, report: &ArtifactRecord) {
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.voice.tts_error = Some("Le projet Desktop actif est introuvable.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|draft_id| !draft_id.is_empty())
        else {
            self.voice.tts_error = Some(
                "Liaison CapCut absente : lie d’abord ce projet Desktop à son brouillon exact."
                    .to_owned(),
            );
            return;
        };
        if project.project_id == "desktop-global"
            || project.title.trim().is_empty()
            || project.capcut_title.as_deref() != Some(project.title.as_str())
        {
            self.voice.tts_error = Some("La synchronisation exige le titre exact du projet Desktop et de son brouillon CapCut lié.".to_owned());
            return;
        }
        let request_id = self
            .voice
            .tts_result
            .as_ref()
            .and_then(|result| result.get("requestId"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        if request_id.is_empty()
            || audio.project_id != project.project_id
            || report.project_id != project.project_id
            || audio.tool_id != "voice"
            || report.tool_id != "voice"
            || audio.kind != "audio"
            || report.kind != "report"
            || audio.metadata.get("requestId").and_then(Value::as_str) != Some(request_id)
            || report.metadata.get("requestId").and_then(Value::as_str) != Some(request_id)
        {
            self.voice.tts_error = Some("Les artefacts audio et rapport doivent provenir de la même narration Edge TTS enregistrée pour le projet actif.".to_owned());
            return;
        }
        if !self.voice.sync_offset_seconds.is_finite()
            || !(0.0..=86_400.0).contains(&self.voice.sync_offset_seconds)
        {
            self.voice.tts_error =
                Some("Le décalage doit être compris entre 0 et 86 400 secondes.".to_owned());
            return;
        }
        for artifact in [audio, report] {
            let path = match local_desktop_artifact_path(&artifact.storage_ref) {
                Ok(path) => path,
                Err(error) => {
                    self.voice.tts_error = Some(error);
                    return;
                }
            };
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.voice.tts_error = Some(format!(
                        "Impossible de relire l’artefact {} : {error}",
                        artifact.name
                    ));
                    return;
                }
            };
            if format!("{:x}", Sha256::digest(&bytes)) != artifact.sha256 {
                self.voice.tts_error = Some(format!(
                    "L’empreinte de {} ne correspond plus au résultat SQLite.",
                    artifact.name
                ));
                return;
            }
        }
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.voice.tts_error = Some("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande de synchronisation Desktop ne peut pas être créée.".to_owned());
            return;
        };
        let operation_id = format!("voice-sync-{}", uuid::Uuid::new_v4().simple());
        let request = json!({
            "schema_version": 1,
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
            "expected_revision": project.current_revision,
            "audio_artifact_id": audio.artifact_id,
            "report_artifact_id": report.artifact_id,
            "offset_seconds": self.voice.sync_offset_seconds,
            "operation_id": operation_id,
        });
        let request_bytes = match serde_json::to_vec_pretty(&request) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.voice.tts_error = Some(format!(
                    "Impossible de sérialiser la demande de synchronisation : {error}"
                ));
                return;
            }
        };
        let request_sha256 = format!("{:x}", Sha256::digest(&request_bytes));
        let request_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("agent-inputs");
        let request_path = request_dir.join(format!(
            "capcut-voice-sync-{}.json",
            request["operation_id"].as_str().unwrap_or_default()
        ));
        let saved = (|| -> Result<(), String> {
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de préparer agent-inputs : {error}"))?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&request_path)
                .map_err(|error| {
                    format!("Impossible d’écrire la demande de synchronisation : {error}")
                })?;
            file.write_all(&request_bytes)
                .and_then(|_| file.sync_all())
                .map_err(|error| {
                    format!("Écriture incomplète de la demande de synchronisation : {error}")
                })
        })();
        match saved {
            Ok(()) => {
                self.voice.sync_request_path = Some(request_path.clone());
                self.voice.sync_request_sha256 = request_sha256.clone();
                self.voice.sync_preflight = None;
                self.shell.module_action_id = "audio.capcut-sync-preflight".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path.display().to_string());
                self.scripts
                    .inputs
                    .insert("requestSha256".to_owned(), request_sha256);
                self.scripts.plan = None;
                self.voice.tts_notice = Some("Demande liée à la narration et à la révision Desktop enregistrée. Lance le précontrôle avant toute écriture CapCut.".to_owned());
            }
            Err(error) => self.voice.tts_error = Some(error),
        }
    }

    fn save_voice_tts_copy(&mut self, artifact: &ArtifactRecord) {
        let requested = PathBuf::from(self.voice.tts_export_path.trim());
        if !requested.is_absolute() {
            self.voice.tts_error =
                Some("Indique un chemin absolu pour enregistrer la copie du résultat.".to_owned());
            return;
        }
        if requested.exists() {
            self.voice.tts_error = Some("Le fichier de destination existe déjà; choisis un nouveau nom pour préserver son contenu.".to_owned());
            return;
        }
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
        self.start_artifact_job(artifact, ArtifactAction::Export(requested));
    }

    fn refresh_voice_polish_destination(&mut self) {
        self.voice.polish_error = None;
        let source = PathBuf::from(self.voice.polish_input_path.trim());
        let output_directory = PathBuf::from(self.voice.polish_output_directory.trim());
        match voice_polish_candidate_paths(&source, &output_directory) {
            Ok((output, report)) => {
                self.voice.polish_output_path = output.display().to_string();
                self.voice.polish_report_path = report.display().to_string();
            }
            Err(error) => {
                self.voice.polish_output_path.clear();
                self.voice.polish_report_path.clear();
                self.voice.polish_error = Some(error);
            }
        }
        if self.shell.module_action_id == "audio.voice-polish" {
            self.scripts.plan = None;
            self.scripts.inputs.insert(
                "inputAudio".to_owned(),
                self.voice.polish_input_path.clone(),
            );
            self.scripts.inputs.insert(
                "outputAudio".to_owned(),
                self.voice.polish_output_path.clone(),
            );
            self.scripts.inputs.insert(
                "reportPath".to_owned(),
                self.voice.polish_report_path.clone(),
            );
        }
    }

    pub(super) fn voice_polish_paths_ready(&self) -> bool {
        let input = PathBuf::from(self.voice.polish_input_path.trim());
        let output = PathBuf::from(self.voice.polish_output_path.trim());
        let report = PathBuf::from(self.voice.polish_report_path.trim());
        input.is_file()
            && output.is_absolute()
            && report.is_absolute()
            && output != input
            && !output.exists()
            && !report.exists()
            && output.parent().is_some_and(Path::is_dir)
            && report.parent().is_some_and(Path::is_dir)
    }

    fn render_voice_polish_import(&mut self, ui: &mut egui::Ui) {
        let active = self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("audio.voice-polish")
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Nettoyer un enregistrement importé").strong());
            ui.small("Choisis une prise locale. La source reste intacte; Desktop propose un nouveau WAV et un rapport JSON sans remplacer de fichier existant.");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!active, egui::Button::new("Choisir un fichier audio…"))
                    .clicked()
                {
                    if let Some(path) = comparison_pick_file(
                        "Choisir un enregistrement audio",
                        "Audio",
                        &["wav", "flac", "mp3", "m4a", "aac", "ogg", "opus", "wma"],
                    ) {
                        match path.canonicalize() {
                            Ok(path) => {
                                self.voice.polish_input_path = path.display().to_string();
                                self.voice.polish_output_directory = path
                                    .parent()
                                    .unwrap_or_else(|| Path::new("."))
                                    .display()
                                    .to_string();
                                self.refresh_voice_polish_destination();
                            }
                            Err(error) => {
                                self.voice.polish_error = Some(format!(
                                    "Impossible de résoudre le fichier audio sélectionné : {error}"
                                ));
                            }
                        }
                    }
                }
                if ui
                    .add_enabled(
                        !active && !self.voice.polish_input_path.is_empty(),
                        egui::Button::new("Choisir le dossier de sortie…"),
                    )
                    .clicked()
                {
                    if let Some(directory) = rfd::FileDialog::new()
                        .set_title("Choisir le dossier du nouveau WAV et du rapport")
                        .pick_folder()
                    {
                        self.voice.polish_output_directory = directory.display().to_string();
                        self.refresh_voice_polish_destination();
                    }
                }
            });
            if self.voice.polish_input_path.is_empty() {
                ui.label("Aucun enregistrement sélectionné.");
            } else {
                ui.small(format!("Source : {}", self.voice.polish_input_path));
                ui.small(format!(
                    "Dossier de sortie : {}",
                    self.voice.polish_output_directory
                ));
                if self.voice.polish_output_path.is_empty() {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Aucun chemin de sortie libre n’est disponible.",
                    );
                } else {
                    ui.small(format!("Nouveau WAV : {}", self.voice.polish_output_path));
                    ui.small(format!("Rapport : {}", self.voice.polish_report_path));
                }
            }
            if active {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        "Nettoyage local en cours; les chemins restent verrouillés jusqu’à la fin.",
                    );
                });
            }
            if let Some(error) = &self.voice.polish_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            let destination_conflict = !active
                && !self.voice.polish_output_path.is_empty()
                && (Path::new(&self.voice.polish_output_path).exists()
                    || Path::new(&self.voice.polish_report_path).exists());
            if destination_conflict {
                ui.colored_label(crate::ui_theme::warning(ui), "Une sortie vient d’apparaître à cet emplacement. Choisis un autre dossier pour éviter tout remplacement.");
                if ui.small_button("Proposer un autre nom libre").clicked() {
                    self.refresh_voice_polish_destination();
                }
            }
            if ui
                .add_enabled(
                    !active && self.voice_polish_paths_ready(),
                    egui::Button::new("Préparer le nettoyage local"),
                )
                .clicked()
            {
                self.shell.module_action_id = "audio.voice-polish".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts.inputs.insert(
                    "inputAudio".to_owned(),
                    self.voice.polish_input_path.clone(),
                );
                self.scripts.inputs.insert(
                    "outputAudio".to_owned(),
                    self.voice.polish_output_path.clone(),
                );
                self.scripts.inputs.insert(
                    "reportPath".to_owned(),
                    self.voice.polish_report_path.clone(),
                );
                self.scripts
                    .inputs
                    .insert("voiceSource".to_owned(), "recorded".to_owned());
                self.scripts
                    .inputs
                    .insert("voicePace".to_owned(), "normal".to_owned());
                self.scripts
                    .inputs
                    .insert("hum".to_owned(), "auto".to_owned());
                self.scripts
                    .inputs
                    .insert("declip".to_owned(), "off".to_owned());
                self.scripts.plan = None;
                self.voice.polish_error = None;
            }
        });
    }

    fn render_voice_polish_result(&mut self, ui: &mut egui::Ui) {
        let Some(run) = self.scripts.run.clone().filter(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("audio.voice-polish")
        }) else {
            return;
        };
        let inputs = run.get("inputs").cloned().unwrap_or(Value::Null);
        let output = inputs
            .get("outputAudio")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let report = inputs
            .get("reportPath")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("inconnu");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Résultats du nettoyage importé").strong());
            ui.small(format!(
                "Exécution {} · {}",
                run.get("runId").and_then(Value::as_str).unwrap_or("—"),
                status
            ));
            if let Some(error) = run.get("error").and_then(Value::as_str) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if output.is_empty() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Le run ne contient pas le chemin de sortie du WAV.",
                );
            } else if let Ok(metadata) = std::fs::metadata(&output) {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("WAV nettoyé");
                    ui.label(format!("{} · {} octets", output, metadata.len()));
                    if ui.small_button("Copier le chemin").clicked() {
                        ui.ctx().copy_text(output.clone());
                    }
                    if ui.small_button("Ouvrir / écouter").clicked() {
                        self.reveal_desktop_path(Path::new(&output), false);
                    }
                });
            } else if matches!(status, "succeeded" | "completed" | "success") {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    format!(
                        "Le run est marqué réussi, mais le WAV annoncé est introuvable : {output}"
                    ),
                );
            } else {
                ui.small(format!("WAV prévu : {output}"));
            }
            if !report.is_empty() {
                if let Ok(metadata) = std::fs::metadata(&report) {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong("Rapport JSON");
                        ui.label(format!("{} · {} octets", report, metadata.len()));
                        if ui.small_button("Copier le chemin du rapport").clicked() {
                            ui.ctx().copy_text(report.clone());
                        }
                        if ui.small_button("Ouvrir le rapport").clicked() {
                            self.reveal_desktop_path(Path::new(&report), false);
                        }
                    });
                } else if matches!(status, "succeeded" | "completed" | "success") {
                    ui.colored_label(
                        crate::ui_theme::error(ui),
                        format!("Le rapport annoncé est introuvable : {report}"),
                    );
                }
            }
        });
    }

    pub(super) fn voice_module_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_voice_tts_loaded();
        ui.heading("Voix · Nettoyage et narration");
        ui.label("Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte Desktop").strong());
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    &self.shell.project_id
                }
            ));
            ui.label(format!(
                "draftId : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    &self.shell.draft_id
                }
            ));
            if ui.button("Changer le projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });
        ui.add_space(10.0);
        self.render_voice_review_center(ui);
        ui.add_space(10.0);
        self.render_voice_polish_import(ui);
        ui.add_space(10.0);
        ui.heading("Narration Edge TTS");
        ui.label("Le texte reste local jusqu’à la génération confirmée; prépare une demande, vérifie les dépendances puis lance un profil à la fois.");
        let mut purpose_changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Étape");
            purpose_changed |= ui
                .selectable_value(
                    &mut self.voice.tts_purpose,
                    "audition".to_owned(),
                    "Audition courte",
                )
                .changed();
            purpose_changed |= ui
                .selectable_value(
                    &mut self.voice.tts_purpose,
                    "narration".to_owned(),
                    "Narration complète",
                )
                .changed();
        });
        let audition_mode = self.voice.tts_purpose == "audition";
        let mut batch_mode_changed = false;
        if audition_mode {
            batch_mode_changed = ui
                .checkbox(
                    &mut self.voice.tts_batch_mode,
                    "Comparer les quatre profils en une seule audition batch",
                )
                .changed();
            if self.voice.tts_batch_mode {
                ui.small("Les quatre profils sont générés séquentiellement avec le même extrait, la même langue et la même voix. Si un profil échoue, les précédents restent disponibles et les suivants ne sont pas lancés.");
            }
        } else if self.voice.tts_batch_mode {
            self.voice.tts_batch_mode = false;
            batch_mode_changed = true;
        }
        ui.label(
            egui::RichText::new(if audition_mode {
                "Texte d’audition représentatif"
            } else {
                "Texte de narration complète"
            })
            .strong(),
        );
        if audition_mode {
            ui.small("Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix avant de préparer la narration complète.");
        } else {
            ui.small("La narration complète reste verrouillée tant qu’une audition de cette voix, langue, profil et réglages n’a pas été écoutée et validée.");
        }
        let text_changed = ui
            .add(
                egui::TextEdit::multiline(&mut self.voice.tts_text)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .hint_text(if audition_mode {
                        "Ouverture + passage chiffré à écouter…"
                    } else {
                        "Texte complet à faire lire…"
                    }),
            )
            .changed();
        let character_count = self.voice.tts_text.chars().count();
        let word_count = self.voice.tts_text.split_whitespace().count();
        let max_characters = if audition_mode { 1_500 } else { 20_000 };
        ui.small(format!("{character_count} / {max_characters} caractères · {word_count} mots · le texte est conservé dans la demande Desktop locale."));
        let mut controls_changed = false;
        let mut profile_changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Langue");
            egui::ComboBox::from_id_salt("voice-tts-language")
                .selected_text(self.voice.tts_language.clone())
                .show_ui(ui, |ui| {
                    for value in ["auto", "fr", "en", "es", "it", "de", "pt"] {
                        controls_changed |= ui
                            .selectable_value(&mut self.voice.tts_language, value.to_owned(), value)
                            .changed();
                    }
                });
            ui.label("Voix");
            let show_henri = matches!(self.voice.tts_language.as_str(), "auto" | "fr");
            egui::ComboBox::from_id_salt("voice-tts-voice")
                .selected_text(self.voice.tts_voice.clone())
                .show_ui(ui, |ui| {
                    for (value, label) in [
                        ("male", "Masculine"),
                        ("female", "Féminine"),
                        ("henri", "Henri · français"),
                    ]
                    .into_iter()
                    .filter(|(value, _)| *value != "henri" || show_henri)
                    {
                        controls_changed |= ui
                            .selectable_value(&mut self.voice.tts_voice, value.to_owned(), label)
                            .changed();
                    }
                });
            if !self.voice.tts_batch_mode {
                ui.label("Profil");
                egui::ComboBox::from_id_salt("voice-tts-profile")
                    .selected_text(self.voice.tts_profile.clone())
                    .show_ui(ui, |ui| {
                        for (value, label) in [
                            ("natural", "Naturelle"),
                            ("warm", "Chaleureuse"),
                            ("clear", "Claire"),
                            ("dynamic", "Dynamique"),
                        ] {
                            profile_changed |= ui
                                .selectable_value(
                                    &mut self.voice.tts_profile,
                                    value.to_owned(),
                                    label,
                                )
                                .changed();
                        }
                    });
            }
        });
        if profile_changed {
            self.voice.tts_settings = voice_tts_profile_settings(&self.voice.tts_profile);
        }
        controls_changed |= profile_changed;
        if !matches!(self.voice.tts_language.as_str(), "auto" | "fr")
            && self.voice.tts_voice == "henri"
        {
            self.voice.tts_voice = VOICE_TTS_DEFAULT_VOICE.to_owned();
            controls_changed = true;
        }
        if self.voice.tts_voice == "henri" && self.voice.tts_language == "auto" {
            ui.small("Henri n’est disponible que si la détection confirme le français.");
        }
        ui.label(
            egui::RichText::new(if self.voice.tts_batch_mode {
                "Réglages par profil"
            } else {
                "Réglages vocaux"
            })
            .strong(),
        );
        let setting_controls = [
            ("rate", "Cadence", -30, 30, "%"),
            ("pitch", "Tonalité", -40, 40, "Hz"),
            ("volume", "Volume", -20, 20, "%"),
            ("bass", "Graves", -6, 6, "dB"),
            ("presence", "Présence", -6, 6, "dB"),
            ("brilliance", "Brillance", -6, 6, "dB"),
        ];
        if self.voice.tts_batch_mode {
            for (profile, label) in [
                ("natural", "Naturelle"),
                ("warm", "Chaleureuse"),
                ("clear", "Claire"),
                ("dynamic", "Dynamique"),
            ] {
                egui::CollapsingHeader::new(format!("{label} · {profile}"))
                    .default_open(profile == "natural")
                    .show(ui, |ui| {
                        let settings = self
                            .voice
                            .tts_batch_settings
                            .entry(profile.to_owned())
                            .or_insert_with(|| voice_tts_profile_settings(profile));
                        for (key, setting_label, min, max, unit) in setting_controls {
                            let value = settings.entry(key.to_owned()).or_default();
                            ui.horizontal(|ui| {
                                ui.label(format!("{setting_label} · {value} {unit}"));
                                controls_changed |= ui
                                    .add(egui::DragValue::new(value).range(min..=max).speed(1))
                                    .changed();
                            });
                        }
                    });
            }
        } else {
            for (key, label, min, max, unit) in setting_controls {
                let value = self.voice.tts_settings.entry(key.to_owned()).or_default();
                ui.horizontal(|ui| {
                    ui.label(format!("{label} · {value} {unit}"));
                    controls_changed |= ui
                        .add(egui::DragValue::new(value).range(min..=max).speed(1))
                        .changed();
                });
            }
        }
        if controls_changed {
            self.voice.tts_approved_signature = None;
            self.voice.tts_approved_audition_request_id = None;
        }
        if batch_mode_changed || text_changed || controls_changed || purpose_changed {
            self.voice.tts_request_stale = true;
            self.voice.tts_preflight = None;
            self.scripts.plan = None;
            self.voice.tts_notice = Some(
                "Les réglages ont changé. Crée une nouvelle demande avant le prochain précontrôle."
                    .to_owned(),
            );
        }
        let voice_run_active = self.scripts.run.as_ref().is_some_and(|run| {
            matches!(
                run.get("scriptId").and_then(Value::as_str),
                Some(
                    "audio.tts-preflight"
                        | "audio.tts-generate"
                        | "audio.capcut-sync-preflight"
                        | "audio.capcut-sync-apply"
                )
            ) && run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        });
        let can_prepare = !self.shell.project_id.is_empty()
            && character_count > 0
            && character_count <= max_characters
            && !voice_run_active;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    can_prepare,
                    egui::Button::new(if audition_mode {
                        "Préparer l’audition et le précontrôle"
                    } else {
                        "Préparer la narration et le précontrôle"
                    }),
                )
                .clicked()
            {
                self.prepare_voice_tts_request();
            }
            let ready = self.voice_tts_generation_allowed();
            if ui
                .add_enabled(
                    ready,
                    egui::Button::new("Passer à la génération Edge TTS >"),
                )
                .clicked()
            {
                self.prepare_voice_tts_generation();
            }
        });
        if let Some(preflight) = &self.voice.tts_preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Précontrôle Edge TTS prêt").strong());
                ui.label(format!(
                    "Moteur {} · voix {} · {}",
                    preflight
                        .get("engine")
                        .and_then(Value::as_str)
                        .unwrap_or("Edge TTS"),
                    preflight
                        .get("voiceId")
                        .and_then(Value::as_str)
                        .unwrap_or("—"),
                    if preflight.get("format").and_then(Value::as_str)
                        == Some("track-content-voice-tts-batch-preflight-v1")
                    {
                        "4 profils · natural / warm / clear / dynamic"
                    } else {
                        preflight
                            .get("profile")
                            .and_then(Value::as_str)
                            .unwrap_or("profil inconnu")
                    }
                ));
                ui.label(format!(
                    "Étape : {}",
                    if preflight.get("purpose").and_then(Value::as_str) == Some("narration") {
                        "narration complète"
                    } else {
                        "audition"
                    }
                ));
                ui.label(format!(
                    "Espace estimé : {} Mio requis · {} Mio disponibles",
                    preflight
                        .pointer("/disk/requiredFreeMiB")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                    preflight
                        .pointer("/disk/availableMiB")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
            });
        }
        if let Some(error) = &self.voice.tts_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.voice.tts_notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if self.voice.tts_request_stale && !self.voice.tts_request_id.is_empty() {
            ui.colored_label(crate::ui_theme::warning(ui), "La demande chargée ne correspond plus aux champs visibles. Génération désactivée jusqu’à sa recréation et un nouveau précontrôle.");
        }
        if self.voice.tts_purpose == "narration" {
            if self.voice.tts_approved_signature.is_none() {
                ui.colored_label(crate::ui_theme::warning(ui), "L’audition doit être générée, écoutée et validée avant de créer une narration complète.");
            } else if self.voice.tts_preflight.is_some() && !self.voice_tts_generation_allowed() {
                ui.colored_label(crate::ui_theme::warning(ui), "Le contrôle détecte une autre voix ou langue effective que l’audition validée. Prépare et valide une nouvelle audition pour cette narration.");
            }
        }
        ui.add_space(10.0);
        self.render_module_action_shortcuts(ui, "voice");
        self.render_voice_polish_result(ui);
        if let Some(audition) = self.voice.tts_audition_result.clone() {
            let audition_id = audition
                .get("requestId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let audio = self
                .voice
                .tts_artifacts
                .iter()
                .find(|artifact| {
                    artifact.kind == "audio"
                        && artifact.metadata.get("requestId").and_then(Value::as_str)
                            == Some(audition_id.as_str())
                })
                .cloned();
            let signature = voice_tts_signature(&self.shell.project_id, &audition);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new("Audition à écouter avant la narration complète").strong(),
                );
                ui.label(format!(
                    "{} · {} s · {} repères mot à mot",
                    audition
                        .get("voiceLabel")
                        .and_then(Value::as_str)
                        .unwrap_or("Edge TTS"),
                    audition
                        .get("durationSeconds")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                    audition
                        .pointer("/wordTimingAudit/cueCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if let Some(audio) = &audio {
                    if ui
                        .button("Ouvrir l’audition avec le lecteur associé")
                        .clicked()
                    {
                        self.reveal_desktop_path(
                            PathBuf::from(&audio.storage_ref).as_path(),
                            false,
                        );
                        self.voice.tts_audition_opened_request_id = Some(audition_id.clone());
                    }
                } else {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Le MP3 de cette audition n’est pas disponible dans les résultats Desktop.",
                    );
                }
                if self.voice.tts_audition_opened_request_id.as_deref()
                    == Some(audition_id.as_str())
                {
                    ui.small("Écoute l’extrait dans le lecteur audio, puis confirme seulement si la voix et la diction conviennent.");
                    if ui
                        .button("J’ai écouté et je valide cette audition")
                        .clicked()
                    {
                        self.approve_voice_tts_audition(&audition);
                    }
                }
                if signature.is_some() && self.voice.tts_approved_signature == signature {
                    ui.colored_label(
                        crate::ui_theme::success(ui),
                        "Audition écoutée et validée pour cette voix et ces réglages.",
                    );
                }
            });
        }
        let audition_candidates = self.voice_audition_candidates();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Historique et comparaison simultanée").strong());
            ui.small("Sélectionne de deux à quatre auditions Edge TTS déjà enregistrées dans ce projet. Le comparatif reprend leurs fichiers vérifiés et ne lance aucune nouvelle synthèse.");
            if audition_candidates.is_empty() {
                ui.label("Aucune audition enregistrée n’est disponible pour ce projet.");
            }
            let mut selection_changes = Vec::new();
            for (result, artifact) in &audition_candidates {
                let request_id = result
                    .get("requestId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let was_selected = self.voice.comparison_selection.contains(&request_id);
                let mut selected = was_selected;
                ui.push_id(request_id.clone(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut selected, "Comparer");
                        ui.strong(
                            result
                                .get("voiceLabel")
                                .and_then(Value::as_str)
                                .unwrap_or("Edge TTS"),
                        );
                        ui.label(format!(
                            "{} · {} · {} s",
                            result
                                .get("profile")
                                .and_then(Value::as_str)
                                .unwrap_or("profil inconnu"),
                            result
                                .get("language")
                                .and_then(Value::as_str)
                                .unwrap_or("langue inconnue"),
                            result
                                .get("durationSeconds")
                                .and_then(Value::as_f64)
                                .unwrap_or(0.0)
                        ));
                        if ui.small_button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(artifact.storage_ref.clone());
                        }
                        if ui.small_button("Ouvrir seul").clicked() {
                            self.reveal_desktop_path(
                                PathBuf::from(&artifact.storage_ref).as_path(),
                                false,
                            );
                            self.voice.tts_audition_opened_request_id = Some(request_id.clone());
                        }
                    });
                    if self.voice.tts_audition_opened_request_id.as_deref()
                        == Some(request_id.as_str())
                        && ui
                            .button("J’ai écouté ce profil et je le valide pour la narration")
                            .clicked()
                    {
                        self.approve_voice_tts_audition(result);
                    }
                });
                if selected != was_selected {
                    selection_changes.push((request_id, selected));
                }
            }
            for (request_id, selected) in selection_changes {
                if selected {
                    if self.voice.comparison_selection.len() < 4 {
                        self.voice.comparison_selection.insert(request_id);
                    } else {
                        self.voice.comparison_error = Some(
                            "Le comparatif simultané accepte au maximum quatre auditions."
                                .to_owned(),
                        );
                    }
                } else {
                    self.voice.comparison_selection.remove(&request_id);
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} audition(s) sélectionnée(s)",
                    self.voice.comparison_selection.len()
                ));
                if ui
                    .add_enabled(
                        (2..=4).contains(&self.voice.comparison_selection.len())
                            && !self.voice.comparison_loading,
                        egui::Button::new("Préparer le comparatif"),
                    )
                    .clicked()
                {
                    self.start_voice_comparison();
                }
                if self.voice.comparison_loading {
                    ui.spinner();
                    ui.label("Vérification SHA-256 et préparation séquentielle des lecteurs…");
                }
                if ui
                    .add_enabled(
                        self.voice.comparison_players.len() >= 2,
                        egui::Button::new("Tout écouter en même temps"),
                    )
                    .clicked()
                {
                    self.play_voice_comparison();
                }
                if ui
                    .add_enabled(
                        !self.voice.comparison_players.is_empty(),
                        egui::Button::new("Arrêter tout"),
                    )
                    .clicked()
                {
                    self.stop_voice_comparison();
                }
                if ui
                    .add_enabled(
                        !self.voice.comparison_players.is_empty(),
                        egui::Button::new("Fermer les lecteurs"),
                    )
                    .clicked()
                {
                    self.close_voice_comparison();
                }
            });
            let mut volume_errors = Vec::new();
            for candidate in &mut self.voice.comparison_players {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&candidate.label);
                    ui.small(format!(
                        "#{}",
                        candidate.request_id.chars().take(8).collect::<String>()
                    ));
                    let mut volume = candidate.player.volume_percent();
                    if ui
                        .add(egui::Slider::new(&mut volume, 0..=100).text("Volume"))
                        .changed()
                    {
                        if let Err(error) = candidate.player.set_volume_percent(volume) {
                            volume_errors.push(error);
                        }
                    }
                    let duration = candidate.player.duration_ms();
                    if duration > 0 {
                        let position = candidate.player.position_ms();
                        ui.add(
                            egui::ProgressBar::new(position as f32 / duration as f32)
                                .text(format!("{} / {} s", position / 1_000, duration / 1_000)),
                        );
                    }
                });
            }
            if !volume_errors.is_empty() {
                self.voice.comparison_error = Some(volume_errors.join(" · "));
            }
            if let Some(error) = &self.voice.comparison_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        });
        if let Some(result) = &self.voice.tts_result {
            let mut serialized = serde_json::to_string_pretty(result).unwrap_or_default();
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Dernière narration enregistrée").strong());
                ui.label(format!(
                    "{} · {} s · {} repères mot à mot",
                    result
                        .get("voiceLabel")
                        .and_then(Value::as_str)
                        .unwrap_or("Edge TTS"),
                    result
                        .get("durationSeconds")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                    result
                        .pointer("/wordTimingAudit/cueCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if ui.button("Copier le rapport JSON").clicked() {
                    ui.ctx().copy_text(serialized.clone());
                }
                egui::CollapsingHeader::new("Rapport complet").show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut serialized)
                            .interactive(false)
                            .code_editor()
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    );
                });
            });
        }
        if let Some(result) = self
            .voice
            .tts_result
            .clone()
            .filter(|result| result.get("purpose").and_then(Value::as_str) == Some("narration"))
        {
            let request_id = result
                .get("requestId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let audio = self
                .voice
                .tts_artifacts
                .iter()
                .find(|artifact| {
                    artifact.kind == "audio"
                        && artifact.metadata.get("requestId").and_then(Value::as_str)
                            == Some(request_id)
                })
                .cloned();
            let report = self
                .voice
                .tts_artifacts
                .iter()
                .find(|artifact| {
                    artifact.kind == "report"
                        && artifact.metadata.get("requestId").and_then(Value::as_str)
                            == Some(request_id)
                })
                .cloned();
            let project = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id);
            let link_ready = project.is_some_and(|project| {
                !project.title.trim().is_empty()
                    && project
                        .draft_id
                        .as_deref()
                        .is_some_and(|draft_id| !draft_id.is_empty())
                    && project.title.trim() == project.title
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            });
            let mut prepare_sync = false;
            let mut offset_changed = false;
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Synchroniser dans le brouillon CapCut lié").strong());
                if let Some(project) = project {
                    ui.label(format!(
                        "{} · projectId {} · draftId {} · révision {}",
                        project.title,
                        project.project_id,
                        project.draft_id.as_deref().unwrap_or("aucune liaison"),
                        project.current_revision
                    ));
                }
                ui.small("Le précontrôle vérifie le brouillon exact. Après validation, l’application ajoute deux nouvelles pistes au brouillon actuellement lié et sauvegarde les miroirs avant l’écriture.");
                ui.horizontal(|ui| {
                    ui.label("Décalage de la voix");
                    offset_changed = ui
                        .add_enabled(
                            !voice_run_active,
                            egui::DragValue::new(&mut self.voice.sync_offset_seconds)
                                .range(0.0..=86_400.0)
                                .speed(0.1)
                                .suffix(" s"),
                        )
                        .changed();
                    ui.label("Repères texte et piste audio suivent le même décalage.");
                });
                match (&audio, &report) {
                    (Some(audio), Some(report)) => {
                        ui.small(format!(
                            "MP3 : {} · Rapport Edge TTS : {} · requestId {}",
                            audio.name, report.name, request_id
                        ));
                        prepare_sync = ui
                            .add_enabled(
                                link_ready && !voice_run_active,
                                egui::Button::new(
                                    "Préparer le précontrôle de synchronisation CapCut",
                                ),
                            )
                            .clicked();
                    }
                    _ => {
                        ui.colored_label(crate::ui_theme::warning(ui), "Le MP3 ou le rapport de cette narration n’est pas disponible dans les résultats Desktop.");
                    }
                }
                if !link_ready {
                    ui.colored_label(crate::ui_theme::warning(ui), "Une liaison projectId/draftId avec titres strictement identiques est requise.");
                }
                if let Some(preflight) = &self.voice.sync_preflight {
                    ui.small(format!(
                        "Précontrôle prêt · brouillon {} · décalage {} s · empreinte {}",
                        preflight
                            .get("draftId")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        preflight
                            .get("offsetSeconds")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0),
                        preflight
                            .get("fingerprint")
                            .and_then(Value::as_str)
                            .unwrap_or("—")
                    ));
                    ui.small("L’étape d’application exige un plan à jour puis une confirmation explicite dans Track Content Desktop.");
                }
            });
            if offset_changed {
                self.voice.sync_preflight = None;
                self.voice.sync_request_path = None;
                self.voice.sync_request_sha256.clear();
                if self
                    .shell
                    .module_action_id
                    .starts_with("audio.capcut-sync-")
                {
                    self.shell.module_action_id.clear();
                    self.scripts.selected_id.clear();
                    self.scripts.inputs.clear();
                    self.scripts.plan = None;
                }
                self.voice.tts_notice = Some(
                    "Le décalage a changé. Prépare une nouvelle demande et relance le précontrôle."
                        .to_owned(),
                );
            }
            if prepare_sync {
                if let (Some(audio), Some(report)) = (audio.as_ref(), report.as_ref()) {
                    self.prepare_voice_sync_request(audio, report);
                }
            }
        }
        if !self.voice.tts_artifacts.is_empty() {
            ui.heading("Résultats accessibles depuis Desktop");
            let current_request_id = self
                .voice
                .tts_result
                .as_ref()
                .and_then(|result| result.get("requestId"))
                .and_then(Value::as_str);
            let shown_artifacts: Vec<ArtifactRecord> = self
                .voice
                .tts_artifacts
                .iter()
                .filter(|artifact| {
                    artifact
                        .metadata
                        .get("requestId")
                        .and_then(Value::as_str)
                        .is_none_or(|id| current_request_id == Some(id))
                })
                .cloned()
                .collect();
            for artifact in &shown_artifacts {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{} · {} · {} octets",
                        artifact.name,
                        artifact.kind,
                        artifact
                            .metadata
                            .get("sizeBytes")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    if ui.small_button("Copier le chemin").clicked() {
                        ui.ctx().copy_text(artifact.storage_ref.clone());
                    }
                    if ui
                        .small_button("Ouvrir avec l’application associée")
                        .clicked()
                    {
                        self.reveal_desktop_path(
                            PathBuf::from(&artifact.storage_ref).as_path(),
                            false,
                        );
                    }
                });
            }
            let selected_audio = shown_artifacts
                .iter()
                .find(|artifact| artifact.kind == "audio")
                .cloned();
            let selected_subtitle = shown_artifacts
                .iter()
                .find(|artifact| artifact.kind == "subtitle")
                .cloned();
            let mut copy_audio = false;
            let mut copy_subtitle = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Enregistrer une copie sous");
                ui.add(
                    egui::TextEdit::singleline(&mut self.voice.tts_export_path)
                        .desired_width(340.0)
                        .hint_text("C:\\...\\narration.mp3"),
                );
                copy_audio = ui
                    .add_enabled(selected_audio.is_some(), egui::Button::new("Copier le MP3"))
                    .clicked();
                copy_subtitle = ui
                    .add_enabled(
                        selected_subtitle.is_some(),
                        egui::Button::new("Copier le SRT"),
                    )
                    .clicked();
            });
            if copy_audio {
                if let Some(artifact) = selected_audio {
                    self.save_voice_tts_copy(&artifact);
                }
            }
            if copy_subtitle {
                if let Some(artifact) = selected_subtitle {
                    self.save_voice_tts_copy(&artifact);
                }
            }
        }
    }
}
