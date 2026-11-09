//! Voice generation, review, and comparison UI.

use super::{
    ArtifactAction, ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OpenOptions,
    Path, PathBuf, Read, Receiver, Sha256, TrackContentApp, TryRecvError, VOICE_TTS_DEFAULT_VOICE,
    Value, VoiceComparisonPlayer, Write, comparison_pick_file, egui, is_uuid_v4_identifier, json,
    local_desktop_artifact_path, local_voice_tts_settings, mpsc, saved_voice_auditions,
    voice_polish_candidate_paths, voice_profile_candidate_paths, voice_tts_default_batch_settings,
    voice_tts_default_settings, voice_tts_preflight_request_id, voice_tts_profile_settings,
    voice_tts_signature,
};

/// Background work owned by the Voice surface. Results are keyed by project
/// and generation before they can update the editor state.
#[derive(Default)]
pub(super) struct VoiceUiIoState {
    next_generation: u64,
    latest_generation: std::collections::HashMap<VoiceUiIoKind, u64>,
    tasks: Vec<VoiceUiIoTask>,
    pending_project_id: Option<String>,
    failed_project_id: Option<String>,
    drafts: std::collections::HashMap<String, VoiceTtsDraft>,
    profile_paths_validation: Option<(String, bool)>,
    polish_paths_validation: Option<(String, bool)>,
    output_inspection:
        std::collections::HashMap<String, Vec<(PathBuf, Result<Option<u64>, String>)>>,
    cleanup_receivers: Vec<Receiver<Result<Vec<String>, String>>>,
    operation_error: Option<String>,
    operation_notice: Option<String>,
    comparison_prepared_receiver: Option<Receiver<Result<PreparedVoiceComparisonBatch, String>>>,
    comparison_generation: u64,
    comparison_project_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VoiceUiIoKind {
    LoadTts,
    SaveTtsRequest,
    SaveSyncRequest,
    ChooseProfileSource,
    ChooseProfileDirectory,
    ChoosePolishSource,
    ChoosePolishDirectory,
    ValidateProfilePaths,
    ValidatePolishPaths,
    InspectPolishOutputs,
    InspectProfileOutputs,
    OpenDesktopPath,
}

struct VoiceUiIoTask {
    generation: u64,
    project_id: String,
    draft_id: String,
    expected_revision: i64,
    kind: VoiceUiIoKind,
    validation_signature: Option<String>,
    request_fingerprint: Option<String>,
    receiver: Receiver<Result<VoiceUiIoResult, String>>,
}

enum VoiceUiIoResult {
    LoadedTts(VoiceTtsLoaded),
    TtsRequestSaved {
        path: PathBuf,
        request_id: String,
        request_sha256: String,
        request_fingerprint: String,
        purpose: String,
    },
    SyncRequestSaved {
        path: PathBuf,
        request_sha256: String,
    },
    ChosenPath(Option<PathBuf>),
    ProfilePaths {
        grave: Option<PathBuf>,
        claire: Option<PathBuf>,
        report: PathBuf,
        ready: bool,
    },
    PolishPaths {
        output: PathBuf,
        report: PathBuf,
        ready: bool,
    },
    OutputInspection(Vec<(PathBuf, Result<Option<u64>, String>)>),
    DesktopPathOpened {
        path: PathBuf,
        audition_request_id: Option<String>,
    },
}

#[derive(Clone)]
enum VoiceOutputStatus {
    Pending,
    Missing,
    Ready(u64),
    Failed(String),
}

struct PreparedVoiceComparisonPreview {
    request_id: String,
    label: String,
    wav_path: PathBuf,
    preview: crate::audio_preview::PreparedAudioPreview,
}

struct PreparedVoiceComparisonBatch {
    project_id: String,
    generation: u64,
    selected_request_ids: Vec<String>,
    previews: Vec<PreparedVoiceComparisonPreview>,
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

fn voice_output_inspection_signature(
    script_id: &str,
    run_id: &str,
    status: &str,
    paths: &[PathBuf],
) -> String {
    let paths = paths
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let bytes = serde_json::to_vec(&(script_id, run_id, status, paths)).unwrap_or_default();
    format!("{:x}", Sha256::digest(bytes))
}

struct VoiceTtsLoaded {
    artifacts: Vec<ArtifactRecord>,
    narration_result: Option<Value>,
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
    batch_mode: bool,
    batch_settings: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i32>>,
}

#[derive(Clone, serde::Serialize)]
struct VoiceTtsDraft {
    text: String,
    purpose: String,
    language: String,
    voice: String,
    profile: String,
    settings: std::collections::BTreeMap<String, i32>,
    batch_mode: bool,
    batch_settings: std::collections::BTreeMap<String, std::collections::BTreeMap<String, i32>>,
}

fn load_voice_tts(project_id: &str) -> Result<VoiceTtsLoaded, String> {
    let database = Database::open()?;
    let operations = database.list_operations(project_id)?;
    let artifacts = database
        .list_artifacts(project_id)?
        .into_iter()
        .filter(|artifact| artifact.tool_id == "voice")
        .collect::<Vec<_>>();
    let narration_result = operations
        .iter()
        .find(|operation| {
            operation.tool_id == "voice"
                && operation.settings.get("scriptId").and_then(Value::as_str)
                    == Some("audio.tts-generate")
                && operation.status == "completed"
                && operation.outputs.get("format").and_then(Value::as_str)
                    == Some("track-content-voice-tts-result-v1")
                && operation.outputs.get("purpose").and_then(Value::as_str) == Some("narration")
        })
        .map(|operation| operation.outputs.clone());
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
            if request.get("project_id").and_then(Value::as_str) == Some(project_id) {
                let text = request
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if text.chars().count() > 20_000 {
                    return Err(
                        "Le texte de la dernière demande dépasse la limite vocale.".to_owned()
                    );
                }
                let batch_mode = request.get("schema_version").and_then(Value::as_u64) == Some(2);
                let mut batch_settings = voice_tts_default_batch_settings();
                let mut profile = "natural".to_owned();
                let mut settings = voice_tts_default_settings();
                let request_id = if batch_mode {
                    if let Some(profiles) = request.get("profiles").and_then(Value::as_array) {
                        for entry in profiles {
                            let Some(name) = entry.get("profile").and_then(Value::as_str) else {
                                continue;
                            };
                            if let Some(value) = local_voice_tts_settings(
                                entry.get("settings").unwrap_or(&Value::Null),
                            ) {
                                batch_settings.insert(name.to_owned(), value);
                            }
                        }
                    }
                    settings = batch_settings
                        .get("natural")
                        .cloned()
                        .unwrap_or_else(voice_tts_default_settings);
                    request
                        .get("batch_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    profile = request
                        .get("profile")
                        .and_then(Value::as_str)
                        .unwrap_or("natural")
                        .to_owned();
                    if let Some(value) =
                        local_voice_tts_settings(request.get("settings").unwrap_or(&Value::Null))
                    {
                        settings = value;
                    }
                    request
                        .get("request_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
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
                    batch_mode,
                    batch_settings,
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

    Ok(VoiceTtsLoaded {
        artifacts,
        narration_result,
        auditions,
        request,
    })
}

impl TrackContentApp {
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
            batch_mode: self.voice.tts_batch_mode,
            batch_settings: self.voice.tts_batch_settings.clone(),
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
        self.voice.tts_batch_mode = draft.batch_mode;
        self.voice.tts_batch_settings = draft.batch_settings;
    }

    fn start_voice_io<F>(
        &mut self,
        kind: VoiceUiIoKind,
        project_id: String,
        draft_id: String,
        expected_revision: i64,
        validation_signature: Option<String>,
        request_fingerprint: Option<String>,
        repaint: Option<egui::Context>,
        work: F,
    ) where
        F: FnOnce() -> Result<VoiceUiIoResult, String> + Send + 'static,
    {
        self.voice.io.next_generation = self.voice.io.next_generation.wrapping_add(1).max(1);
        let generation = self.voice.io.next_generation;
        self.voice.io.latest_generation.insert(kind, generation);
        let (sender, receiver) = mpsc::channel();
        let task = VoiceUiIoTask {
            generation,
            project_id,
            draft_id,
            expected_revision,
            kind,
            validation_signature,
            request_fingerprint,
            receiver,
        };
        match std::thread::Builder::new()
            .name(format!("voice-ui-io-{generation}"))
            .spawn(move || {
                let _ = sender.send(work());
                if let Some(ctx) = repaint {
                    ctx.request_repaint();
                }
            }) {
            Ok(_) => self.voice.io.tasks.push(task),
            Err(error) => {
                if kind == VoiceUiIoKind::LoadTts {
                    self.voice.io.pending_project_id = None;
                    self.voice.io.failed_project_id = Some(self.shell.project_id.clone());
                }
                self.set_voice_io_error(
                    kind,
                    format!("Impossible de démarrer l’opération Voix en arrière-plan : {error}"),
                );
            }
        }
    }

    fn set_voice_io_error(&mut self, kind: VoiceUiIoKind, error: String) {
        match kind {
            VoiceUiIoKind::OpenDesktopPath => self.voice.io.operation_error = Some(error),
            VoiceUiIoKind::ChooseProfileSource
            | VoiceUiIoKind::ChooseProfileDirectory
            | VoiceUiIoKind::ValidateProfilePaths => self.voice.profile_error = Some(error),
            VoiceUiIoKind::ChoosePolishSource
            | VoiceUiIoKind::ChoosePolishDirectory
            | VoiceUiIoKind::ValidatePolishPaths => self.voice.polish_error = Some(error),
            _ => self.voice.tts_error = Some(error),
        }
    }

    fn start_voice_output_inspection(
        &mut self,
        kind: VoiceUiIoKind,
        script_id: &str,
        run_id: &str,
        status: &str,
        paths: Vec<PathBuf>,
        ctx: egui::Context,
    ) -> String {
        let signature = voice_output_inspection_signature(script_id, run_id, status, &paths);
        if self.voice.io.output_inspection.contains_key(&signature)
            || self.voice.io.tasks.iter().any(|task| {
                task.kind == kind && task.validation_signature.as_deref() == Some(&signature)
            })
        {
            return signature;
        }
        let (project_id, draft_id, revision) = self.current_voice_context();
        self.start_voice_io(
            kind,
            project_id,
            draft_id,
            revision,
            Some(signature.clone()),
            None,
            Some(ctx.clone()),
            move || {
                let entries = paths
                    .into_iter()
                    .map(|path| {
                        let inspected = match std::fs::symlink_metadata(&path) {
                            Ok(metadata)
                                if metadata.file_type().is_symlink() || !metadata.is_file() =>
                            {
                                Err("Le chemin annoncé n’est pas un fichier ordinaire.".to_owned())
                            }
                            Ok(metadata) => Ok(Some(metadata.len())),
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                            Err(error) => {
                                Err(format!("Métadonnées du fichier indisponibles : {error}"))
                            }
                        };
                        (path, inspected)
                    })
                    .collect();
                Ok(VoiceUiIoResult::OutputInspection(entries))
            },
        );
        signature
    }

    fn voice_output_status(&self, signature: &str, path: &Path) -> VoiceOutputStatus {
        self.voice
            .io
            .output_inspection
            .get(signature)
            .and_then(|entries| entries.iter().find(|(entry_path, _)| entry_path == path))
            .map_or(VoiceOutputStatus::Pending, |(_, result)| match result {
                Ok(Some(length)) => VoiceOutputStatus::Ready(*length),
                Ok(None) => VoiceOutputStatus::Missing,
                Err(error) => VoiceOutputStatus::Failed(error.clone()),
            })
    }

    fn schedule_voice_temp_cleanup(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("voice-preview-cleanup".to_owned())
            .spawn(move || {
                let errors = paths
                    .into_iter()
                    .filter_map(|path| match std::fs::remove_file(&path) {
                        Ok(()) => None,
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                        Err(error) => Some(format!("{} : {error}", path.display())),
                    })
                    .collect();
                let _ = sender.send(Ok(errors));
            }) {
            Ok(_) => self.voice.io.cleanup_receivers.push(receiver),
            Err(error) => {
                self.voice.comparison_error = Some(format!(
                    "Impossible de démarrer le nettoyage des fichiers audio temporaires : {error}"
                ));
            }
        }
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
                    Err("L’opération Voix s’est arrêtée sans résultat.".to_owned()),
                )),
            }
        }
        self.voice.io.tasks = pending;
        let cleanup_receivers = std::mem::take(&mut self.voice.io.cleanup_receivers);
        let mut pending_cleanup = Vec::new();
        for receiver in cleanup_receivers {
            match receiver.try_recv() {
                Ok(Ok(errors)) if !errors.is_empty() => {
                    self.voice.comparison_error = Some(format!(
                        "Certains fichiers audio temporaires n’ont pas pu être supprimés : {}",
                        errors.join(" · ")
                    ));
                }
                Ok(Ok(_)) => {}
                Ok(Err(error)) => self.voice.comparison_error = Some(error),
                Err(TryRecvError::Empty) => pending_cleanup.push(receiver),
                Err(TryRecvError::Disconnected) => {
                    self.voice.comparison_error = Some(
                        "Le nettoyage des fichiers audio temporaires s’est arrêté sans résultat."
                            .to_owned(),
                    );
                }
            }
        }
        self.voice.io.cleanup_receivers = pending_cleanup;
        if !self.voice.io.tasks.is_empty() || !self.voice.io.cleanup_receivers.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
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
                if task.kind == VoiceUiIoKind::LoadTts
                    && self.voice.io.pending_project_id.as_deref() == Some(&task.project_id)
                {
                    self.voice.io.pending_project_id = None;
                }
                continue;
            }
            match result {
                Err(error) => {
                    if task.kind == VoiceUiIoKind::LoadTts {
                        self.voice.io.pending_project_id = None;
                        self.voice.io.failed_project_id = Some(task.project_id);
                    }
                    match task.kind {
                        VoiceUiIoKind::ValidateProfilePaths => {
                            if let Some(signature) = task.validation_signature.clone() {
                                self.voice.io.profile_paths_validation = Some((signature, false));
                            }
                        }
                        VoiceUiIoKind::ValidatePolishPaths => {
                            if let Some(signature) = task.validation_signature.clone() {
                                self.voice.io.polish_paths_validation = Some((signature, false));
                            }
                        }
                        _ => {}
                    }
                    self.set_voice_io_error(task.kind, error);
                }
                Ok(VoiceUiIoResult::LoadedTts(loaded)) => {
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
                Ok(VoiceUiIoResult::TtsRequestSaved {
                    path,
                    request_id,
                    request_sha256,
                    request_fingerprint,
                    purpose,
                }) => {
                    let editor_unchanged = self
                        .current_voice_tts_fingerprint()
                        .is_some_and(|fingerprint| fingerprint == request_fingerprint);
                    self.voice.tts_request_path = Some(path.clone());
                    self.voice.tts_request_id = request_id;
                    self.voice.tts_request_sha256 = request_sha256.clone();
                    self.voice.tts_request_stale = !editor_unchanged;
                    self.voice.tts_preflight = None;
                    if purpose == "narration" && editor_unchanged {
                        self.voice.tts_result = None;
                    }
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
                    self.voice.tts_notice = Some(if editor_unchanged {
                        "Demande versionnée enregistrée dans agent-inputs. Lance le précontrôle allowlisté ci-dessous.".to_owned()
                    } else {
                        "La demande versionnée a été enregistrée; les modifications de texte ou de réglages faites pendant l’écriture restent dans l’éditeur et nécessitent une nouvelle préparation.".to_owned()
                    });
                }
                Ok(VoiceUiIoResult::SyncRequestSaved {
                    path,
                    request_sha256,
                }) => {
                    self.voice.sync_request_path = Some(path.clone());
                    self.voice.sync_request_sha256 = request_sha256.clone();
                    self.voice.sync_preflight = None;
                    self.shell.module_action_id = "audio.capcut-sync-preflight".to_owned();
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
                    self.voice.tts_notice = Some("Demande liée à la narration et à la révision Desktop enregistrée. Lance le précontrôle avant toute écriture CapCut.".to_owned());
                }
                Ok(VoiceUiIoResult::ChosenPath(path)) => {
                    self.apply_voice_chosen_path(task.kind, path);
                }
                Ok(VoiceUiIoResult::ProfilePaths {
                    grave,
                    claire,
                    report,
                    ready,
                }) => {
                    let current_signature = self.voice_profile_paths_signature();
                    if task.validation_signature.as_deref() == Some(current_signature.as_str()) {
                        self.voice.profile_grave_output_path = grave
                            .map(|path| path.display().to_string())
                            .unwrap_or_default();
                        self.voice.profile_claire_output_path = claire
                            .map(|path| path.display().to_string())
                            .unwrap_or_default();
                        self.voice.profile_report_path = report.display().to_string();
                        self.voice.io.profile_paths_validation = task
                            .validation_signature
                            .map(|signature| (signature, ready));
                        self.sync_voice_profile_script_inputs();
                    }
                }
                Ok(VoiceUiIoResult::PolishPaths {
                    output,
                    report,
                    ready,
                }) => {
                    let current_signature = self.voice_polish_paths_signature();
                    if task.validation_signature.as_deref() == Some(current_signature.as_str()) {
                        self.voice.polish_output_path = output.display().to_string();
                        self.voice.polish_report_path = report.display().to_string();
                        self.voice.io.polish_paths_validation = task
                            .validation_signature
                            .map(|signature| (signature, ready));
                        self.sync_voice_polish_script_inputs();
                    }
                }
                Ok(VoiceUiIoResult::OutputInspection(entries)) => {
                    if let Some(signature) = task.validation_signature {
                        if self.voice.io.output_inspection.len() >= 16 {
                            self.voice.io.output_inspection.clear();
                        }
                        self.voice.io.output_inspection.insert(signature, entries);
                    }
                }
                Ok(VoiceUiIoResult::DesktopPathOpened {
                    path,
                    audition_request_id,
                }) => {
                    self.voice.io.operation_error = None;
                    self.voice.io.operation_notice =
                        Some(format!("Explorateur ouvert sur {}.", path.display()));
                    if let Some(request_id) = audition_request_id {
                        self.voice.tts_audition_opened_request_id = Some(request_id);
                    }
                }
            }
        }
    }

    fn start_voice_path_open(
        &mut self,
        path: PathBuf,
        audition_request_id: Option<String>,
        ctx: egui::Context,
    ) {
        let (project_id, draft_id, revision) = self.current_voice_context();
        self.voice.io.operation_error = None;
        self.voice.io.operation_notice = None;
        self.start_voice_io(
            VoiceUiIoKind::OpenDesktopPath,
            project_id,
            draft_id,
            revision,
            None,
            None,
            Some(ctx),
            move || {
                std::process::Command::new("explorer.exe")
                    .arg(&path)
                    .spawn()
                    .map_err(|error| {
                        format!(
                            "Impossible d’ouvrir l’Explorateur sur {} : {error}",
                            path.display()
                        )
                    })?;
                Ok(VoiceUiIoResult::DesktopPathOpened {
                    path,
                    audition_request_id,
                })
            },
        );
    }

    fn apply_voice_tts_load(
        &mut self,
        project_id: String,
        loaded: VoiceTtsLoaded,
        preserve_editor: bool,
    ) {
        self.close_voice_comparison();
        self.voice.comparison_selection.clear();
        self.voice.tts_loaded_project_id = project_id.clone();
        self.voice.tts_artifacts = loaded.artifacts;
        self.voice.tts_result = loaded.narration_result;
        self.voice.tts_audition_history = loaded.auditions;
        self.voice.tts_audition_result = self.voice.tts_audition_history.first().cloned();
        self.voice.tts_approved_audition_request_id = None;
        self.voice.tts_audition_opened_request_id = None;
        self.voice.tts_approved_signature = None;
        self.voice.tts_preflight = None;
        self.voice.sync_offset_seconds = 0.0;
        self.voice.sync_request_path = None;
        self.voice.sync_request_sha256.clear();
        self.voice.sync_preflight = None;
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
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
            self.voice.tts_notice = Some(
                "Le brouillon modifié pendant le chargement a été préservé. Prépare une nouvelle demande pour appliquer les changements.".to_owned(),
            );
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
            self.voice.tts_batch_mode = request.batch_mode;
            self.voice.tts_batch_settings = request.batch_settings;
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
            self.voice.tts_notice = Some(
                "Dernière demande locale rechargée. Relance le précontrôle avant de générer."
                    .to_owned(),
            );
        } else {
            self.apply_voice_tts_draft(VoiceTtsDraft {
                text: String::new(),
                purpose: "audition".to_owned(),
                language: "auto".to_owned(),
                voice: VOICE_TTS_DEFAULT_VOICE.to_owned(),
                profile: "natural".to_owned(),
                settings: voice_tts_default_settings(),
                batch_mode: false,
                batch_settings: voice_tts_default_batch_settings(),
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
                "Le chargement de l’historique TTS a échoué. Réessaie depuis l’onglet Voix.".to_owned()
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
            VoiceUiIoKind::LoadTts,
            project_id,
            draft_id,
            revision,
            None,
            initial_editor_fingerprint,
            None,
            move || {
                if worker_project_id.is_empty() {
                    return Ok(VoiceUiIoResult::LoadedTts(VoiceTtsLoaded {
                        artifacts: Vec::new(),
                        narration_result: None,
                        auditions: Vec::new(),
                        request: None,
                    }));
                }
                load_voice_tts(&worker_project_id).map(VoiceUiIoResult::LoadedTts)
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

    fn start_voice_review_audio_preview(
        &mut self,
        artifact: crate::voice_review::ReviewArtifact,
        ctx: &egui::Context,
    ) {
        if let Err(error) = self.close_audio_previews() {
            self.artifacts.audio_preview_name = Some(artifact.name.clone());
            self.artifacts.audio_preview_error = Some(error);
            return;
        }
        let project_id = self.shell.project_id.clone();
        let context_key = artifact.name.clone();
        let name = context_key.clone();
        if let Err(error) =
            self.start_audio_preview_preparation(name, context_key, ctx, move || {
                let source = crate::voice_review::download_audio(&project_id, &artifact)?;
                let preview_result = (|| {
                    let mut file = std::fs::File::open(&source).map_err(|error| {
                        format!("Impossible d’ouvrir l’audio téléchargé : {error}")
                    })?;
                    let mut hasher = Sha256::new();
                    let mut buffer = [0_u8; 64 * 1024];
                    loop {
                        let read = file.read(&mut buffer).map_err(|error| {
                            format!("Impossible de vérifier l’audio téléchargé : {error}")
                        })?;
                        if read == 0 {
                            break;
                        }
                        hasher.update(&buffer[..read]);
                    }
                    let expected_sha256 = format!("{:x}", hasher.finalize());
                    let ffmpeg = Self::ffmpeg_executable()?;
                    let preview_path =
                        crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg)?;
                    match crate::audio_preview::prepare_audio_preview_wave(&preview_path) {
                        Ok(prepared) => Ok((preview_path, prepared)),
                        Err(error) => {
                            let _ = std::fs::remove_file(&preview_path);
                            Err(error)
                        }
                    }
                })();
                let _ = std::fs::remove_file(source);
                preview_result
            })
        {
            self.artifacts.audio_preview_error = Some(error);
        }
    }

    fn render_voice_review_center(&mut self, ui: &mut egui::Ui) {
        self.poll_voice_review_center(ui.ctx());
        let mut refresh = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("À écouter et valider");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Actualiser").clicked() {
                        refresh = true;
                    }
                });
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
            let card = crate::ui_theme::workspace_panel(ui, |ui| {
                let kind = if choice.action == "voice-narration" {
                    "Narration complète"
                } else {
                    "Audition de voix"
                };
                let kind_prefix = format!("{kind} · ");
                if choice.title == kind || choice.title.starts_with(&kind_prefix) {
                    ui.strong(choice.title.as_str());
                } else {
                    ui.strong(format!("{kind} · {}", choice.title));
                }
                ui.colored_label(crate::ui_theme::warning(ui), "L’agent attend votre choix.");
                for artifact in &choice.artifacts {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(artifact.name.as_str());
                        if let Some(duration) = artifact.duration_seconds {
                            ui.weak(format!("{duration:.2} s"));
                        }
                        if ui.button("▶  Écouter dans Desktop").clicked() {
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
            let rect = card.response.rect;
            let accent = crate::ui_theme::warning(ui);
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left() + 1.5, rect.top() + 8.0),
                    egui::pos2(rect.left() + 1.5, rect.bottom() - 8.0),
                ],
                egui::Stroke::new(3.0, accent),
            );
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
            self.start_voice_review_audio_preview(artifact, ui.ctx());
        }
        if let Some((choice, decision)) = decision_request {
            self.submit_voice_review_decision(choice, decision);
        }
        self.artifact_audio_preview_screen(ui);
    }

    fn start_voice_comparison(&mut self, ctx: &egui::Context) {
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
            inputs.push((request_id, label, artifact.storage_ref, artifact.sha256));
        }
        self.voice.io.comparison_generation =
            self.voice.io.comparison_generation.wrapping_add(1).max(1);
        let generation = self.voice.io.comparison_generation;
        let project_id = self.shell.project_id.clone();
        let mut selected_request_ids = inputs
            .iter()
            .map(|(request_id, _, _, _)| request_id.clone())
            .collect::<Vec<_>>();
        selected_request_ids.sort();
        self.voice.io.comparison_project_id = Some(project_id.clone());
        let (sender, receiver) = mpsc::channel();
        self.voice.comparison_receiver = None;
        self.voice.io.comparison_prepared_receiver = Some(receiver);
        self.voice.comparison_loading = true;
        let repaint = ctx.clone();
        let spawn_result = std::thread::Builder::new()
            .name("voice-audition-comparison".to_owned())
            .spawn(move || {
                let mut prepared_paths: Vec<(String, String, PathBuf)> = Vec::new();
                let mut total_preview_bytes = 0u64;
                let mut failure = None;
                let ffmpeg = match Self::ffmpeg_executable() {
                    Ok(path) => Some(path),
                    Err(error) => {
                        failure = Some(error);
                        None
                    }
                };
                if let Some(ffmpeg) = ffmpeg {
                    for (request_id, label, storage_ref, expected_sha256) in inputs {
                        let source = match local_desktop_artifact_path(&storage_ref) {
                            Ok(path) => path,
                            Err(error) => {
                                failure = Some(format!("{label} : {error}"));
                                break;
                            }
                        };
                        match std::fs::symlink_metadata(&source) {
                            Ok(metadata)
                                if !metadata.file_type().is_symlink()
                                    && metadata.is_file()
                                    && metadata.len() > 0
                                    && metadata.len() <= 32 * 1024 * 1024 => {}
                            Ok(_) => {
                                failure = Some("Chaque audition doit être un fichier ordinaire non vide de 32 Mio maximum pour le comparatif simultané.".to_owned());
                                break;
                            }
                            Err(error) => {
                                failure = Some(format!("Impossible de vérifier une audition Desktop : {error}"));
                                break;
                            }
                        }
                        match crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg) {
                            Ok(path) => match std::fs::metadata(&path) {
                                Ok(metadata)
                                    if total_preview_bytes.saturating_add(metadata.len())
                                        <= 64 * 1024 * 1024 =>
                                {
                                    total_preview_bytes += metadata.len();
                                    prepared_paths.push((request_id, label, path));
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
                }
                let mut prepared = Vec::new();
                if failure.is_none() {
                    for (request_id, label, path) in &prepared_paths {
                        match crate::audio_preview::prepare_audio_preview_wave(path) {
                            Ok(preview) => prepared.push(PreparedVoiceComparisonPreview {
                                request_id: request_id.clone(),
                                label: label.clone(),
                                wav_path: path.clone(),
                                preview,
                            }),
                            Err(error) => {
                                failure = Some(format!("Impossible de charger un aperçu audio préparé : {error}"));
                                break;
                            }
                        }
                    }
                }
                let mut cleanup_errors = Vec::new();
                for (_, _, path) in prepared_paths {
                    if let Err(error) = std::fs::remove_file(&path) {
                        if error.kind() != std::io::ErrorKind::NotFound {
                            cleanup_errors.push(format!("{} : {error}", path.display()));
                        }
                    }
                }
                if let Some(error) = failure.as_mut() {
                    if !cleanup_errors.is_empty() {
                        error.push_str(&format!(
                            " Nettoyage temporaire incomplet : {}",
                            cleanup_errors.join(" · ")
                        ));
                    }
                } else if !cleanup_errors.is_empty() {
                    failure = Some(format!(
                        "Nettoyage temporaire incomplet : {}",
                        cleanup_errors.join(" · ")
                    ));
                }
                if let Some(error) = failure {
                    let _ = sender.send(Err(error));
                } else {
                    let _ = sender.send(Ok(PreparedVoiceComparisonBatch {
                        project_id,
                        generation,
                        selected_request_ids,
                        previews: prepared,
                    }));
                }
                repaint.request_repaint();
            });
        if let Err(error) = spawn_result {
            self.voice.comparison_loading = false;
            self.voice.comparison_receiver = None;
            self.voice.io.comparison_prepared_receiver = None;
            self.voice.io.comparison_project_id = None;
            self.voice.comparison_error = Some(format!(
                "Impossible de démarrer la préparation du comparatif : {error}"
            ));
        }
    }

    pub(super) fn poll_voice_comparison(&mut self, ctx: &egui::Context) {
        if self.voice.comparison_loading {
            let received = self
                .voice
                .io
                .comparison_prepared_receiver
                .as_ref()
                .map(Receiver::try_recv);
            match received {
                Some(Ok(Ok(batch))) => {
                    let context_matches = batch.project_id == self.shell.project_id
                        && batch.generation == self.voice.io.comparison_generation;
                    if !context_matches {
                        self.close_voice_comparison();
                        self.voice.comparison_selection.clear();
                        return;
                    }
                    let mut current_request_ids = self
                        .voice
                        .comparison_selection
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>();
                    current_request_ids.sort();
                    if current_request_ids != batch.selected_request_ids {
                        self.voice.io.comparison_prepared_receiver = None;
                        self.voice.io.comparison_project_id = None;
                        self.voice.comparison_loading = false;
                        self.voice.comparison_error = Some(
                            "La sélection des auditions a changé pendant la préparation; relance le comparatif.".to_owned(),
                        );
                        return;
                    }
                    self.voice.io.comparison_prepared_receiver = None;
                    self.voice.comparison_loading = false;
                    let mut pending_previews = batch.previews.into_iter();
                    let mut open_error = None;
                    let mut cleanup_paths = Vec::new();
                    while let Some(preview) = pending_previews.next() {
                        let mut player = crate::audio_preview::AudioPlayer::default();
                        match player.open_prepared(preview.preview) {
                            Ok(_) => self.voice.comparison_players.push(VoiceComparisonPlayer {
                                request_id: preview.request_id,
                                label: preview.label,
                                wav_path: preview.wav_path,
                                player,
                            }),
                            Err(error) => {
                                cleanup_paths.push(preview.wav_path);
                                open_error = Some(error);
                                break;
                            }
                        }
                    }
                    if let Some(error) = open_error {
                        let mut close_errors = Vec::new();
                        for preview in pending_previews {
                            cleanup_paths.push(preview.wav_path);
                        }
                        for mut candidate in self.voice.comparison_players.drain(..) {
                            if let Err(close_error) = candidate.player.close() {
                                close_errors.push(close_error);
                            }
                            cleanup_paths.push(candidate.wav_path);
                        }
                        self.voice.comparison_error = Some(if close_errors.is_empty() {
                            error
                        } else {
                            format!(
                                "{error} Fermeture des lecteurs : {}",
                                close_errors.join(" · ")
                            )
                        });
                        self.voice.io.comparison_project_id = None;
                    } else if self.voice.comparison_players.len() < 2 {
                        let mut close_errors = Vec::new();
                        for mut candidate in self.voice.comparison_players.drain(..) {
                            if let Err(error) = candidate.player.close() {
                                close_errors.push(error);
                            }
                            cleanup_paths.push(candidate.wav_path);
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
                        self.voice.io.comparison_project_id = None;
                    }
                    self.schedule_voice_temp_cleanup(cleanup_paths);
                }
                Some(Ok(Err(error))) => {
                    self.voice.comparison_receiver = None;
                    self.voice.io.comparison_prepared_receiver = None;
                    self.voice.io.comparison_project_id = None;
                    self.voice.comparison_loading = false;
                    self.voice.comparison_error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.voice.comparison_receiver = None;
                    self.voice.io.comparison_prepared_receiver = None;
                    self.voice.io.comparison_project_id = None;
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
        self.voice.io.comparison_prepared_receiver = None;
        self.voice.io.comparison_generation =
            self.voice.io.comparison_generation.wrapping_add(1).max(1);
        self.voice.io.comparison_project_id = None;
        self.voice.comparison_loading = false;
        let mut close_errors = Vec::new();
        let mut cleanup_paths = Vec::new();
        for mut candidate in self.voice.comparison_players.drain(..) {
            if let Err(error) = candidate.player.close() {
                close_errors.push(error);
            }
            cleanup_paths.push(candidate.wav_path);
        }
        self.voice.comparison_error = (!close_errors.is_empty()).then(|| {
            format!(
                "Fermeture des lecteurs audio : {}",
                close_errors.join(" · ")
            )
        });
        self.schedule_voice_temp_cleanup(cleanup_paths);
    }

    pub(super) fn prepare_voice_tts_request(&mut self) {
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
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
            .any(|task| task.kind == VoiceUiIoKind::SaveTtsRequest)
        {
            self.voice.tts_error =
                Some("Une demande vocale est déjà en cours d’écriture.".to_owned());
            return;
        }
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
        let saved_purpose = self.voice.tts_purpose.clone();
        self.voice.tts_notice = Some("Écriture durable de la demande vocale en cours…".to_owned());
        self.start_voice_io(
            VoiceUiIoKind::SaveTtsRequest,
            project_id,
            draft_id,
            revision,
            None,
            Some(request_fingerprint.clone()),
            None,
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
                Ok(VoiceUiIoResult::TtsRequestSaved {
                    path: request_path,
                    request_id: saved_request_id,
                    request_sha256,
                    request_fingerprint,
                    purpose: saved_purpose,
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
        if self
            .voice
            .io
            .tasks
            .iter()
            .any(|task| task.kind == VoiceUiIoKind::SaveSyncRequest)
        {
            self.voice.tts_error =
                Some("Une demande de synchronisation est déjà en cours de préparation.".to_owned());
            return;
        }
        let operation_id = format!("voice-sync-{}", uuid::Uuid::new_v4().simple());
        let request = json!({
            "schema_version": 1,
            "project_id": project.project_id.clone(),
            "draft_id": draft_id.to_owned(),
            "project_title": project.title.clone(),
            "expected_revision": project.current_revision,
            "audio_artifact_id": audio.artifact_id.clone(),
            "report_artifact_id": report.artifact_id.clone(),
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
        let audio_ref = audio.storage_ref.clone();
        let audio_sha256 = audio.sha256.clone();
        let audio_name = audio.name.clone();
        let report_ref = report.storage_ref.clone();
        let report_sha256 = report.sha256.clone();
        let report_name = report.name.clone();
        let (project_id, task_draft_id, task_revision) = self.current_voice_context();
        self.voice.tts_notice = Some(
            "Vérification des artefacts et écriture durable de la demande en arrière-plan…"
                .to_owned(),
        );
        self.start_voice_io(
            VoiceUiIoKind::SaveSyncRequest,
            project_id,
            task_draft_id,
            task_revision,
            None,
            None,
            None,
            move || {
                for (artifact_ref, artifact_sha256, artifact_name) in [
                    (audio_ref, audio_sha256, audio_name),
                    (report_ref, report_sha256, report_name),
                ] {
                    let path = local_desktop_artifact_path(&artifact_ref)?;
                    let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
                        format!("Impossible de relire l’artefact {artifact_name} : {error}")
                    })?;
                    if metadata.file_type().is_symlink() || !metadata.is_file() {
                        return Err(format!(
                            "L’artefact {artifact_name} n’est pas un fichier Desktop ordinaire."
                        ));
                    }
                    let mut file = OpenOptions::new()
                        .read(true)
                        .open(&path)
                        .map_err(|error| {
                            format!("Impossible d’ouvrir l’artefact {artifact_name} : {error}")
                        })?;
                    let mut hasher = Sha256::new();
                    let mut buffer = [0_u8; 64 * 1024];
                    loop {
                        let read = file.read(&mut buffer).map_err(|error| {
                            format!("Lecture de l’artefact {artifact_name} impossible : {error}")
                        })?;
                        if read == 0 {
                            break;
                        }
                        hasher.update(&buffer[..read]);
                    }
                    if format!("{:x}", hasher.finalize()) != artifact_sha256 {
                        return Err(format!(
                            "L’empreinte de {artifact_name} ne correspond plus au résultat SQLite."
                        ));
                    }
                }
                let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from)
                else {
                    return Err("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande de synchronisation Desktop ne peut pas être créée.".to_owned());
                };
                let request_dir = local_app_data
                    .join("TrackContent")
                    .join("Desktop")
                    .join("agent-inputs");
                std::fs::create_dir_all(&request_dir)
                    .map_err(|error| format!("Impossible de préparer agent-inputs : {error}"))?;
                let request_path = request_dir.join(format!(
                    "capcut-voice-sync-{}.json",
                    request["operation_id"].as_str().unwrap_or_default()
                ));
                write_voice_request_file(
                    &request_path,
                    &request_bytes,
                    "la demande de synchronisation",
                )?;
                Ok(VoiceUiIoResult::SyncRequestSaved {
                    path: request_path,
                    request_sha256,
                })
            },
        );
    }

    fn save_voice_tts_copy(&mut self, artifact: &ArtifactRecord) {
        let requested = PathBuf::from(self.voice.tts_export_path.trim());
        if !requested.is_absolute() {
            self.voice.tts_error =
                Some("Indique un chemin absolu pour enregistrer la copie du résultat.".to_owned());
            return;
        }
        self.voice.tts_error = None;
        self.voice.tts_notice = None;
        // The export worker creates the destination with create_new; checking
        // existence here would block the UI and still be racy.
        self.start_artifact_job(artifact, ArtifactAction::Export(requested));
    }

    fn voice_profile_paths_signature(&self) -> String {
        let snapshot = (
            self.voice.polish_input_path.trim(),
            self.voice.polish_output_directory.trim(),
            self.voice.profile_grave_selected,
            self.voice.profile_claire_selected,
        );
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&snapshot).unwrap_or_default())
        )
    }

    fn voice_polish_paths_signature(&self) -> String {
        let snapshot = (
            self.voice.polish_input_path.trim(),
            self.voice.polish_output_directory.trim(),
        );
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&snapshot).unwrap_or_default())
        )
    }

    fn sync_voice_profile_script_inputs(&mut self) {
        if self.shell.module_action_id == "audio.voice-transform" {
            self.scripts.plan = None;
            self.scripts.inputs.insert(
                "inputAudio".to_owned(),
                self.voice.polish_input_path.clone(),
            );
            self.scripts.inputs.insert(
                "graveOutput".to_owned(),
                self.voice.profile_grave_output_path.clone(),
            );
            self.scripts.inputs.insert(
                "claireOutput".to_owned(),
                self.voice.profile_claire_output_path.clone(),
            );
            self.scripts.inputs.insert(
                "reportPath".to_owned(),
                self.voice.profile_report_path.clone(),
            );
        }
    }

    fn sync_voice_polish_script_inputs(&mut self) {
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

    fn refresh_voice_profile_destinations(&mut self) {
        self.voice.profile_error = None;
        let source = PathBuf::from(self.voice.polish_input_path.trim());
        let output_directory = PathBuf::from(self.voice.polish_output_directory.trim());
        let include_grave = self.voice.profile_grave_selected;
        let include_claire = self.voice.profile_claire_selected;
        let signature = self.voice_profile_paths_signature();
        self.voice.io.profile_paths_validation = None;
        self.voice.profile_grave_output_path.clear();
        self.voice.profile_claire_output_path.clear();
        self.voice.profile_report_path.clear();
        self.sync_voice_profile_script_inputs();
        if self.voice.polish_input_path.trim().is_empty() {
            self.voice.io.profile_paths_validation = Some((signature, false));
            return;
        }
        let (project_id, draft_id, revision) = self.current_voice_context();
        self.start_voice_io(
            VoiceUiIoKind::ValidateProfilePaths,
            project_id,
            draft_id,
            revision,
            Some(signature),
            None,
            None,
            move || {
                let source_info = std::fs::symlink_metadata(&source)
                    .map_err(|error| format!("Métadonnées de la source audio indisponibles : {error}"))?;
                if source_info.file_type().is_symlink() || !source_info.is_file() {
                    return Err("La source audio doit être un fichier ordinaire, sans lien symbolique.".to_owned());
                }
                let directory_info = std::fs::symlink_metadata(&output_directory)
                    .map_err(|error| format!("Métadonnées du dossier de sortie indisponibles : {error}"))?;
                if directory_info.file_type().is_symlink() || !directory_info.is_dir() {
                    return Err("Le dossier de sortie doit être un dossier ordinaire, sans lien symbolique.".to_owned());
                }
                let (grave, claire, report) = voice_profile_candidate_paths(
                    &source,
                    &output_directory,
                    include_grave,
                    include_claire,
                )?;
                Ok(VoiceUiIoResult::ProfilePaths {
                    grave,
                    claire,
                    report,
                    ready: include_grave || include_claire,
                })
            },
        );
    }

    pub(super) fn voice_profile_paths_ready(&self) -> bool {
        self.voice
            .io
            .profile_paths_validation
            .as_ref()
            .is_some_and(|(signature, ready)| {
                *ready && signature == &self.voice_profile_paths_signature()
            })
    }

    fn start_voice_path_dialog(&mut self, kind: VoiceUiIoKind, ctx: egui::Context) {
        if self.voice.io.tasks.iter().any(|task| {
            matches!(
                task.kind,
                VoiceUiIoKind::ChooseProfileSource
                    | VoiceUiIoKind::ChooseProfileDirectory
                    | VoiceUiIoKind::ChoosePolishSource
                    | VoiceUiIoKind::ChoosePolishDirectory
            )
        }) {
            return;
        }
        let title = match kind {
            VoiceUiIoKind::ChooseProfileSource | VoiceUiIoKind::ChoosePolishSource => {
                "Choisir un enregistrement audio"
            }
            VoiceUiIoKind::ChooseProfileDirectory => "Choisir le dossier des versions audio",
            VoiceUiIoKind::ChoosePolishDirectory => {
                "Choisir le dossier du nouveau WAV et du rapport"
            }
            _ => return,
        };
        let (project_id, draft_id, revision) = self.current_voice_context();
        let repaint = ctx.clone();
        self.start_voice_io(
            kind,
            project_id,
            draft_id,
            revision,
            None,
            None,
            Some(repaint),
            move || {
                let selected = match kind {
                    VoiceUiIoKind::ChooseProfileSource | VoiceUiIoKind::ChoosePolishSource => {
                        comparison_pick_file(
                            title,
                            "Audio",
                            &["wav", "flac", "mp3", "m4a", "aac", "ogg", "opus", "wma", "mp4"],
                        )
                    }
                    VoiceUiIoKind::ChooseProfileDirectory
                    | VoiceUiIoKind::ChoosePolishDirectory => rfd::FileDialog::new()
                        .set_title(title)
                        .pick_folder(),
                    _ => None,
                };
                let Some(path) = selected else {
                    return Ok(VoiceUiIoResult::ChosenPath(None));
                };
                let metadata = std::fs::symlink_metadata(&path)
                    .map_err(|error| format!("Impossible de vérifier le chemin sélectionné : {error}"))?;
                let expects_directory = matches!(
                    kind,
                    VoiceUiIoKind::ChooseProfileDirectory | VoiceUiIoKind::ChoosePolishDirectory
                );
                if metadata.file_type().is_symlink()
                    || if expects_directory { !metadata.is_dir() } else { !metadata.is_file() }
                {
                    return Err(if expects_directory {
                        "Le dossier sélectionné doit être un dossier ordinaire, sans lien symbolique.".to_owned()
                    } else {
                        "Le fichier audio sélectionné doit être un fichier ordinaire, sans lien symbolique.".to_owned()
                    });
                }
                let path = path
                    .canonicalize()
                    .map_err(|error| format!("Impossible de résoudre le chemin sélectionné : {error}"))?;
                Ok(VoiceUiIoResult::ChosenPath(Some(path)))
            },
        );
    }

    fn apply_voice_chosen_path(&mut self, kind: VoiceUiIoKind, path: Option<PathBuf>) {
        let Some(path) = path else { return };
        match kind {
            VoiceUiIoKind::ChooseProfileSource | VoiceUiIoKind::ChoosePolishSource => {
                self.voice.polish_input_path = path.display().to_string();
                self.voice.polish_output_directory = path
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .display()
                    .to_string();
                self.refresh_voice_profile_destinations();
                self.refresh_voice_polish_destination();
            }
            VoiceUiIoKind::ChooseProfileDirectory | VoiceUiIoKind::ChoosePolishDirectory => {
                self.voice.polish_output_directory = path.display().to_string();
                self.refresh_voice_profile_destinations();
                self.refresh_voice_polish_destination();
            }
            _ => {}
        }
    }

    fn voice_import_active(&self) -> bool {
        self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId")
                .and_then(Value::as_str)
                .is_some_and(|id| matches!(id, "audio.voice-polish" | "audio.voice-transform"))
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        })
    }

    fn render_voice_profiles_import(&mut self, ui: &mut egui::Ui) {
        let active = self.voice_import_active();
        let dialog_active = self.voice.io.tasks.iter().any(|task| {
            matches!(
                task.kind,
                VoiceUiIoKind::ChooseProfileSource | VoiceUiIoKind::ChooseProfileDirectory
            )
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading("Créer deux versions de ma voix");
            ui.small("Choisis ta prise : Desktop crée les deux MP3 et garde l’original intact. Les réglages sont déjà prêts à partir des exemples que tu as validés.");
            let mut profiles_changed = false;
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!active, |ui| {
                    profiles_changed |= ui
                        .checkbox(&mut self.voice.profile_grave_selected, "Voix plus grave")
                        .changed();
                    profiles_changed |= ui
                        .checkbox(&mut self.voice.profile_claire_selected, "Voix plus claire")
                        .changed();
                });
            });
            if profiles_changed {
                self.refresh_voice_profile_destinations();
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !active && !dialog_active,
                        egui::Button::new("Choisir un enregistrement…"),
                    )
                    .clicked()
                {
                    self.start_voice_path_dialog(
                        VoiceUiIoKind::ChooseProfileSource,
                        ui.ctx().clone(),
                    );
                }
                if ui
                    .add_enabled(
                        !active && !dialog_active && !self.voice.polish_input_path.is_empty(),
                        egui::Button::new("Choisir le dossier de sortie…"),
                    )
                    .clicked()
                {
                    self.start_voice_path_dialog(
                        VoiceUiIoKind::ChooseProfileDirectory,
                        ui.ctx().clone(),
                    );
                }
            });
            if dialog_active {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Ouverture du sélecteur de fichiers…");
                });
            }
            if self.voice.polish_input_path.is_empty() {
                ui.label("Aucun enregistrement sélectionné.");
            } else {
                ui.small(format!("Source : {}", self.voice.polish_input_path));
                ui.small(format!(
                    "Dossier de sortie : {}",
                    self.voice.polish_output_directory
                ));
                if self.voice.profile_grave_selected {
                    ui.small(format!(
                        "Voix plus grave : {}",
                        self.voice.profile_grave_output_path
                    ));
                }
                if self.voice.profile_claire_selected {
                    ui.small(format!(
                        "Voix plus claire : {}",
                        self.voice.profile_claire_output_path
                    ));
                }
                if !self.voice.profile_report_path.is_empty() {
                    ui.small(format!("Rapport : {}", self.voice.profile_report_path));
                }
            }
            ui.small("MP3 · 192 kbit/s · pauses et vitesse conservées · aucun fichier existant remplacé.");
            if active {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Préparation du moteur libre ou création des profils en cours…");
                });
            }
            if let Some(error) = &self.voice.profile_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if self
                .voice
                .io
                .profile_paths_validation
                .as_ref()
                .is_none_or(|(signature, _)| signature != &self.voice_profile_paths_signature())
                && !self.voice.polish_input_path.is_empty()
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Vérification des chemins de sortie…");
                });
            }
            let button_label =
                if self.voice.profile_grave_selected && self.voice.profile_claire_selected {
                    "Créer les deux versions"
                } else {
                    "Créer la version sélectionnée"
                };
            if ui
                .add_enabled(
                    !active && self.voice_profile_paths_ready(),
                    egui::Button::new(button_label),
                )
                .clicked()
            {
                self.shell.module_action_id = "audio.voice-transform".to_owned();
                self.scripts.selected_id = self.shell.module_action_id.clone();
                self.scripts.inputs.clear();
                self.scripts.inputs.insert(
                    "inputAudio".to_owned(),
                    self.voice.polish_input_path.clone(),
                );
                self.scripts.inputs.insert(
                    "graveOutput".to_owned(),
                    self.voice.profile_grave_output_path.clone(),
                );
                self.scripts.inputs.insert(
                    "claireOutput".to_owned(),
                    self.voice.profile_claire_output_path.clone(),
                );
                self.scripts.inputs.insert(
                    "reportPath".to_owned(),
                    self.voice.profile_report_path.clone(),
                );
                self.scripts.plan = None;
                self.voice.profile_error = None;
            }
        });
    }

    fn refresh_voice_polish_destination(&mut self) {
        self.voice.polish_error = None;
        let source = PathBuf::from(self.voice.polish_input_path.trim());
        let output_directory = PathBuf::from(self.voice.polish_output_directory.trim());
        let signature = self.voice_polish_paths_signature();
        self.voice.io.polish_paths_validation = None;
        self.voice.polish_output_path.clear();
        self.voice.polish_report_path.clear();
        self.sync_voice_polish_script_inputs();
        if self.voice.polish_input_path.trim().is_empty() {
            self.voice.io.polish_paths_validation = Some((signature, false));
            return;
        }
        let (project_id, draft_id, revision) = self.current_voice_context();
        self.start_voice_io(
            VoiceUiIoKind::ValidatePolishPaths,
            project_id,
            draft_id,
            revision,
            Some(signature),
            None,
            None,
            move || {
                let source_info = std::fs::symlink_metadata(&source)
                    .map_err(|error| format!("Métadonnées de la source audio indisponibles : {error}"))?;
                if source_info.file_type().is_symlink() || !source_info.is_file() {
                    return Err("La source audio doit être un fichier ordinaire, sans lien symbolique.".to_owned());
                }
                let directory_info = std::fs::symlink_metadata(&output_directory)
                    .map_err(|error| format!("Métadonnées du dossier de sortie indisponibles : {error}"))?;
                if directory_info.file_type().is_symlink() || !directory_info.is_dir() {
                    return Err("Le dossier de sortie doit être un dossier ordinaire, sans lien symbolique.".to_owned());
                }
                let (output, report) = voice_polish_candidate_paths(&source, &output_directory)?;
                Ok(VoiceUiIoResult::PolishPaths {
                    output,
                    report,
                    ready: true,
                })
            },
        );
    }

    fn ensure_voice_path_checks(&mut self) {
        if self.voice.polish_input_path.trim().is_empty() {
            return;
        }
        let profile_signature = self.voice_profile_paths_signature();
        let profile_validated = self
            .voice
            .io
            .profile_paths_validation
            .as_ref()
            .is_some_and(|(signature, _)| signature == &profile_signature);
        let profile_pending = self.voice.io.tasks.iter().any(|task| {
            task.kind == VoiceUiIoKind::ValidateProfilePaths
                && task.validation_signature.as_deref() == Some(profile_signature.as_str())
        });
        if !profile_validated && !profile_pending {
            self.refresh_voice_profile_destinations();
        }
        let polish_signature = self.voice_polish_paths_signature();
        let polish_validated = self
            .voice
            .io
            .polish_paths_validation
            .as_ref()
            .is_some_and(|(signature, _)| signature == &polish_signature);
        let polish_pending = self.voice.io.tasks.iter().any(|task| {
            task.kind == VoiceUiIoKind::ValidatePolishPaths
                && task.validation_signature.as_deref() == Some(polish_signature.as_str())
        });
        if !polish_validated && !polish_pending {
            self.refresh_voice_polish_destination();
        }
    }

    pub(super) fn voice_polish_paths_ready(&self) -> bool {
        self.voice
            .io
            .polish_paths_validation
            .as_ref()
            .is_some_and(|(signature, ready)| {
                *ready && signature == &self.voice_polish_paths_signature()
            })
    }

    fn render_voice_polish_import(&mut self, ui: &mut egui::Ui) {
        let active = self.voice_import_active();
        let dialog_active = self.voice.io.tasks.iter().any(|task| {
            matches!(
                task.kind,
                VoiceUiIoKind::ChoosePolishSource | VoiceUiIoKind::ChoosePolishDirectory
            )
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Nettoyer un enregistrement importé").strong());
            ui.small("Choisis une prise locale. La source reste intacte; Desktop propose un nouveau WAV et un rapport JSON sans remplacer de fichier existant.");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !active && !dialog_active,
                        egui::Button::new("Choisir un fichier audio…"),
                    )
                    .clicked()
                {
                    self.start_voice_path_dialog(
                        VoiceUiIoKind::ChoosePolishSource,
                        ui.ctx().clone(),
                    );
                }
                if ui
                    .add_enabled(
                        !active && !dialog_active && !self.voice.polish_input_path.is_empty(),
                        egui::Button::new("Choisir le dossier de sortie…"),
                    )
                    .clicked()
                {
                    self.start_voice_path_dialog(
                        VoiceUiIoKind::ChoosePolishDirectory,
                        ui.ctx().clone(),
                    );
                }
            });
            if dialog_active {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Ouverture du sélecteur de fichiers…");
                });
            }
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
            if self
                .voice
                .io
                .polish_paths_validation
                .as_ref()
                .is_none_or(|(signature, _)| signature != &self.voice_polish_paths_signature())
                && !self.voice.polish_input_path.is_empty()
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Vérification des chemins de sortie…");
                });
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
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let signature = self.start_voice_output_inspection(
            VoiceUiIoKind::InspectPolishOutputs,
            "audio.voice-polish",
            &run_id,
            status,
            [output.as_str(), report.as_str()]
                .into_iter()
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .collect(),
            ui.ctx().clone(),
        );
        let output_status = self.voice_output_status(&signature, Path::new(&output));
        let report_status = self.voice_output_status(&signature, Path::new(&report));
        let succeeded = matches!(status, "succeeded" | "completed" | "success");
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
            } else {
                match output_status {
                    VoiceOutputStatus::Ready(length) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong("WAV nettoyé");
                            ui.label(format!("{} · {} octets", output, length));
                            if ui.small_button("Copier le chemin").clicked() {
                                ui.ctx().copy_text(output.clone());
                            }
                            if ui.small_button("Ouvrir / écouter").clicked() {
                                self.start_voice_path_open(
                                    PathBuf::from(&output),
                                    None,
                                    ui.ctx().clone(),
                                );
                            }
                        });
                    }
                    VoiceOutputStatus::Missing if succeeded => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Le run est marqué réussi, mais le WAV annoncé est introuvable : {output}"),
                        );
                    }
                    VoiceOutputStatus::Missing => {
                        ui.small(format!("WAV prévu : {output}"));
                    }
                    VoiceOutputStatus::Failed(error) => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Vérification du WAV impossible : {error}"),
                        );
                    }
                    VoiceOutputStatus::Pending => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Vérification du WAV : {output}"));
                        });
                    }
                }
            }
            if !report.is_empty() {
                match report_status {
                    VoiceOutputStatus::Ready(length) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong("Rapport JSON");
                            ui.label(format!("{} · {} octets", report, length));
                            if ui.small_button("Copier le chemin du rapport").clicked() {
                                ui.ctx().copy_text(report.clone());
                            }
                            if ui.small_button("Ouvrir le rapport").clicked() {
                                self.start_voice_path_open(
                                    PathBuf::from(&report),
                                    None,
                                    ui.ctx().clone(),
                                );
                            }
                        });
                    }
                    VoiceOutputStatus::Missing if succeeded => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Le rapport annoncé est introuvable : {report}"),
                        );
                    }
                    VoiceOutputStatus::Missing => {
                        ui.small(format!("Rapport prévu : {report}"));
                    }
                    VoiceOutputStatus::Failed(error) => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Vérification du rapport impossible : {error}"),
                        );
                    }
                    VoiceOutputStatus::Pending => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Vérification du rapport : {report}"));
                        });
                    }
                }
            }
        });
    }

    fn start_voice_profile_audio_preview(&mut self, file_path: &Path, ctx: &egui::Context) {
        if let Err(error) = self.close_audio_previews() {
            self.artifacts.audio_preview_name = file_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned());
            self.artifacts.audio_preview_error = Some(error);
            return;
        }
        let requested_path = file_path.to_path_buf();
        let name = requested_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "audio".to_owned());
        let context_key = requested_path.display().to_string();
        if let Err(error) = self.start_audio_preview_preparation(
            name,
            context_key,
            ctx,
            move || {
                let metadata = std::fs::symlink_metadata(&requested_path).map_err(|error| {
                    format!("Métadonnées du fichier audio indisponibles : {error}")
                })?;
                if metadata.file_type().is_symlink() || !metadata.is_file() {
                    return Err("Le fichier à écouter doit être un fichier ordinaire, sans lien symbolique.".to_owned());
                }
                let source = requested_path
                    .canonicalize()
                    .map_err(|error| format!("Le fichier à écouter est introuvable : {error}"))?;
                let mut file = OpenOptions::new()
                    .read(true)
                    .open(&source)
                    .map_err(|error| format!("Impossible d’ouvrir le fichier audio : {error}"))?;
                let mut hasher = Sha256::new();
                let mut buffer = [0_u8; 64 * 1024];
                loop {
                    let read = file.read(&mut buffer).map_err(|error| {
                        format!("Impossible de vérifier le fichier audio : {error}")
                    })?;
                    if read == 0 {
                        break;
                    }
                    hasher.update(&buffer[..read]);
                }
                let expected_sha256 = format!("{:x}", hasher.finalize());
                let ffmpeg = Self::ffmpeg_executable()?;
                let preview_path = crate::audio_preview::prepare_preview(
                    &source,
                    &expected_sha256,
                    &ffmpeg,
                )?;
                match crate::audio_preview::prepare_audio_preview_wave(&preview_path) {
                    Ok(prepared) => Ok((preview_path, prepared)),
                    Err(error) => {
                        let _ = std::fs::remove_file(&preview_path);
                        Err(error)
                    }
                }
            },
        ) {
            self.artifacts.audio_preview_error = Some(error);
        }
    }

    fn render_voice_profile_result(&mut self, ui: &mut egui::Ui) {
        let Some(run) = self.scripts.run.clone().filter(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some("audio.voice-transform")
        }) else {
            return;
        };
        let inputs = run.get("inputs").cloned().unwrap_or(Value::Null);
        let grave = inputs
            .get("graveOutput")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let claire = inputs
            .get("claireOutput")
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
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let signature = self.start_voice_output_inspection(
            VoiceUiIoKind::InspectProfileOutputs,
            "audio.voice-transform",
            &run_id,
            status,
            [grave.as_str(), claire.as_str(), report.as_str()]
                .into_iter()
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .collect(),
            ui.ctx().clone(),
        );
        let grave_status = self.voice_output_status(&signature, Path::new(&grave));
        let claire_status = self.voice_output_status(&signature, Path::new(&claire));
        let report_status = self.voice_output_status(&signature, Path::new(&report));
        let succeeded = matches!(status, "succeeded" | "completed" | "success");
        let ctx = ui.ctx().clone();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Versions de ma voix").strong());
            ui.small(format!(
                "Exécution {} · {}",
                run.get("runId").and_then(Value::as_str).unwrap_or("—"),
                status
            ));
            if let Some(error) = run.get("error").and_then(Value::as_str) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            for (label, output, output_status) in [
                ("Voix plus grave", grave, grave_status),
                ("Voix plus claire", claire, claire_status),
            ] {
                if output.is_empty() {
                    continue;
                }
                match output_status {
                    VoiceOutputStatus::Ready(length) => {
                        if length == 0 {
                            if succeeded {
                                ui.colored_label(
                                    crate::ui_theme::error(ui),
                                    format!("La sortie annoncée est vide : {output}"),
                                );
                            } else {
                                ui.small(format!("Sortie prévue : {output}"));
                            }
                        } else {
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(label);
                                ui.label(format!("{} · {} octets", output, length));
                                if ui.small_button("Écouter").clicked() {
                                    self.start_voice_profile_audio_preview(
                                        Path::new(&output),
                                        &ctx,
                                    );
                                }
                                if ui.small_button("Ouvrir le dossier").clicked() {
                                    if let Some(parent) = Path::new(&output).parent() {
                                        self.start_voice_path_open(
                                            parent.to_path_buf(),
                                            None,
                                            ui.ctx().clone(),
                                        );
                                    }
                                }
                                if ui.small_button("Copier le chemin").clicked() {
                                    ui.ctx().copy_text(output.clone());
                                }
                            });
                        }
                    }
                    VoiceOutputStatus::Missing if succeeded => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("La sortie annoncée est absente ou vide : {output}"),
                        );
                    }
                    VoiceOutputStatus::Missing => {
                        ui.small(format!("Sortie prévue : {output}"));
                    }
                    VoiceOutputStatus::Failed(error) => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Vérification de la sortie impossible : {error}"),
                        );
                    }
                    VoiceOutputStatus::Pending => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Vérification de la sortie : {output}"));
                        });
                    }
                }
            }
            if !report.is_empty() {
                match report_status {
                    VoiceOutputStatus::Ready(length) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong("Rapport de traitement");
                            ui.label(format!("{} · {} octets", report, length));
                            if ui.small_button("Ouvrir le dossier").clicked() {
                                if let Some(parent) = Path::new(&report).parent() {
                                    self.start_voice_path_open(
                                        parent.to_path_buf(),
                                        None,
                                        ui.ctx().clone(),
                                    );
                                }
                            }
                            if ui.small_button("Copier le chemin").clicked() {
                                ui.ctx().copy_text(report.clone());
                            }
                        });
                    }
                    VoiceOutputStatus::Missing if succeeded => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Le rapport annoncé est introuvable : {report}"),
                        );
                    }
                    VoiceOutputStatus::Missing => {
                        ui.small(format!("Rapport prévu : {report}"));
                    }
                    VoiceOutputStatus::Failed(error) => {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Vérification du rapport impossible : {error}"),
                        );
                    }
                    VoiceOutputStatus::Pending => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Vérification du rapport : {report}"));
                        });
                    }
                }
            }
        });
    }

    fn render_voice_audition_result(&mut self, ui: &mut egui::Ui) {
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
                        self.start_voice_path_open(
                            PathBuf::from(&audio.storage_ref),
                            Some(audition_id.clone()),
                            ui.ctx().clone(),
                        );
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
    }

    pub(super) fn voice_module_screen(&mut self, ui: &mut egui::Ui) {
        if self
            .voice
            .io
            .comparison_project_id
            .as_deref()
            .is_some_and(|project_id| project_id != self.shell.project_id.as_str())
        {
            self.close_voice_comparison();
            self.voice.comparison_selection.clear();
        }
        let _ = self.ensure_voice_tts_loaded();
        self.poll_voice_io(ui.ctx());
        self.poll_voice_result_io(ui.ctx());
        self.poll_voice_comparison(ui.ctx());
        self.ensure_voice_path_checks();
        self.voice_result_io_status_ui(ui);
        if let Some(error) = &self.voice.io.operation_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.voice.io.operation_notice {
            ui.small(notice);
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
        ui.heading("Voix · Nettoyage et narration");
        ui.label("Nettoie une prise locale sans TTS, ou prépare une narration Edge TTS après son audition confirmée.");
        if self.voice.tts_loaded_project_id != self.shell.project_id {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.strong("Chargement des données vocales du projet");
                if self.voice.io.pending_project_id.as_deref() == Some(&self.shell.project_id) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            "Lecture de l’historique et de la dernière demande en arrière-plan…",
                        );
                    });
                }
                if let Some(error) = &self.voice.tts_error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if self.voice.io.failed_project_id.as_deref() == Some(&self.shell.project_id)
                    && ui.button("Réessayer le chargement vocal").clicked()
                {
                    self.voice.io.failed_project_id = None;
                    self.voice.tts_error = None;
                    let _ = self.ensure_voice_tts_loaded();
                }
            });
        }
        ui.add_space(10.0);
        self.render_voice_review_center(ui);
        ui.add_space(10.0);
        self.render_voice_tts_editor(ui);
        self.render_voice_audition_result(ui);
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new("Traitement d’un enregistrement local")
                .strong()
                .size(15.0),
        );
        ui.add_space(6.0);
        let available_width = ui.available_width();
        if available_width >= 1_280.0 {
            let gap = ui.spacing().item_spacing.x;
            let column_width = ((available_width - gap) * 0.5).max(0.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(column_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.render_voice_profiles_import(ui),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(column_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.render_voice_advanced_cleaning(ui);
                        ui.add_space(8.0);
                        self.render_module_action_shortcuts(ui, "voice");
                    },
                );
            });
        } else {
            self.render_voice_profiles_import(ui);
            ui.add_space(8.0);
            self.render_voice_advanced_cleaning(ui);
            ui.add_space(8.0);
            self.render_module_action_shortcuts(ui, "voice");
        }
        ui.add_space(10.0);
        self.render_voice_profile_result(ui);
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
                            self.start_voice_path_open(
                                PathBuf::from(&artifact.storage_ref),
                                Some(request_id.clone()),
                                ui.ctx().clone(),
                            );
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
                    self.start_voice_comparison(ui.ctx());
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
                        self.start_voice_path_open(
                            PathBuf::from(&artifact.storage_ref),
                            None,
                            ui.ctx().clone(),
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
        if !self.voice.io.tasks.is_empty()
            || !self.voice.io.cleanup_receivers.is_empty()
            || self.voice_result_io_pending()
            || self.voice.comparison_loading
        {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }

    fn render_voice_advanced_cleaning(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(ui.visuals().window_fill())
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 4))
            .show(ui, |ui| {
                egui::CollapsingHeader::new(
                    "Nettoyer un enregistrement sans changer le timbre · outil avancé",
                )
                .default_open(false)
                .show(ui, |ui| {
                    self.render_voice_polish_import(ui);
                    self.render_voice_polish_result(ui);
                });
            });
    }
}
