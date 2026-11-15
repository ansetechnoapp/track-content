//! Shared Edge TTS state and project-scoped I/O for Montage vidéo.

use super::{
    Database, Digest, OpenOptions, Path, PathBuf, Read, Receiver, Sha256, TrackContentApp,
    TryRecvError, VOICE_TTS_DEFAULT_VOICE, Value, Write, egui, is_uuid_v4_identifier, json,
    local_voice_tts_settings, mpsc, saved_voice_auditions, voice_tts_default_settings,
    voice_tts_preflight_request_id, voice_tts_signature,
};

/// Background requests used by the TTS controls in Montage vidéo.
#[derive(Default)]
pub(super) struct VoiceTtsIoState {
    next_generation: u64,
    latest_generation: std::collections::HashMap<VoiceTtsIoKind, u64>,
    tasks: Vec<VoiceTtsIoTask>,
    pending_project_id: Option<String>,
    failed_project_id: Option<String>,
    drafts: std::collections::HashMap<String, VoiceTtsDraft>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VoiceTtsIoKind {
    LoadTts,
    SaveTtsRequest,
}

struct VoiceTtsIoTask {
    generation: u64,
    project_id: String,
    draft_id: String,
    expected_revision: i64,
    kind: VoiceTtsIoKind,
    request_fingerprint: Option<String>,
    receiver: Receiver<Result<VoiceTtsIoResult, String>>,
}

enum VoiceTtsIoResult {
    LoadedTts(VoiceTtsLoaded),
    TtsRequestSaved {
        path: PathBuf,
        request_id: String,
        request_sha256: String,
        request_fingerprint: String,
    },
}

struct VoiceTtsLoaded {
    auditions: Vec<Value>,
    request: Option<VoiceTtsRequest>,
}

struct VoiceTtsRequest {
    path: PathBuf,
    request_id: String,
    sha256: String,
    text: String,
    purpose: String,
    language: String,
    voice: String,
    profile: String,
    settings: std::collections::BTreeMap<String, i32>,
}

#[derive(Clone, serde::Serialize)]
struct VoiceTtsDraft {
    text: String,
    purpose: String,
    language: String,
    voice: String,
    profile: String,
    settings: std::collections::BTreeMap<String, i32>,
}

fn write_voice_request_file(path: &Path, bytes: &[u8], label: &str) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("Impossible d’écrire {label} : {error}"))?;
    if let Err(error) = Write::write_all(&mut file, bytes).and_then(|()| file.sync_all()) {
        drop(file);
        return match std::fs::remove_file(path) {
            Ok(()) => Err(format!("Écriture de {label} incomplète : {error}")),
            Err(cleanup) => Err(format!(
                "Écriture de {label} incomplète : {error}; le fichier partiel n’a pas pu être supprimé : {cleanup}"
            )),
        };
    }
    Ok(())
}

fn load_voice_tts(project_id: &str) -> Result<VoiceTtsLoaded, String> {
    let database = Database::open()?;
    let operations = database.list_operations(project_id)?;
    let auditions = saved_voice_auditions(&operations);

    let operation = operations.iter().find(|operation| {
        operation.tool_id == "voice"
            && matches!(
                operation.settings.get("scriptId").and_then(Value::as_str),
                Some("audio.tts-preflight" | "audio.tts-generate")
            )
    });
    let request = if let Some(operation) = operation {
        if let Some(request_path) = operation
            .inputs
            .get("requestPath")
            .and_then(Value::as_str)
            .map(PathBuf::from)
        {
            let local_app_data = crate::desktop_data::local_root_os()
                .map(PathBuf::from)
                .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la dernière demande vocale ne peut pas être relue.".to_owned())?;
            let input_root = local_app_data
                .join("TrackContent")
                .join("Desktop")
                .join("agent-inputs");
            let canonical_root = input_root
                .canonicalize()
                .map_err(|error| format!("Demandes vocales Desktop inaccessibles : {error}"))?;
            let request_info = std::fs::symlink_metadata(&request_path).map_err(|error| {
                format!("Métadonnées de la demande vocale indisponibles : {error}")
            })?;
            if request_info.file_type().is_symlink() || !request_info.is_file() {
                return Err("La dernière demande vocale doit être un fichier ordinaire, sans lien symbolique.".to_owned());
            }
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
            let mut reader = std::fs::File::open(&canonical_request)
                .map_err(|error| format!("Ouverture de la demande vocale impossible : {error}"))?
                .take(512 * 1024 + 1);
            let mut bytes = Vec::with_capacity(info.len().min(512 * 1024) as usize);
            reader
                .read_to_end(&mut bytes)
                .map_err(|error| format!("Lecture de la demande vocale impossible : {error}"))?;
            if bytes.len() > 512 * 1024 {
                return Err("La dernière demande vocale dépasse la limite de 512 Kio.".to_owned());
            }
            let request: Value = serde_json::from_slice(&bytes)
                .map_err(|error| format!("La dernière demande vocale est illisible : {error}"))?;
            let schema_version = request.get("schema_version").and_then(Value::as_u64);
            if matches!(schema_version, Some(1 | 2))
                && request.get("project_id").and_then(Value::as_str) == Some(project_id)
            {
                let text = request
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if text.chars().count() > 20_000 {
                    return Err(
                        "Le texte de la dernière demande dépasse la limite vocale.".to_owned()
                    );
                }
                let profile_entry = if schema_version == Some(2) {
                    request
                        .get("profiles")
                        .and_then(Value::as_array)
                        .and_then(|profiles| profiles.first())
                } else {
                    None
                };
                let profile = profile_entry
                    .and_then(|entry| entry.get("profile"))
                    .or_else(|| request.get("profile"))
                    .and_then(Value::as_str)
                    .unwrap_or("natural")
                    .to_owned();
                let mut settings = voice_tts_default_settings();
                let settings_value = profile_entry
                    .and_then(|entry| entry.get("settings"))
                    .or_else(|| request.get("settings"));
                if let Some(value) = settings_value.and_then(local_voice_tts_settings) {
                    settings = value;
                }
                let request_id = request
                    .get(if schema_version == Some(2) {
                        "batch_id"
                    } else {
                        "request_id"
                    })
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                Some(VoiceTtsRequest {
                    path: canonical_request,
                    request_id,
                    sha256: format!("{:x}", sha2::Sha256::digest(&bytes)),
                    text: text.to_owned(),
                    purpose: request
                        .get("purpose")
                        .and_then(Value::as_str)
                        .unwrap_or("audition")
                        .to_owned(),
                    language: request
                        .get("language")
                        .and_then(Value::as_str)
                        .unwrap_or("auto")
                        .to_owned(),
                    voice: request
                        .get("voice")
                        .and_then(Value::as_str)
                        .unwrap_or(VOICE_TTS_DEFAULT_VOICE)
                        .to_owned(),
                    profile,
                    settings,
                })
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    Ok(VoiceTtsLoaded { auditions, request })
}

impl TrackContentApp {
    fn start_voice_io<F>(
        &mut self,
        kind: VoiceTtsIoKind,
        project_id: String,
        draft_id: String,
        expected_revision: i64,
        request_fingerprint: Option<String>,
        work: F,
    ) where
        F: FnOnce() -> Result<VoiceTtsIoResult, String> + Send + 'static,
    {
        self.voice.io.next_generation = self.voice.io.next_generation.wrapping_add(1).max(1);
        let generation = self.voice.io.next_generation;
        self.voice.io.latest_generation.insert(kind, generation);
        let (sender, receiver) = mpsc::channel();
        let task = VoiceTtsIoTask {
            generation,
            project_id,
            draft_id,
            expected_revision,
            kind,
            request_fingerprint,
            receiver,
        };
        match std::thread::Builder::new()
            .name(format!("voice-tts-io-{generation}"))
            .spawn(move || {
                let _ = sender.send(work());
            }) {
            Ok(_) => self.voice.io.tasks.push(task),
            Err(error) => {
                if kind == VoiceTtsIoKind::LoadTts {
                    self.voice.io.pending_project_id = None;
                    self.voice.io.failed_project_id = Some(self.shell.project_id.clone());
                }
                self.set_voice_io_error(format!(
                    "Impossible de démarrer le traitement TTS en arrière-plan : {error}"
                ));
            }
        }
    }

    fn set_voice_io_error(&mut self, error: String) {
        self.voice.tts_error = Some(error);
    }

    pub(super) fn poll_voice_io(&mut self, ctx: &egui::Context) {
        let tasks = std::mem::take(&mut self.voice.io.tasks);
        let mut pending = Vec::new();
        let mut completed = Vec::new();
        for task in tasks {
            match task.receiver.try_recv() {
                Ok(result) => completed.push((task, result)),
                Err(TryRecvError::Empty) => pending.push(task),
                Err(TryRecvError::Disconnected) => completed.push((
                    task,
                    Err("Le traitement TTS s’est arrêté sans résultat.".to_owned()),
                )),
            }
        }
        self.voice.io.tasks = pending;
        if !self.voice.io.tasks.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        for (task, result) in completed {
            let latest = self.voice.io.latest_generation.get(&task.kind).copied();
            let active = self.current_voice_context()
                == (
                    task.project_id.clone(),
                    task.draft_id.clone(),
                    task.expected_revision,
                );
            if latest != Some(task.generation) || !active {
                if task.kind == VoiceTtsIoKind::LoadTts
                    && self.voice.io.pending_project_id.as_deref() == Some(&task.project_id)
                {
                    self.voice.io.pending_project_id = None;
                }
                continue;
            }
            match result {
                Err(error) => {
                    if task.kind == VoiceTtsIoKind::LoadTts {
                        self.voice.io.pending_project_id = None;
                        self.voice.io.failed_project_id = Some(task.project_id);
                    }
                    self.set_voice_io_error(error);
                }
                Ok(VoiceTtsIoResult::LoadedTts(loaded)) => {
                    self.voice.io.pending_project_id = None;
                    self.voice.io.failed_project_id = None;
                    let editor_changed_while_loading =
                        task.request_fingerprint.as_deref().is_some_and(|initial| {
                            self.current_voice_tts_fingerprint().as_deref() != Some(initial)
                        });
                    self.apply_voice_tts_load(
                        task.project_id,
                        loaded,
                        editor_changed_while_loading,
                    );
                }
                Ok(VoiceTtsIoResult::TtsRequestSaved {
                    path,
                    request_id,
                    request_sha256,
                    request_fingerprint,
                }) => {
                    let editor_unchanged = self
                        .current_voice_tts_fingerprint()
                        .is_some_and(|fingerprint| fingerprint == request_fingerprint);
                    self.voice.tts_request_path = Some(path.clone());
                    self.voice.tts_request_id = request_id;
                    self.voice.tts_request_sha256 = request_sha256.clone();
                    self.voice.tts_request_stale = !editor_unchanged;
                    self.voice.tts_preflight = None;
                    self.shell.module_action_id = "audio.tts-preflight".to_owned();
                    self.scripts.selected_id = self.shell.module_action_id.clone();
                    self.scripts.inputs.clear();
                    self.scripts
                        .inputs
                        .insert("requestPath".to_owned(), path.display().to_string());
                    self.scripts
                        .inputs
                        .insert("requestSha256".to_owned(), request_sha256);
                    self.scripts.plan = None;
                    self.voice.tts_error = None;
                }
            }
        }
    }

    fn current_voice_context(&self) -> (String, String, i64) {
        if let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        {
            return (
                self.shell.project_id.clone(),
                project.draft_id.clone().unwrap_or_default(),
                project.current_revision,
            );
        }
        if let Some(project) = self
            .project_catalog
            .registry_projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        {
            return (
                self.shell.project_id.clone(),
                project.draft_id.clone().unwrap_or_default(),
                0,
            );
        }
        (
            self.shell.project_id.clone(),
            self.shell.draft_id.clone(),
            0,
        )
    }

    fn current_voice_tts_draft(&self) -> VoiceTtsDraft {
        VoiceTtsDraft {
            text: self.voice.tts_text.clone(),
            purpose: self.voice.tts_purpose.clone(),
            language: self.voice.tts_language.clone(),
            voice: self.voice.tts_voice.clone(),
            profile: self.voice.tts_profile.clone(),
            settings: self.voice.tts_settings.clone(),
        }
    }

    fn current_voice_tts_fingerprint(&self) -> Option<String> {
        serde_json::to_vec(&self.current_voice_tts_draft())
            .ok()
            .map(|bytes| format!("{:x}", Sha256::digest(bytes)))
    }

    fn apply_voice_tts_draft(&mut self, draft: VoiceTtsDraft) {
        self.voice.tts_text = draft.text;
        self.voice.tts_purpose = draft.purpose;
        self.voice.tts_language = draft.language;
        self.voice.tts_voice = draft.voice;
        self.voice.tts_profile = draft.profile;
        self.voice.tts_settings = draft.settings;
    }

    fn apply_voice_tts_load(
        &mut self,
        project_id: String,
        loaded: VoiceTtsLoaded,
        preserve_editor: bool,
    ) {
        self.voice.tts_loaded_project_id = project_id.clone();

        self.voice.tts_audition_history = loaded.auditions;

        self.voice.tts_approved_audition_request_id = None;

        self.voice.tts_approved_signature = None;
        self.voice.tts_preflight = None;
        self.voice.tts_error = None;

        let saved_request = loaded.request;
        self.voice.tts_request_path = saved_request.as_ref().map(|request| request.path.clone());
        self.voice.tts_request_id = saved_request
            .as_ref()
            .map(|request| request.request_id.clone())
            .unwrap_or_default();
        self.voice.tts_request_sha256 = saved_request
            .as_ref()
            .map(|request| request.sha256.clone())
            .unwrap_or_default();
        self.voice.tts_request_stale = false;
        if preserve_editor {
            let draft = self.current_voice_tts_draft();
            self.voice.io.drafts.insert(project_id.clone(), draft);
            self.voice.tts_request_stale = saved_request.is_some();
        } else if let Some(draft) = self.voice.io.drafts.get(&project_id).cloned() {
            self.apply_voice_tts_draft(draft);
            self.voice.tts_request_stale = saved_request.is_some();
        } else if let Some(request) = saved_request {
            self.voice.tts_text = request.text;
            self.voice.tts_purpose = request.purpose;
            self.voice.tts_language = request.language;
            self.voice.tts_voice = request.voice;
            self.voice.tts_profile = request.profile;
            self.voice.tts_settings = request.settings;
            self.shell.module_action_id = "audio.tts-preflight".to_owned();
            self.scripts.selected_id = self.shell.module_action_id.clone();
            self.scripts.inputs.clear();
            if let Some(request_path) = self.voice.tts_request_path.as_ref() {
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path.display().to_string());
            }
            self.scripts.inputs.insert(
                "requestSha256".to_owned(),
                self.voice.tts_request_sha256.clone(),
            );
        } else {
            self.apply_voice_tts_draft(VoiceTtsDraft {
                text: String::new(),
                purpose: "audition".to_owned(),
                language: "auto".to_owned(),
                voice: VOICE_TTS_DEFAULT_VOICE.to_owned(),
                profile: "natural".to_owned(),
                settings: voice_tts_default_settings(),
            });
            self.shell.module_action_id.clear();
            self.scripts.selected_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
    }

    pub(super) fn ensure_voice_tts_loaded(&mut self) -> Result<bool, String> {
        if self.voice.tts_loaded_project_id == self.shell.project_id {
            return Ok(true);
        }
        if self.voice.io.pending_project_id.as_deref() == Some(&self.shell.project_id) {
            return Ok(false);
        }
        if self.voice.io.failed_project_id.as_deref() == Some(&self.shell.project_id) {
            return Err(self.voice.tts_error.clone().unwrap_or_else(|| {
                "Le chargement de l’historique TTS a échoué. Réessaie depuis la génération TTS du Studio de montage.".to_owned()
            }));
        }
        if !self.voice.tts_loaded_project_id.is_empty() {
            self.voice.io.drafts.insert(
                self.voice.tts_loaded_project_id.clone(),
                self.current_voice_tts_draft(),
            );
        }
        let (project_id, draft_id, revision) = self.current_voice_context();
        self.voice.io.pending_project_id = Some(project_id.clone());
        let worker_project_id = project_id.clone();
        let initial_editor_fingerprint = self.current_voice_tts_fingerprint();
        self.start_voice_io(
            VoiceTtsIoKind::LoadTts,
            project_id,
            draft_id,
            revision,
            initial_editor_fingerprint,
            move || {
                if worker_project_id.is_empty() {
                    return Ok(VoiceTtsIoResult::LoadedTts(VoiceTtsLoaded {
                        auditions: Vec::new(),
                        request: None,
                    }));
                }
                load_voice_tts(&worker_project_id).map(VoiceTtsIoResult::LoadedTts)
            },
        );
        if self.voice.io.failed_project_id.as_deref() == Some(&self.shell.project_id) {
            Err(self.voice.tts_error.clone().unwrap_or_else(|| {
                "Le chargement de l’historique TTS n’a pas pu démarrer.".to_owned()
            }))
        } else {
            Ok(self.voice.tts_loaded_project_id == self.shell.project_id)
        }
    }

    pub(super) fn approve_voice_tts_audition(&mut self, audition: &Value) {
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
            .filter(|voice| crate::editing_studio::is_allowed_voice_key(voice))
            .or_else(|| {
                if voice_id.ends_with("-HenriNeural") || voice_label.contains("Henri") {
                    None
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
        self.voice.tts_approved_signature = Some(signature);
        self.voice.tts_approved_audition_request_id = Some(request_id.to_owned());
        self.voice.tts_request_stale = true;
        self.voice.tts_preflight = None;
        self.voice.tts_error = None;
    }

    pub(super) fn prepare_voice_tts_request(&mut self, candidate_mode: bool) {
        self.voice.tts_error = None;
        self.voice.tts_candidate_mode = candidate_mode;

        if self.voice.tts_loaded_project_id != self.shell.project_id {
            self.voice.tts_error = Some(
                "Les demandes vocales du projet actif sont encore en cours de chargement; réessaie quand ce chargement est terminé.".to_owned(),
            );
            return;
        }
        if self
            .voice
            .io
            .tasks
            .iter()
            .any(|task| task.kind == VoiceTtsIoKind::SaveTtsRequest)
        {
            self.voice.tts_error =
                Some("Une demande vocale est déjà en cours d’écriture.".to_owned());
            return;
        }
        if self.scripts.run.as_ref().is_some_and(|run| {
            matches!(
                run.get("scriptId").and_then(Value::as_str),
                Some("audio.tts-preflight" | "audio.tts-generate")
            ) && run
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            self.voice.tts_error = Some("Attends la fin ou l’annulation de l’action vocale en cours avant de préparer une autre demande.".to_owned());
            return;
        }
        let project_found = self
            .project_catalog
            .projects
            .iter()
            .any(|project| project.project_id == self.shell.project_id)
            || self
                .project_catalog
                .registry_projects
                .iter()
                .any(|project| project.project_id == self.shell.project_id)
            || (!self.shell.project_id.is_empty()
                && self.workspaces.editing_studio.project_id == self.shell.project_id);
        if self.shell.project_id.is_empty()
            || self.shell.project_id == "desktop-global"
            || !project_found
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
        if self.voice.tts_purpose != "audition"
            && !candidate_mode
            && (self.voice.tts_approved_audition_request_id.is_none()
                || self.voice.tts_approved_signature.is_none())
        {
            self.voice.tts_error = Some(
                "La narration complète doit référencer une audition que tu as écoutée et validée."
                    .to_owned(),
            );
            return;
        }
        let request_id = uuid::Uuid::new_v4().to_string();
        let mut request = if self.voice.tts_purpose == "audition" {
            let profiles = ["natural", "warm", "clear", "dynamic"]
                .into_iter()
                .map(|profile| {
                    let mut settings = super::voice_tts_profile_settings(profile);
                    let baseline = super::voice_tts_profile_settings(&self.voice.tts_profile);
                    for (key, min, max) in [
                        ("rate", -30, 30),
                        ("pitch", -40, 40),
                        ("volume", -20, 20),
                        ("bass", -6, 6),
                        ("presence", -6, 6),
                        ("brilliance", -6, 6),
                    ] {
                        let reference = baseline.get(key).copied().unwrap_or_default();
                        let current = self
                            .voice
                            .tts_settings
                            .get(key)
                            .copied()
                            .unwrap_or(reference);
                        let preset = settings.get(key).copied().unwrap_or_default();
                        settings.insert(
                            key.to_owned(),
                            (preset + current - reference).clamp(min, max),
                        );
                    }
                    json!({
                        "profile": profile,
                        "request_id": uuid::Uuid::new_v4().to_string(),
                        "settings": settings,
                    })
                })
                .collect::<Vec<_>>();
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
            let settings = json!({
                "rate": self.voice.tts_settings.get("rate").copied().unwrap_or(2),
                "pitch": self.voice.tts_settings.get("pitch").copied().unwrap_or(0),
                "volume": self.voice.tts_settings.get("volume").copied().unwrap_or(0),
                "bass": self.voice.tts_settings.get("bass").copied().unwrap_or(0),
                "presence": self.voice.tts_settings.get("presence").copied().unwrap_or(0),
                "brilliance": self.voice.tts_settings.get("brilliance").copied().unwrap_or(0),
            });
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
        if self.voice.tts_purpose == "narration" {
            request["candidate_mode"] = json!(candidate_mode);
            if !candidate_mode {
                request["approved_audition_request_id"] =
                    json!(self.voice.tts_approved_audition_request_id.as_deref());
            }
        }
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
        let request_fingerprint = self.current_voice_tts_fingerprint().unwrap_or_default();
        let (project_id, draft_id, revision) = self.current_voice_context();
        let saved_request_id = request_id.clone();

        self.start_voice_io(
            VoiceTtsIoKind::SaveTtsRequest,
            project_id,
            draft_id,
            revision,
            Some(request_fingerprint.clone()),
            move || {
                let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from)
                else {
                    return Err("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande Desktop ne peut pas être créée.".to_owned());
                };
                let request_dir = local_app_data
                    .join("TrackContent")
                    .join("Desktop")
                    .join("agent-inputs");
                std::fs::create_dir_all(&request_dir)
                    .map_err(|error| format!("Impossible de préparer agent-inputs : {error}"))?;
                let request_path = request_dir.join(format!("voice-tts-{saved_request_id}.json"));
                write_voice_request_file(&request_path, &request_bytes, "la demande vocale")?;
                Ok(VoiceTtsIoResult::TtsRequestSaved {
                    path: request_path,
                    request_id: saved_request_id,
                    request_sha256,
                    request_fingerprint,
                })
            },
        );
    }

    pub(super) fn prepare_voice_tts_generation(&mut self) {
        let ready = self.voice_tts_generation_allowed();
        if self.voice.tts_request_stale || !ready {
            self.voice.tts_error = Some("Prépare une nouvelle demande puis termine son précontrôle avant de lancer Edge TTS.".to_owned());
            return;
        }
        if self.voice.tts_purpose == "narration" && !self.voice.tts_candidate_mode {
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

        self.voice.tts_error = None;
    }

    pub(super) fn voice_tts_generation_allowed(&self) -> bool {
        if self.voice.tts_loaded_project_id != self.shell.project_id
            || self.voice.tts_request_stale
            || self.voice.tts_request_path.is_none()
            || self.voice.tts_request_id.is_empty()
            || self.voice.tts_request_sha256.len() != 64
            || !self
                .voice
                .tts_request_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return false;
        }
        let Some(preflight) = self.voice.tts_preflight.as_ref() else {
            return false;
        };
        let preflight_format = preflight.get("format").and_then(Value::as_str);
        let preflight_format_matches = match self.voice.tts_purpose.as_str() {
            "audition" => matches!(
                preflight_format,
                Some(
                    "track-content-voice-tts-preflight-v1"
                        | "track-content-voice-tts-batch-preflight-v1"
                )
            ),
            "narration" => preflight_format == Some("track-content-voice-tts-preflight-v1"),
            _ => false,
        };
        if !preflight_format_matches
            || preflight.get("ready").and_then(Value::as_bool) != Some(true)
            || preflight.get("projectId").and_then(Value::as_str)
                != Some(self.shell.project_id.as_str())
            || voice_tts_preflight_request_id(preflight) != Some(self.voice.tts_request_id.as_str())
            || preflight.get("requestSha256").and_then(Value::as_str)
                != Some(self.voice.tts_request_sha256.as_str())
            || preflight.get("purpose").and_then(Value::as_str)
                != Some(self.voice.tts_purpose.as_str())
            || preflight
                .get("candidateMode")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                != self.voice.tts_candidate_mode
        {
            return false;
        }
        if self.voice.tts_purpose == "audition" {
            return true;
        }
        if self.voice.tts_candidate_mode {
            return voice_tts_signature(&self.shell.project_id, preflight).is_some();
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
}
