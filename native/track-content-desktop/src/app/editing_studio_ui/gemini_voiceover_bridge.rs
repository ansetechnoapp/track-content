use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::super::TrackContentApp;
use super::super::egui;

const GEMINI_SCRIPT_ID: &str = "audio.gemini-tts";
const DEFAULT_MODEL: &str = "gemini-3.8-flash-tts";
const DEFAULT_MAX_CHARS_PER_CHUNK: usize = 6_000;
const TEST_TEXT_CHAR_LIMIT: usize = 1_500;
const SHOW_DRY_RUN_FOR: Duration = Duration::from_millis(1_500);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) enum GeminiVoiceoverAction {
    GenerateTest,
    GenerateNarration,
    Insert,
    Reset,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) enum GeminiVoiceoverPurpose {
    Test,
    Narration,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::app) enum GeminiVoiceoverStatus {
    #[default]
    Idle,
    Planning,
    DryRun,
    Generating,
    ReadyToInsert,
    Importing,
    Completed,
    Error,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::app) enum GeminiVoiceoverBridgePhase {
    #[default]
    Idle,
    PreparingInput,
    AwaitingDryRunPlan,
    AwaitingDryRunRun,
    ShowingDryRun,
    AwaitingGenerationPlan,
    AwaitingGenerationRun,
    VerifyingOutput,
    VerifyingInsert,
    AwaitingImport,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) enum GeminiVoiceoverVerificationKind {
    GeneratedOutput,
    ApprovedNarration,
}

pub(in crate::app) struct GeminiVoiceoverVerificationMessage {
    pub(in crate::app) kind: GeminiVoiceoverVerificationKind,
    pub(in crate::app) purpose: GeminiVoiceoverPurpose,
    pub(in crate::app) signature: String,
    pub(in crate::app) project_id: String,
    pub(in crate::app) composition_id: String,
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) output_sha256: Result<String, String>,
    pub(in crate::app) request_id: String,
    pub(in crate::app) run_id: String,
    pub(in crate::app) duration_seconds: Option<f64>,
    pub(in crate::app) chunks: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScriptRunStage {
    DryRun,
    Generation,
}

struct GeminiVoiceoverReport {
    output_path: PathBuf,
    output_sha256: String,
    duration_seconds: f64,
    chunks: usize,
}

struct GeminiVoiceoverInputMessage {
    request_id: String,
    signature: String,
    project_id: String,
    composition_id: String,
    input_sha256: String,
    result: Result<(PathBuf, PathBuf), String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct GeminiVoiceoverResult {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) signature: String,
    pub(in crate::app) request_id: String,
    pub(in crate::app) run_id: String,
    pub(in crate::app) output_sha256: String,
    pub(in crate::app) duration_seconds: Option<f64>,
    pub(in crate::app) chunks: Option<usize>,
}

#[derive(Debug)]
pub(in crate::app) struct GeminiVoiceoverBridgeState {
    pub(in crate::app) action: Option<GeminiVoiceoverAction>,
    pub(in crate::app) purpose: Option<GeminiVoiceoverPurpose>,
    pub(in crate::app) result_purpose: Option<GeminiVoiceoverPurpose>,
    pub(in crate::app) status: GeminiVoiceoverStatus,
    pub(in crate::app) phase: GeminiVoiceoverBridgePhase,
    pub(in crate::app) text: String,
    pub(in crate::app) voice: String,
    pub(in crate::app) style: String,
    pub(in crate::app) model: String,
    pub(in crate::app) max_chars_per_chunk: usize,
    pub(in crate::app) authorization: String,
    pub(in crate::app) project_id: String,
    pub(in crate::app) composition_id: String,
    pub(in crate::app) input_path: Option<PathBuf>,
    pub(in crate::app) output_path: Option<PathBuf>,
    pub(in crate::app) input_sha256: String,
    pub(in crate::app) signature: String,
    pub(in crate::app) request_id: String,
    pub(in crate::app) run_id: String,
    pub(in crate::app) result_path: Option<PathBuf>,
    pub(in crate::app) result_signature: String,
    pub(in crate::app) approved_result_signature: String,
    pub(in crate::app) approved_result_purpose: Option<GeminiVoiceoverPurpose>,
    pub(in crate::app) test_result: Option<GeminiVoiceoverResult>,
    pub(in crate::app) narration_result: Option<GeminiVoiceoverResult>,
    pub(in crate::app) notice: Option<String>,
    pub(in crate::app) error: Option<String>,
    pub(in crate::app) verification_rx: Option<Receiver<GeminiVoiceoverVerificationMessage>>,
    pub(in crate::app) verification_kind: Option<GeminiVoiceoverVerificationKind>,
    pub(in crate::app) phase_due: Option<Instant>,
    pub(in crate::app) import_previous_selected_clip_id: Option<String>,
    pub(in crate::app) dry_run_chunks: Option<usize>,
    input_write_rx: Option<Receiver<GeminiVoiceoverInputMessage>>,
    input_write_cancel: Option<Arc<AtomicBool>>,
}

impl Default for GeminiVoiceoverBridgeState {
    fn default() -> Self {
        Self {
            action: None,
            purpose: None,
            result_purpose: None,
            status: GeminiVoiceoverStatus::Idle,
            phase: GeminiVoiceoverBridgePhase::Idle,
            text: String::new(),
            voice: "Kore".to_owned(),
            style: String::new(),
            model: "gemini-3.8-flash-tts".to_owned(),
            max_chars_per_chunk: DEFAULT_MAX_CHARS_PER_CHUNK,
            authorization: String::new(),
            project_id: String::new(),
            composition_id: String::new(),
            input_path: None,
            output_path: None,
            input_sha256: String::new(),
            signature: String::new(),
            request_id: String::new(),
            run_id: String::new(),
            result_path: None,
            result_signature: String::new(),
            approved_result_signature: String::new(),
            approved_result_purpose: None,
            test_result: None,
            narration_result: None,
            notice: None,
            error: None,
            verification_rx: None,
            verification_kind: None,
            phase_due: None,
            import_previous_selected_clip_id: None,
            dry_run_chunks: None,
            input_write_rx: None,
            input_write_cancel: None,
        }
    }
}

fn validate_gemini_voice_track_target(
    composition: &crate::editing_studio::Composition,
    candidate_mode: bool,
    replacement_candidate_clip_id: Option<&str>,
) -> Result<(), String> {
    if let (true, Some(clip_id)) = (candidate_mode, replacement_candidate_clip_id) {
        let Some(clip) = composition.audio_clips.iter().find(|clip| {
            clip.clip_id == clip_id
                && clip.kind == crate::editing_studio::AudioClipKind::Voiceover
                && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                    metadata.status == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                })
        }) else {
            return Err(
                "La prise candidate à régénérer n’existe plus ou a déjà été validée.".to_owned(),
            );
        };
        let Some(track) = composition
            .tracks
            .iter()
            .find(|track| track.track_id == clip.track_id)
        else {
            return Err("La piste de la prise candidate n’existe plus.".to_owned());
        };
        if track.locked {
            return Err("La piste de la prise candidate est verrouillée.".to_owned());
        }
        return Ok(());
    }

    let voice_tracks = composition
        .tracks
        .iter()
        .filter(|track| {
            let name = track.name.to_lowercase();
            name.contains("voix") || name.contains("voice")
        })
        .collect::<Vec<_>>();
    match voice_tracks.as_slice() {
        [] if candidate_mode => Ok(()),
        [] => Err("La composition ne possède aucune piste Voix.".to_owned()),
        [track] if track.locked => {
            Err("La piste Voix est verrouillée. Déverrouille-la pour insérer.".to_owned())
        }
        [_] => Ok(()),
        _ => Err("Plusieurs pistes Voix correspondent; l’insertion est bloquée.".to_owned()),
    }
}

impl TrackContentApp {
    pub(in crate::app) fn process_gemini_voiceover_requests(&mut self, ctx: &egui::Context) {
        self.consume_gemini_voiceover_action(ctx);
        self.poll_gemini_voiceover_input_writer(ctx);
        self.advance_gemini_voiceover_workflow(ctx);
        self.poll_gemini_voiceover_verification(ctx);
        self.poll_gemini_voiceover_import(ctx);

        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        if state.phase != GeminiVoiceoverBridgePhase::Idle
            || state.verification_rx.is_some()
            || state.status == GeminiVoiceoverStatus::Importing
        {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn consume_gemini_voiceover_action(&mut self, ctx: &egui::Context) {
        let action = self
            .workspaces
            .editing_studio_ui
            .gemini_voiceover
            .action
            .take();
        match action {
            Some(GeminiVoiceoverAction::GenerateTest) => {
                self.start_gemini_voiceover_generation(GeminiVoiceoverPurpose::Test, ctx);
            }
            Some(GeminiVoiceoverAction::GenerateNarration) => {
                self.start_gemini_voiceover_generation(GeminiVoiceoverPurpose::Narration, ctx);
            }
            Some(GeminiVoiceoverAction::Insert) => self.start_gemini_voiceover_insert(ctx),
            Some(GeminiVoiceoverAction::Reset) => self.reset_gemini_voiceover_workflow(),
            None => {}
        }
    }

    fn reset_gemini_voiceover_workflow(&mut self) {
        if let Some(run) = self.scripts.run.as_ref().filter(|run| {
            run.get("scriptId").and_then(Value::as_str) == Some(GEMINI_SCRIPT_ID)
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
            let project_id = run
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !run_id.is_empty() && !project_id.is_empty() {
                self.send_script_request(
                    "scripts.cancel",
                    "cancel",
                    json!({ "run_id": run_id, "project_id": project_id }),
                );
            }
        }
        if self
            .scripts
            .pending_approval
            .as_ref()
            .is_some_and(|payload| {
                payload.get("script_id").and_then(Value::as_str) == Some(GEMINI_SCRIPT_ID)
            })
        {
            self.clear_pending_script_approval();
        }

        if let Some(cancel) = self
            .workspaces
            .editing_studio_ui
            .gemini_voiceover
            .input_write_cancel
            .as_ref()
        {
            cancel.store(true, Ordering::Release);
        }
        let input_cleanup_error = self
            .workspaces
            .editing_studio_ui
            .gemini_voiceover
            .input_path
            .take()
            .and_then(|path| cleanup_gemini_temporary_input_async(path).err());
        let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
        state.action = None;
        state.purpose = None;
        state.result_purpose = None;
        state.status = GeminiVoiceoverStatus::Idle;
        state.phase = GeminiVoiceoverBridgePhase::Idle;
        state.output_path = None;
        state.input_sha256.clear();
        state.signature.clear();
        state.request_id.clear();
        state.run_id.clear();
        state.result_path = None;
        state.result_signature.clear();
        state.approved_result_signature.clear();
        state.approved_result_purpose = None;
        state.test_result = None;
        state.narration_result = None;
        state.notice = None;
        state.error = input_cleanup_error.map(|error| {
            format!("La réinitialisation n’a pas pu supprimer le texte temporaire Gemini : {error}")
        });
        state.verification_rx = None;
        state.verification_kind = None;
        state.phase_due = None;
        state.import_previous_selected_clip_id = None;
        state.dry_run_chunks = None;
        state.input_write_rx = None;
        state.input_write_cancel = None;
    }

    fn start_gemini_voiceover_generation(
        &mut self,
        purpose: GeminiVoiceoverPurpose,
        ctx: &egui::Context,
    ) {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        if state.phase != GeminiVoiceoverBridgePhase::Idle
            || state.verification_rx.is_some()
            || state.status == GeminiVoiceoverStatus::Importing
        {
            return;
        }
        if matches!(
            self.workspaces.editing_studio_ui.audio_tts_status,
            super::super::app_state::AudioTtsStatus::Preflight
                | super::super::app_state::AudioTtsStatus::Generating
        ) {
            self.fail_gemini_voiceover(
                "Une génération Edge TTS est en cours. Termine-la avant de lancer Google Gemini."
                    .to_owned(),
            );
            return;
        }

        let signature = match self.current_gemini_voiceover_signature() {
            Ok(signature) => signature,
            Err(error) => {
                self.fail_gemini_voiceover(error);
                return;
            }
        };
        if self.scripts.bridge.is_none() {
            self.fail_gemini_voiceover(
                "Le moteur des scripts agents n’est pas disponible dans cette installation."
                    .to_owned(),
            );
            return;
        }
        if !self
            .scripts
            .catalog
            .iter()
            .any(|script| script.get("id").and_then(Value::as_str) == Some(GEMINI_SCRIPT_ID))
        {
            self.fail_gemini_voiceover("Le catalogue de scripts Gemini n’est pas encore disponible. Réessaie après son chargement.".to_owned());
            return;
        }
        if self.scripts.plan_pending
            || self.scripts.pending_approval.is_some()
            || self.scripts.run.as_ref().is_some_and(|run| {
                run.get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            })
        {
            self.fail_gemini_voiceover(
                "Une autre opération Scripts agents est en cours. Termine-la puis relance Gemini."
                    .to_owned(),
            );
            return;
        }

        let generation_context = match self.gemini_voiceover_context() {
            Ok(context) => context,
            Err(error) => {
                self.fail_gemini_voiceover(error);
                return;
            }
        };
        let composition = &self.workspaces.editing_studio.composition;
        if composition.read_only()
            || composition.loading
            || composition.saving
            || composition.media_import_pending()
        {
            self.fail_gemini_voiceover(
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours avant de générer la voix.".to_owned(),
            );
            return;
        }
        let direct_candidate_mode = self.workspaces.editing_studio_ui.audio_tts_candidate_mode
            && self
                .workspaces
                .editing_studio_ui
                .audio_tts_project_result
                .is_none();
        if purpose == GeminiVoiceoverPurpose::Narration
            && !direct_candidate_mode
            && !self.gemini_voiceover_test_approval_matches(&signature)
        {
            self.fail_gemini_voiceover(
                "Écoute et valide d’abord l’essai produit avec ce même texte, cette voix, ce style, ce modèle et cette composition."
                    .to_owned(),
            );
            return;
        }

        let text = self
            .workspaces
            .editing_studio_ui
            .gemini_voiceover
            .text
            .clone();
        let input_text = match purpose {
            GeminiVoiceoverPurpose::Test => {
                text.chars().take(TEST_TEXT_CHAR_LIMIT).collect::<String>()
            }
            GeminiVoiceoverPurpose::Narration => text.clone(),
        };
        if input_text.trim().is_empty() {
            self.fail_gemini_voiceover("Le texte à lire est vide.".to_owned());
            return;
        }
        if input_text.len() > 512 * 1024 {
            self.fail_gemini_voiceover(
                "Le texte complet dépasse la limite de 512 Kio du runner Gemini.".to_owned(),
            );
            return;
        }

        let request_id = uuid::Uuid::new_v4().to_string();
        let input_bytes = input_text.into_bytes();
        let input_sha256 = format!("{:x}", Sha256::digest(&input_bytes));
        // A rendezvous channel makes the temporary file's ownership explicit:
        // if Reset drops the receiver before it accepts the path, send fails
        // and the worker removes the file itself.
        let (tx, rx) = mpsc::sync_channel(0);
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            state.purpose = Some(purpose);
            state.status = GeminiVoiceoverStatus::Planning;
            state.phase = GeminiVoiceoverBridgePhase::PreparingInput;
            state.input_path = None;
            state.output_path = None;
            state.input_sha256 = input_sha256;
            state.signature = signature.clone();
            state.request_id = request_id.clone();
            state.run_id.clear();
            state.result_path = None;
            state.result_purpose = None;
            state.result_signature.clear();
            if purpose == GeminiVoiceoverPurpose::Test {
                state.approved_result_signature.clear();
                state.approved_result_purpose = None;
                state.test_result = None;
            }
            state.narration_result = None;
            state.notice = Some(match purpose {
                GeminiVoiceoverPurpose::Test => {
                    "Précontrôle de l’essai Gemini sans appel réseau…".to_owned()
                }
                GeminiVoiceoverPurpose::Narration => {
                    "Précontrôle de la narration Gemini sans appel réseau…".to_owned()
                }
            });
            state.error = None;
            state.phase_due = None;
            state.dry_run_chunks = None;
            state.input_write_rx = Some(rx);
            state.input_write_cancel = Some(cancel.clone());
        }

        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        let context_still_matches = self.current_gemini_voiceover_signature().ok().as_deref()
            == Some(signature.as_str())
            && self.gemini_voiceover_context().ok().as_ref() == Some(&generation_context)
            && state.request_id == request_id
            && state.signature == signature;
        if !context_still_matches {
            cancel.store(true, Ordering::Release);
            self.fail_gemini_voiceover(
                "Le texte, le projet ou la composition a changé avant l’écriture du texte temporaire; aucun plan Gemini n’a été lancé.".to_owned(),
            );
            return;
        }

        let worker_ctx = ctx.clone();
        let worker_request_id = request_id.clone();
        let worker_signature = signature.clone();
        let worker_project_id = generation_context.0.clone();
        let worker_composition_id = generation_context.1.clone();
        let worker_input_sha256 = self
            .workspaces
            .editing_studio_ui
            .gemini_voiceover
            .input_sha256
            .clone();
        let worker_cancel = cancel.clone();
        let spawn = thread::Builder::new()
            .name("gemini-tts-input-write".to_owned())
            .spawn(move || {
                let result = if worker_cancel.load(Ordering::Acquire) {
                    Err("La préparation temporaire Gemini a été annulée.".to_owned())
                } else {
                    match write_gemini_temporary_inputs(&worker_request_id, &input_bytes) {
                        Ok(paths) if worker_cancel.load(Ordering::Acquire) => {
                            let _ = fs::remove_file(&paths.0);
                            Err("La préparation temporaire Gemini a été annulée.".to_owned())
                        }
                        result => result,
                    }
                };
                let message = GeminiVoiceoverInputMessage {
                    request_id: worker_request_id,
                    signature: worker_signature,
                    project_id: worker_project_id,
                    composition_id: worker_composition_id,
                    input_sha256: worker_input_sha256,
                    result,
                };
                if let Err(send_error) = tx.send(message) {
                    if let Ok((input_path, _)) = send_error.0.result {
                        let _ = fs::remove_file(input_path);
                    }
                }
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawn {
            cancel.store(true, Ordering::Release);
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            state.input_write_rx = None;
            state.input_write_cancel = None;
            self.fail_gemini_voiceover(format!(
                "Impossible de démarrer le worker d’écriture Gemini : {error}"
            ));
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn poll_gemini_voiceover_input_writer(&mut self, ctx: &egui::Context) {
        let response = {
            let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
            if state.phase != GeminiVoiceoverBridgePhase::PreparingInput {
                return;
            }
            state.input_write_rx.as_ref().map(Receiver::try_recv)
        };
        let message = match response {
            Some(Ok(message)) => message,
            Some(Err(TryRecvError::Empty)) => {
                ctx.request_repaint_after(Duration::from_millis(80));
                return;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.fail_gemini_voiceover(
                    "Le worker d’écriture Gemini s’est arrêté sans retourner de résultat."
                        .to_owned(),
                );
                return;
            }
            None => {
                self.fail_gemini_voiceover(
                    "Le canal du worker d’écriture Gemini est absent.".to_owned(),
                );
                return;
            }
        };
        {
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            state.input_write_rx = None;
            state.input_write_cancel = None;
        }
        let request_matches = {
            let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
            state.request_id == message.request_id
                && state.signature == message.signature
                && state.input_sha256 == message.input_sha256
        };
        let signature_matches = self.current_gemini_voiceover_signature().ok().as_deref()
            == Some(message.signature.as_str());
        let context_matches =
            self.gemini_voiceover_context()
                .ok()
                .is_some_and(|(project_id, composition_id)| {
                    project_id == message.project_id && composition_id == message.composition_id
                });
        if !request_matches || !signature_matches || !context_matches {
            if let Ok((input_path, _)) = &message.result {
                if let Err(cleanup_error) = cleanup_gemini_temporary_input_async(input_path.clone())
                {
                    self.fail_gemini_voiceover(format!(
                        "Le contexte Gemini a changé pendant l’écriture; aucun plan n’a été lancé. Le nettoyage temporaire n’a pas démarré : {cleanup_error}"
                    ));
                    return;
                }
            }
            self.fail_gemini_voiceover(
                "Le texte, le projet, la composition ou la requête a changé pendant l’écriture temporaire; aucun plan Gemini n’a été lancé.".to_owned(),
            );
            return;
        }
        match message.result {
            Ok((input_path, output_path)) => {
                {
                    let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
                    state.input_path = Some(input_path);
                    state.output_path = Some(output_path);
                    state.phase = GeminiVoiceoverBridgePhase::AwaitingDryRunPlan;
                }
                if self.current_gemini_voiceover_signature().ok().as_deref()
                    != Some(message.signature.as_str())
                    || self.gemini_voiceover_context().ok().is_none_or(
                        |(project_id, composition_id)| {
                            project_id != message.project_id
                                || composition_id != message.composition_id
                        },
                    )
                    || self
                        .workspaces
                        .editing_studio_ui
                        .gemini_voiceover
                        .request_id
                        != message.request_id
                {
                    let input_path = self
                        .workspaces
                        .editing_studio_ui
                        .gemini_voiceover
                        .input_path
                        .take();
                    if let Some(input_path) = input_path {
                        if let Err(error) = cleanup_gemini_temporary_input_async(input_path) {
                            self.fail_gemini_voiceover(format!(
                                "Le contexte Gemini a changé avant le plan; aucun script n’a été lancé. Le nettoyage temporaire n’a pas démarré : {error}"
                            ));
                            return;
                        }
                    }
                    self.fail_gemini_voiceover(
                        "Le contexte Gemini a changé avant le plan; aucun script n’a été lancé."
                            .to_owned(),
                    );
                    return;
                }
                let scripts_busy = self.scripts.plan_pending
                    || self.scripts.pending_approval.is_some()
                    || self.scripts.run.as_ref().is_some_and(|run| {
                        run.get("status")
                            .and_then(Value::as_str)
                            .is_some_and(|status| matches!(status, "queued" | "running"))
                    });
                if scripts_busy {
                    let input_path = self
                        .workspaces
                        .editing_studio_ui
                        .gemini_voiceover
                        .input_path
                        .take();
                    let cleanup_error = input_path
                        .and_then(|path| cleanup_gemini_temporary_input_async(path).err());
                    let mut error = "Une autre opération Scripts agents a démarré pendant la préparation Gemini; aucun plan Gemini n’a été lancé.".to_owned();
                    if let Some(cleanup_error) = cleanup_error {
                        error.push_str(&format!(
                            " Le nettoyage temporaire n’a pas démarré : {cleanup_error}"
                        ));
                    }
                    self.fail_gemini_voiceover(error);
                    return;
                }
                self.prepare_gemini_script_inputs(true);
                if !self.launch_gemini_script_plan(ScriptRunStage::DryRun) {
                    ctx.request_repaint();
                }
            }
            Err(error) => self.fail_gemini_voiceover(error),
        }
    }

    fn current_gemini_voiceover_signature(&self) -> Result<String, String> {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        let text = state.text.as_str();
        if text.trim().is_empty() {
            return Err("Le texte de narration est vide.".to_owned());
        }
        if state.voice.trim().is_empty() {
            return Err("Choisis une voix Gemini.".to_owned());
        }
        if state.style.chars().count() > 500 {
            return Err("La consigne de style dépasse 500 caractères.".to_owned());
        }
        let authorization = state.authorization.as_str();
        if !matches!(authorization, "demande-explicite" | "permission-explicite") {
            return Err(
                "L’action Gemini exige une demande ou une permission explicite.".to_owned(),
            );
        }
        if state.max_chars_per_chunk < 200 || state.max_chars_per_chunk > 20_000 {
            return Err(
                "La taille de morceau doit être entre 200 et 20 000 caractères.".to_owned(),
            );
        }
        let context = self.gemini_voiceover_context()?;
        let signature_payload = json!({
            "text": text,
            "voice": state.voice,
            "style": state.style.trim(),
            "model": if state.model.trim().is_empty() { DEFAULT_MODEL } else { state.model.as_str() },
            "maxCharsPerChunk": state.max_chars_per_chunk,
            "authorization": authorization,
            "projectId": context.0,
            "compositionId": context.1,
        });
        let bytes = serde_json::to_vec(&signature_payload)
            .map_err(|error| format!("La signature Gemini n’a pas pu être calculée : {error}"))?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }

    fn gemini_voiceover_context(&self) -> Result<(String, String), String> {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        let project_id = self.shell.project_id.trim();
        if project_id.is_empty() || state.project_id != project_id {
            return Err(
                "Le projet actif a changé depuis la préparation de la voix Gemini.".to_owned(),
            );
        }
        let Some(composition) = self.workspaces.editing_studio.composition.active.as_ref() else {
            return Err("Aucune composition active n’est sélectionnée.".to_owned());
        };
        if composition.project_id != project_id
            || composition.composition_id != state.composition_id
            || state.composition_id.trim().is_empty()
        {
            return Err(
                "Le projet ou la composition active a changé depuis la préparation Gemini."
                    .to_owned(),
            );
        }
        Ok((project_id.to_owned(), composition.composition_id.clone()))
    }

    fn validate_gemini_voiceover_context(&self) -> Result<(), String> {
        let workspace = &self.workspaces.editing_studio.composition;
        if workspace.read_only() {
            return Err(
                "Le montage est en lecture seule; la voix Gemini ne peut pas être ajoutée."
                    .to_owned(),
            );
        }
        if workspace.loading || workspace.saving || workspace.media_import_pending() {
            return Err(
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours."
                    .to_owned(),
            );
        }
        let Some(composition) = workspace.active.as_ref() else {
            return Err("Aucune composition active n’est sélectionnée.".to_owned());
        };
        let candidate_mode = self.workspaces.editing_studio_ui.audio_tts_candidate_mode
            && self
                .workspaces
                .editing_studio_ui
                .audio_tts_project_result
                .is_none();
        let replacement_candidate_clip_id = self
            .workspaces
            .editing_studio_ui
            .audio_tts_candidate_replace_clip_id
            .as_deref();
        if candidate_mode && replacement_candidate_clip_id.is_some() {
            let clip_id = replacement_candidate_clip_id.expect("checked above");
            let Some(clip) = composition.audio_clips.iter().find(|clip| {
                clip.clip_id == clip_id
                    && clip.kind == crate::editing_studio::AudioClipKind::Voiceover
                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status
                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                    })
            }) else {
                return Err(
                    "La prise candidate à régénérer n’existe plus ou a déjà été validée."
                        .to_owned(),
                );
            };
            let Some(track) = composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
            else {
                return Err("La piste de la prise candidate n’existe plus.".to_owned());
            };
            if track.locked {
                return Err("La piste de la prise candidate est verrouillée.".to_owned());
            }
            return Ok(());
        }
        validate_gemini_voice_track_target(
            composition,
            candidate_mode,
            replacement_candidate_clip_id,
        )
    }

    fn gemini_voiceover_test_approval_matches(&self, signature: &str) -> bool {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        state.approved_result_purpose == Some(GeminiVoiceoverPurpose::Test)
            && state.approved_result_signature == signature
            && state
                .test_result
                .as_ref()
                .is_some_and(|result| result.signature == signature)
            && self.gemini_voiceover_context().is_ok()
    }

    fn prepare_gemini_script_inputs(&mut self, dry_run: bool) {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        let mut inputs = BTreeMap::new();
        if let Some(input_path) = &state.input_path {
            inputs.insert("inputText".to_owned(), input_path.display().to_string());
        }
        inputs.insert("inputSha256".to_owned(), state.input_sha256.clone());
        if let Some(output_path) = &state.output_path {
            inputs.insert("outputWav".to_owned(), output_path.display().to_string());
        }
        inputs.insert("voice".to_owned(), state.voice.clone());
        inputs.insert("authorization".to_owned(), state.authorization.clone());
        inputs.insert("dryRun".to_owned(), dry_run.to_string());
        inputs.insert("model".to_owned(), state.model.clone());
        inputs.insert(
            "maxCharsPerChunk".to_owned(),
            state.max_chars_per_chunk.to_string(),
        );
        inputs.insert("style".to_owned(), state.style.trim().to_owned());

        self.shell.module_action_id = GEMINI_SCRIPT_ID.to_owned();
        self.scripts.selected_id = GEMINI_SCRIPT_ID.to_owned();
        self.scripts.inputs = inputs;
        self.scripts.plan = None;
        self.scripts.plan_pending = self.scripts.bridge.is_some();
        self.scripts.plan_project_id = self.shell.project_id.clone();
        self.scripts.run = None;
        self.scripts.stage = 1;
        self.clear_pending_script_approval();
        self.shell.error = None;
    }

    fn launch_gemini_script_plan(&mut self, stage: ScriptRunStage) -> bool {
        let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
        let project_id = if self.shell.project_id.is_empty() {
            "desktop-global".to_owned()
        } else {
            self.shell.project_id.clone()
        };
        state.phase = match stage {
            ScriptRunStage::DryRun => GeminiVoiceoverBridgePhase::AwaitingDryRunPlan,
            ScriptRunStage::Generation => GeminiVoiceoverBridgePhase::AwaitingGenerationPlan,
        };
        state.status = GeminiVoiceoverStatus::Planning;
        let inputs = gemini_script_inputs_json(&self.scripts.inputs);
        let sent = self.send_script_request(
            "scripts.plan",
            "plan",
            json!({
                "script_id": GEMINI_SCRIPT_ID,
                "project_id": project_id,
                "inputs": inputs,
            }),
        );
        if sent {
            true
        } else {
            self.fail_gemini_voiceover(self.shell.error.clone().unwrap_or_else(|| {
                "Le précontrôle du script Gemini n’a pas pu démarrer.".to_owned()
            }));
            false
        }
    }

    fn advance_gemini_voiceover_workflow(&mut self, ctx: &egui::Context) {
        let phase = self.workspaces.editing_studio_ui.gemini_voiceover.phase;
        match phase {
            GeminiVoiceoverBridgePhase::Idle
            | GeminiVoiceoverBridgePhase::PreparingInput
            | GeminiVoiceoverBridgePhase::VerifyingOutput
            | GeminiVoiceoverBridgePhase::VerifyingInsert
            | GeminiVoiceoverBridgePhase::AwaitingImport => {}
            GeminiVoiceoverBridgePhase::AwaitingDryRunPlan => {
                self.advance_gemini_script_plan(ScriptRunStage::DryRun);
            }
            GeminiVoiceoverBridgePhase::AwaitingGenerationPlan => {
                self.advance_gemini_script_plan(ScriptRunStage::Generation);
            }
            GeminiVoiceoverBridgePhase::AwaitingDryRunRun => {
                self.advance_gemini_script_run(ScriptRunStage::DryRun, ctx);
            }
            GeminiVoiceoverBridgePhase::AwaitingGenerationRun => {
                self.advance_gemini_script_run(ScriptRunStage::Generation, ctx);
            }
            GeminiVoiceoverBridgePhase::ShowingDryRun => {
                let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
                let still_current = self.current_gemini_voiceover_signature().ok().as_deref()
                    == Some(state.signature.as_str())
                    && self.gemini_voiceover_context().is_ok()
                    && self.scripts.selected_id == GEMINI_SCRIPT_ID
                    && !state.run_id.is_empty()
                    && self.scripts.run.as_ref().is_some_and(|run| {
                        run.get("runId").and_then(Value::as_str) == Some(state.run_id.as_str())
                            && matches!(
                                run.get("status").and_then(Value::as_str),
                                Some("completed" | "succeeded")
                            )
                            && run.pointer("/inputs/dryRun").and_then(Value::as_str) == Some("true")
                    });
                if !still_current {
                    self.fail_gemini_voiceover(
                        "Le texte ou le contexte a changé après le précontrôle; relance la demande Gemini.".to_owned(),
                    );
                    return;
                }
                if state.phase_due.is_some_and(|due| Instant::now() >= due) {
                    self.workspaces.editing_studio_ui.gemini_voiceover.phase_due = None;
                    self.prepare_gemini_script_inputs(false);
                    self.launch_gemini_script_plan(ScriptRunStage::Generation);
                    if let Some(notice) = self
                        .workspaces
                        .editing_studio_ui
                        .gemini_voiceover
                        .notice
                        .as_mut()
                    {
                        *notice = "Précontrôle terminé; synthèse Gemini en cours…".to_owned();
                    }
                    ctx.request_repaint();
                }
            }
        }
        if self.workspaces.editing_studio_ui.gemini_voiceover.status
            == GeminiVoiceoverStatus::Planning
            && !self.scripts.plan_pending
            && self.scripts.plan.is_none()
            && matches!(
                self.workspaces.editing_studio_ui.gemini_voiceover.phase,
                GeminiVoiceoverBridgePhase::AwaitingDryRunPlan
                    | GeminiVoiceoverBridgePhase::AwaitingGenerationPlan
            )
        {
            let error =
                self.shell.error.clone().unwrap_or_else(|| {
                    "Le plan Gemini n’a pas été retourné par le moteur.".to_owned()
                });
            self.fail_gemini_voiceover(error);
        }
        if self
            .workspaces
            .editing_studio_ui
            .gemini_voiceover
            .phase_due
            .is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn advance_gemini_script_plan(&mut self, stage: ScriptRunStage) {
        let expected_phase = match stage {
            ScriptRunStage::DryRun => GeminiVoiceoverBridgePhase::AwaitingDryRunPlan,
            ScriptRunStage::Generation => GeminiVoiceoverBridgePhase::AwaitingGenerationPlan,
        };
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        if state.phase != expected_phase || self.scripts.plan_pending {
            return;
        }
        if self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(GEMINI_SCRIPT_ID)
                && self.scripts.plan_project_id == state.project_id
                && plan.get("resolved_inputs")
                    == Some(&gemini_script_inputs_json(&self.scripts.inputs))
                && self.script_plan_matches_selection()
        }) {
            let expected_signature = state.signature.clone();
            if self.current_gemini_voiceover_signature().ok().as_deref()
                != Some(expected_signature.as_str())
                || self.gemini_voiceover_context().is_err()
            {
                self.fail_gemini_voiceover(
                    "Le texte, la voix ou le contexte a changé après le plan; relance la demande Gemini.".to_owned(),
                );
                return;
            }
            if self.script_requires_approval() {
                self.launch_gemini_script_approval(stage);
            } else {
                self.launch_gemini_script_run(stage);
            }
        } else if !self.scripts.plan_pending && self.scripts.plan.is_some() {
            self.fail_gemini_voiceover(
                "Le plan de script Gemini ne correspond pas au projet et aux entrées préparés."
                    .to_owned(),
            );
        }
    }

    fn launch_gemini_script_approval(&mut self, stage: ScriptRunStage) {
        let payload = json!({
            "script_id": GEMINI_SCRIPT_ID,
            "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
            "inputs": gemini_script_inputs_json(&self.scripts.inputs),
        });
        self.scripts.pending_approval = Some(payload.clone());
        self.scripts.write_confirmed = true;
        self.scripts.stage = 2;
        let sent = self.send_script_request("scripts.approve", "approve", payload);
        if sent {
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            state.phase = match stage {
                ScriptRunStage::DryRun => GeminiVoiceoverBridgePhase::AwaitingDryRunRun,
                ScriptRunStage::Generation => GeminiVoiceoverBridgePhase::AwaitingGenerationRun,
            };
            state.status = match stage {
                ScriptRunStage::DryRun => GeminiVoiceoverStatus::DryRun,
                ScriptRunStage::Generation => GeminiVoiceoverStatus::Generating,
            };
        } else {
            self.fail_gemini_voiceover(self.shell.error.clone().unwrap_or_else(|| {
                "La confirmation du script Gemini n’a pas pu démarrer.".to_owned()
            }));
        }
    }

    fn launch_gemini_script_run(&mut self, stage: ScriptRunStage) {
        let payload = json!({
            "script_id": GEMINI_SCRIPT_ID,
            "project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() },
            "inputs": gemini_script_inputs_json(&self.scripts.inputs),
        });
        let sent = self.send_script_request("scripts.run", "run", payload);
        if sent {
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            state.phase = match stage {
                ScriptRunStage::DryRun => GeminiVoiceoverBridgePhase::AwaitingDryRunRun,
                ScriptRunStage::Generation => GeminiVoiceoverBridgePhase::AwaitingGenerationRun,
            };
            state.status = match stage {
                ScriptRunStage::DryRun => GeminiVoiceoverStatus::DryRun,
                ScriptRunStage::Generation => GeminiVoiceoverStatus::Generating,
            };
        } else {
            self.fail_gemini_voiceover(
                self.shell.error.clone().unwrap_or_else(|| {
                    "Le script Gemini n’a pas été transmis au moteur.".to_owned()
                }),
            );
        }
    }

    fn advance_gemini_script_run(&mut self, stage: ScriptRunStage, ctx: &egui::Context) {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        let expected_dry_run = stage == ScriptRunStage::DryRun;
        let expected_inputs = gemini_script_inputs_json(&self.scripts.inputs);
        let Some(run) = self
            .scripts
            .run
            .as_ref()
            .filter(|run| {
                run.get("scriptId").and_then(Value::as_str) == Some(GEMINI_SCRIPT_ID)
                    && run.get("projectId").and_then(Value::as_str)
                        == Some(state.project_id.as_str())
                    && run.get("inputs") == Some(&expected_inputs)
                    && run.pointer("/inputs/dryRun").and_then(Value::as_str)
                        == Some(if expected_dry_run { "true" } else { "false" })
            })
            .cloned()
        else {
            if self.scripts.pending_approval.is_none()
                && self.scripts.pending_approval_request_id.is_none()
                && self.shell.error.is_some()
            {
                self.fail_gemini_voiceover(
                    self.shell
                        .error
                        .clone()
                        .unwrap_or_else(|| "La confirmation Gemini a été annulée.".to_owned()),
                );
            }
            return;
        };
        let run_status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if !run_id.is_empty() {
            self.workspaces.editing_studio_ui.gemini_voiceover.run_id = run_id;
        }
        if matches!(run_status, "queued" | "running") {
            return;
        }
        if run_status != "completed" && run_status != "succeeded" {
            let error = run
                .get("error")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| "Le run du script Gemini n’a pas abouti.".to_owned());
            self.fail_gemini_voiceover(error);
            return;
        }
        let report = match parse_gemini_report(&run, expected_dry_run) {
            Ok(report) => report,
            Err(error) => {
                self.fail_gemini_voiceover(error);
                return;
            }
        };
        match stage {
            ScriptRunStage::DryRun => {
                if report.chunks == 0 {
                    self.fail_gemini_voiceover(
                        "Le précontrôle Gemini n’a trouvé aucun morceau à synthétiser.".to_owned(),
                    );
                    return;
                }
                let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
                state.dry_run_chunks = Some(report.chunks);
                state.status = GeminiVoiceoverStatus::DryRun;
                state.notice = Some(format!(
                    "Précontrôle sans appel réseau : {} morceau(x). La synthèse démarre ensuite…",
                    report.chunks
                ));
                state.phase = GeminiVoiceoverBridgePhase::ShowingDryRun;
                state.phase_due = Some(Instant::now() + SHOW_DRY_RUN_FOR);
                ctx.request_repaint_after(SHOW_DRY_RUN_FOR);
            }
            ScriptRunStage::Generation => {
                let Some(output_path) = self
                    .workspaces
                    .editing_studio_ui
                    .gemini_voiceover
                    .output_path
                    .clone()
                else {
                    self.fail_gemini_voiceover(
                        "Le chemin du WAV temporaire est absent.".to_owned(),
                    );
                    return;
                };
                if report.output_path != output_path
                    || report.duration_seconds <= 0.0
                    || report.output_sha256.len() != 64
                {
                    self.fail_gemini_voiceover(
                        "Le rapport du script Gemini ne correspond pas au WAV attendu.".to_owned(),
                    );
                    return;
                }
                let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
                state.phase = GeminiVoiceoverBridgePhase::VerifyingOutput;
                state.status = GeminiVoiceoverStatus::Generating;
                state.notice =
                    Some("Vérification du WAV Gemini avant de le proposer à l’écoute…".to_owned());
                if !spawn_gemini_wav_verification(
                    state,
                    GeminiVoiceoverVerificationKind::GeneratedOutput,
                    report,
                ) {
                    self.fail_gemini_voiceover(
                        "La vérification du WAV Gemini n’a pas pu démarrer.".to_owned(),
                    );
                }
            }
        }
    }

    fn poll_gemini_voiceover_verification(&mut self, ctx: &egui::Context) {
        let result = {
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            let Some(rx) = state.verification_rx.as_ref() else {
                return;
            };
            match rx.try_recv() {
                Ok(result) => {
                    state.verification_rx = None;
                    state.verification_kind = None;
                    Some(result)
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(80));
                    None
                }
                Err(TryRecvError::Disconnected) => {
                    state.verification_rx = None;
                    state.verification_kind = None;
                    Some(GeminiVoiceoverVerificationMessage {
                        kind: GeminiVoiceoverVerificationKind::GeneratedOutput,
                        purpose: state.purpose.unwrap_or(GeminiVoiceoverPurpose::Test),
                        signature: state.signature.clone(),
                        project_id: state.project_id.clone(),
                        composition_id: state.composition_id.clone(),
                        path: state.output_path.clone().unwrap_or_default(),
                        output_sha256: Err("Le worker de vérification WAV s’est arrêté.".to_owned()),
                        request_id: state.request_id.clone(),
                        run_id: state.run_id.clone(),
                        duration_seconds: None,
                        chunks: None,
                    })
                }
            }
        };
        let Some(result) = result else { return };
        let current_signature = self.current_gemini_voiceover_signature().ok();
        let context_matches =
            self.gemini_voiceover_context()
                .ok()
                .is_some_and(|(project_id, composition_id)| {
                    project_id == result.project_id && composition_id == result.composition_id
                });
        if current_signature.as_deref() != Some(result.signature.as_str()) || !context_matches {
            self.fail_gemini_voiceover("Le contexte a changé pendant la vérification du WAV Gemini; le résultat est écarté.".to_owned());
            return;
        }
        let sha256 = match result.output_sha256.clone() {
            Ok(sha256) => sha256,
            Err(error) => {
                self.fail_gemini_voiceover(error);
                return;
            }
        };
        match result.kind {
            GeminiVoiceoverVerificationKind::GeneratedOutput => {
                let output = GeminiVoiceoverResult {
                    path: result.path.clone(),
                    signature: result.signature.clone(),
                    request_id: result.request_id.clone(),
                    run_id: result.run_id.clone(),
                    output_sha256: sha256,
                    duration_seconds: result.duration_seconds,
                    chunks: result.chunks,
                };
                let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
                match result.purpose {
                    GeminiVoiceoverPurpose::Test => state.test_result = Some(output),
                    GeminiVoiceoverPurpose::Narration => state.narration_result = Some(output),
                }
                state.result_path = Some(result.path);
                state.result_signature = result.signature;
                state.result_purpose = Some(result.purpose);
                state.status = GeminiVoiceoverStatus::ReadyToInsert;
                state.phase = GeminiVoiceoverBridgePhase::Idle;
                state.phase_due = None;
                state.notice = Some(match result.purpose {
                    GeminiVoiceoverPurpose::Test => "Essai prêt à écouter. Valide-le après écoute pour autoriser la narration complète.".to_owned(),
                    GeminiVoiceoverPurpose::Narration if self.workspaces.editing_studio_ui.audio_tts_candidate_mode => "Narration vérifiée. Dépôt de la prise candidate sur la timeline…".to_owned(),
                    GeminiVoiceoverPurpose::Narration => "Narration prête à écouter. Valide son insertion après écoute complète.".to_owned(),
                });
                if result.purpose == GeminiVoiceoverPurpose::Narration
                    && self.workspaces.editing_studio_ui.audio_tts_candidate_mode
                {
                    state.action = Some(GeminiVoiceoverAction::Insert);
                }
                state.error = None;
                state.input_path = None;
            }
            GeminiVoiceoverVerificationKind::ApprovedNarration => {
                self.import_verified_gemini_voiceover(ctx, result);
            }
        }
    }

    fn start_gemini_voiceover_insert(&mut self, ctx: &egui::Context) {
        let signature = match self.current_gemini_voiceover_signature() {
            Ok(signature) => signature,
            Err(error) => {
                self.fail_gemini_voiceover(error);
                return;
            }
        };
        if let Err(error) = self.validate_gemini_voiceover_context() {
            self.fail_gemini_voiceover(error);
            return;
        }
        let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
        let Some(result) = state.narration_result.clone() else {
            self.fail_gemini_voiceover(
                "Génère et écoute d’abord la narration complète avant l’insertion.".to_owned(),
            );
            return;
        };
        let candidate_mode = self.workspaces.editing_studio_ui.audio_tts_candidate_mode
            && self
                .workspaces
                .editing_studio_ui
                .audio_tts_project_result
                .is_none();
        if candidate_mode {
            if state.result_purpose != Some(GeminiVoiceoverPurpose::Narration)
                || state.result_signature != signature
                || result.signature != signature
                || state.status != GeminiVoiceoverStatus::ReadyToInsert
            {
                self.fail_gemini_voiceover(
                    "La narration Gemini ne correspond plus à la demande de génération.".to_owned(),
                );
                return;
            }
            if state.phase != GeminiVoiceoverBridgePhase::Idle || state.verification_rx.is_some() {
                return;
            }
            let replacement_clip_id = self
                .workspaces
                .editing_studio_ui
                .audio_tts_candidate_replace_clip_id
                .clone();
            let take = replacement_clip_id
                .as_deref()
                .and_then(|clip_id| {
                    self.workspaces
                        .editing_studio
                        .composition
                        .active
                        .as_ref()?
                        .audio_clips
                        .iter()
                        .find(|clip| clip.clip_id == clip_id)?
                        .voiceover_generation
                        .as_ref()
                        .map(|metadata| metadata.take.saturating_add(1))
                })
                .unwrap_or(1);
            let metadata = crate::editing_studio::VoiceoverGenerationMetadata {
                status: crate::editing_studio::VoiceoverCandidateStatus::Candidate,
                provider: crate::editing_studio::VoiceoverProvider::Gemini,
                source_text: state.text.clone(),
                voice: state.voice.clone(),
                language: "auto".into(),
                take,
                generation_id: result.request_id.clone(),
                settings: json!({
                    "model": state.model,
                    "style": state.style,
                    "language": "auto",
                    "maxCharsPerChunk": state.max_chars_per_chunk,
                    "authorization": state.authorization,
                }),
            };
            let previous_selected_clip_id = self
                .workspaces
                .editing_studio
                .composition
                .selected_clip_id
                .clone();
            match self
                .workspaces
                .editing_studio
                .composition
                .import_voiceover_candidate(
                    result.path.clone(),
                    &state.project_id,
                    &state.composition_id,
                    metadata,
                    replacement_clip_id,
                    Some(&result.output_sha256),
                    ctx,
                ) {
                Ok(()) => {
                    state.phase = GeminiVoiceoverBridgePhase::AwaitingImport;
                    state.status = GeminiVoiceoverStatus::Importing;
                    state.import_previous_selected_clip_id = previous_selected_clip_id;
                    state.notice = Some(
                        "Vérification de l’empreinte et dépôt de la prise candidate…".to_owned(),
                    );
                    state.error = None;
                }
                Err(error) => self.fail_gemini_voiceover(error),
            }
            return;
        }
        if state.result_purpose != Some(GeminiVoiceoverPurpose::Narration)
            || state.result_signature != signature
            || result.signature != signature
            || state.approved_result_purpose != Some(GeminiVoiceoverPurpose::Narration)
            || state.approved_result_signature != signature
        {
            self.fail_gemini_voiceover("La narration doit être écoutée puis approuvée pour cette signature exacte avant l’insertion.".to_owned());
            return;
        }
        if state.phase != GeminiVoiceoverBridgePhase::Idle || state.verification_rx.is_some() {
            return;
        }
        if spawn_gemini_wav_verification_for_insert(state, &result) {
            state.phase = GeminiVoiceoverBridgePhase::VerifyingInsert;
            state.status = GeminiVoiceoverStatus::Importing;
            state.notice =
                Some("Vérification de l’empreinte WAV approuvée avant insertion…".to_owned());
            ctx.request_repaint_after(Duration::from_millis(80));
        } else {
            self.fail_gemini_voiceover(
                "La vérification du WAV approuvé n’a pas pu démarrer.".to_owned(),
            );
        }
    }

    fn import_verified_gemini_voiceover(
        &mut self,
        ctx: &egui::Context,
        result: GeminiVoiceoverVerificationMessage,
    ) {
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        if result.purpose != GeminiVoiceoverPurpose::Narration
            || state.result_purpose != Some(GeminiVoiceoverPurpose::Narration)
            || state.result_signature != result.signature
            || state.approved_result_signature != result.signature
            || state.approved_result_purpose != Some(GeminiVoiceoverPurpose::Narration)
            || self.current_gemini_voiceover_signature().ok().as_deref()
                != Some(result.signature.as_str())
        {
            self.fail_gemini_voiceover(
                "L’approbation de la narration a expiré; l’insertion est annulée.".to_owned(),
            );
            return;
        }
        let previous_selected_clip_id = self
            .workspaces
            .editing_studio
            .composition
            .selected_clip_id
            .clone();
        let Some(expected_sha256) = state
            .narration_result
            .as_ref()
            .map(|item| item.output_sha256.clone())
        else {
            self.fail_gemini_voiceover(
                "L’empreinte de la narration approuvée est absente.".to_owned(),
            );
            return;
        };
        match self
            .workspaces
            .editing_studio
            .composition
            .import_verified_gemini_voiceover(
                result.path.clone(),
                &result.project_id,
                &result.composition_id,
                &expected_sha256,
                ctx,
            ) {
            Ok(()) => {
                let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
                state.phase = GeminiVoiceoverBridgePhase::AwaitingImport;
                state.status = GeminiVoiceoverStatus::Importing;
                state.import_previous_selected_clip_id = previous_selected_clip_id;
                state.notice = Some("Import du WAV validé dans la piste Voix…".to_owned());
                state.error = None;
            }
            Err(error) => self.fail_gemini_voiceover(error),
        }
    }

    fn poll_gemini_voiceover_import(&mut self, ctx: &egui::Context) {
        let phase = self.workspaces.editing_studio_ui.gemini_voiceover.phase;
        if phase != GeminiVoiceoverBridgePhase::AwaitingImport {
            return;
        }
        let composition = &self.workspaces.editing_studio.composition;
        if composition.media_import_pending() {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let state = &self.workspaces.editing_studio_ui.gemini_voiceover;
        let previous = state.import_previous_selected_clip_id.as_deref();
        let candidate_mode = self.workspaces.editing_studio_ui.audio_tts_candidate_mode
            && self
                .workspaces
                .editing_studio_ui
                .audio_tts_project_result
                .is_none();
        let expected_sha = state
            .narration_result
            .as_ref()
            .map(|result| result.output_sha256.as_str());
        let inserted = composition.active.as_ref().is_some_and(|active| {
            active.project_id == state.project_id
                && active.composition_id == state.composition_id
                && composition.selected_clip_id.as_ref().is_some_and(|id| {
                    active.audio_clips.iter().any(|clip| {
                            &clip.clip_id == id
                                && clip.kind == crate::editing_studio::AudioClipKind::Voiceover
                                && if candidate_mode {
                                    clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                                        metadata.status == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                                            && state.narration_result.as_ref().is_some_and(|result| {
                                                metadata.generation_id == result.request_id
                                            })
                                    })
                                } else {
                                    Some(id.as_str()) != previous
                                }
                                && active.asset(&clip.asset_id).is_some_and(|asset| {
                                    Some(asset.sha256.as_str()) == expected_sha
                                })
                        })
                })
        });
        if inserted {
            let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
            state.phase = GeminiVoiceoverBridgePhase::Idle;
            state.status = GeminiVoiceoverStatus::Completed;
            state.import_previous_selected_clip_id = None;
            state.notice = Some("Prise candidate Gemini déposée sur la piste Voix.".to_owned());
            state.error = None;
            self.workspaces
                .editing_studio_ui
                .audio_tts_candidate_replace_clip_id = None;
            crate::app::editing_studio_audio_ui::close_audio_voice_generator(
                &mut self.workspaces.editing_studio_ui,
            );
        } else if let Some(error) = composition.error.clone() {
            self.fail_gemini_voiceover(error);
        } else {
            self.fail_gemini_voiceover(
                "L’import de la voix Gemini s’est arrêté sans insérer de clip.".to_owned(),
            );
        }
    }

    fn fail_gemini_voiceover(&mut self, error: String) {
        let state = &mut self.workspaces.editing_studio_ui.gemini_voiceover;
        if let Some(cancel) = state.input_write_cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        let cleanup_error = state
            .input_path
            .take()
            .and_then(|path| cleanup_gemini_temporary_input_async(path).err());
        state.input_write_rx = None;
        state.status = GeminiVoiceoverStatus::Error;
        state.phase = GeminiVoiceoverBridgePhase::Idle;
        state.phase_due = None;
        state.verification_rx = None;
        state.verification_kind = None;
        state.error = Some(match cleanup_error {
            Some(cleanup_error) => format!(
                "{error} Le texte temporaire Gemini n’a pas pu être supprimé : {cleanup_error}"
            ),
            None => error,
        });
        state.notice = None;
    }
}

fn gemini_script_inputs_json(inputs: &BTreeMap<String, String>) -> Value {
    Value::Object(
        inputs
            .iter()
            .map(|(key, value)| (key.clone(), json!(value)))
            .collect(),
    )
}

fn write_gemini_temporary_inputs(
    request_id: &str,
    input_bytes: &[u8],
) -> Result<(PathBuf, PathBuf), String> {
    let directory = crate::desktop_data::root()?
        .join("agent-inputs")
        .join("gemini-tts")
        .join(request_id);
    fs::create_dir_all(&directory).map_err(|error| {
        format!("Impossible de préparer le dossier temporaire Gemini : {error}")
    })?;
    let input_path = directory.join("narration.txt");
    let output_path = directory.join("voice.wav");
    let mut input = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&input_path)
        .map_err(|error| format!("Impossible d’écrire le texte temporaire Gemini : {error}"))?;
    let write_result = input.write_all(input_bytes).and_then(|_| input.sync_all());
    drop(input);
    if let Err(error) = write_result {
        let cleanup_error = fs::remove_file(&input_path)
            .err()
            .filter(|cleanup| cleanup.kind() != std::io::ErrorKind::NotFound);
        let mut message = format!("Impossible d’enregistrer le texte temporaire Gemini : {error}");
        if let Some(cleanup_error) = cleanup_error {
            message.push_str(&format!(
                "; le fichier partiel n’a pas pu être supprimé : {cleanup_error}"
            ));
        }
        return Err(message);
    }
    Ok((input_path, output_path))
}

fn cleanup_gemini_temporary_input_async(path: PathBuf) -> Result<(), String> {
    let fallback_path = path.clone();
    let spawn = thread::Builder::new()
        .name("gemini-tts-input-cleanup".to_owned())
        .spawn(move || {
            if let Err(error) = fs::remove_file(path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                eprintln!("[gemini-tts] nettoyage du texte temporaire échoué : {error}");
            }
        });
    match spawn {
        Ok(_) => Ok(()),
        Err(spawn_error) => match fs::remove_file(fallback_path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(cleanup_error) => Err(format!(
                "Impossible de démarrer le worker de nettoyage ({spawn_error}) et la suppression de secours a échoué : {cleanup_error}"
            )),
        },
    }
}

fn parse_gemini_report(
    run: &Value,
    expected_dry_run: bool,
) -> Result<GeminiVoiceoverReport, String> {
    let logs = run
        .get("logs")
        .and_then(Value::as_array)
        .ok_or_else(|| "Le run Gemini n’a pas de journal de sortie.".to_owned())?;
    let stdout = logs
        .iter()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .filter_map(|entry| entry.get("message").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n");
    let report: Value = serde_json::from_str(&stdout)
        .map_err(|error| format!("Le rapport JSON du runner Gemini est invalide : {error}"))?;
    let chunks = report
        .get("chunks")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "Le rapport Gemini ne contient pas le nombre de morceaux.".to_owned())?;
    let output_sha256 = report
        .get("sha256")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_default();
    let duration_seconds = report
        .get("durationSeconds")
        .and_then(Value::as_f64)
        .unwrap_or_default();
    let output_path = report
        .get("output")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or_default();
    let reported_dry_run = report.get("dryRun").and_then(Value::as_bool) == Some(true);
    if reported_dry_run != expected_dry_run {
        return Err("Le rapport Gemini ne correspond pas à l’étape de précontrôle ou de génération attendue.".to_owned());
    }
    if reported_dry_run {
        return Ok(GeminiVoiceoverReport {
            output_path,
            output_sha256,
            duration_seconds,
            chunks,
        });
    }
    if report.get("wordCues").and_then(Value::as_bool) != Some(false) {
        return Err("Le rapport Gemini ne confirme pas l’absence de repères mot à mot.".to_owned());
    }
    if report
        .get("bytes")
        .and_then(Value::as_u64)
        .unwrap_or_default()
        <= 44
    {
        return Err("Le runner Gemini a produit un WAV vide ou trop court.".to_owned());
    }
    if output_sha256.len() != 64 || !output_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Le rapport Gemini ne contient pas une empreinte SHA-256 valide.".to_owned());
    }
    if !duration_seconds.is_finite() || duration_seconds <= 0.0 || chunks == 0 {
        return Err(
            "Le rapport Gemini contient une durée ou un nombre de morceaux invalide.".to_owned(),
        );
    }
    Ok(GeminiVoiceoverReport {
        output_path,
        output_sha256,
        duration_seconds,
        chunks,
    })
}

fn spawn_gemini_wav_verification(
    state: &mut GeminiVoiceoverBridgeState,
    kind: GeminiVoiceoverVerificationKind,
    report: GeminiVoiceoverReport,
) -> bool {
    let (Some(purpose), Some(path)) = (state.purpose, state.output_path.clone()) else {
        return false;
    };
    let (tx, rx) = mpsc::channel();
    let message = GeminiVoiceoverVerificationMessage {
        kind,
        purpose,
        signature: state.signature.clone(),
        project_id: state.project_id.clone(),
        composition_id: state.composition_id.clone(),
        path: report.output_path.clone(),
        output_sha256: Err(String::new()),
        request_id: state.request_id.clone(),
        run_id: state.run_id.clone(),
        duration_seconds: Some(report.duration_seconds),
        chunks: Some(report.chunks),
    };
    if report.output_path != path {
        return false;
    }
    let expected_sha256 = report.output_sha256;
    let input_to_remove = if kind == GeminiVoiceoverVerificationKind::GeneratedOutput {
        state.input_path.clone()
    } else {
        None
    };
    if thread::Builder::new()
        .name("gemini-tts-wav-check".to_owned())
        .spawn(move || {
            let mut output_sha256 = hash_and_validate_wav(&message.path, &expected_sha256);
            if let Some(input_path) = input_to_remove
                && let Err(error) = fs::remove_file(input_path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                output_sha256 = Err(format!(
                    "Le WAV Gemini est vérifié, mais le texte temporaire n’a pas pu être supprimé : {error}"
                ));
            }
            let _ = tx.send(GeminiVoiceoverVerificationMessage {
                output_sha256,
                ..message
            });
        })
        .is_err()
    {
        return false;
    }
    state.verification_rx = Some(rx);
    state.verification_kind = Some(kind);
    true
}

fn spawn_gemini_wav_verification_for_insert(
    state: &mut GeminiVoiceoverBridgeState,
    result: &GeminiVoiceoverResult,
) -> bool {
    let (Some(purpose), Some(path)) = (state.purpose, Some(result.path.clone())) else {
        return false;
    };
    let (tx, rx) = mpsc::channel();
    let message = GeminiVoiceoverVerificationMessage {
        kind: GeminiVoiceoverVerificationKind::ApprovedNarration,
        purpose,
        signature: result.signature.clone(),
        project_id: state.project_id.clone(),
        composition_id: state.composition_id.clone(),
        path,
        output_sha256: Err(String::new()),
        request_id: result.request_id.clone(),
        run_id: result.run_id.clone(),
        duration_seconds: result.duration_seconds,
        chunks: result.chunks,
    };
    let expected_sha256 = result.output_sha256.clone();
    if thread::Builder::new()
        .name("gemini-tts-approved-wav-check".to_owned())
        .spawn(move || {
            let output_sha256 = hash_and_validate_wav(&message.path, &expected_sha256);
            let _ = tx.send(GeminiVoiceoverVerificationMessage {
                output_sha256,
                ..message
            });
        })
        .is_err()
    {
        return false;
    }
    state.verification_rx = Some(rx);
    state.verification_kind = Some(GeminiVoiceoverVerificationKind::ApprovedNarration);
    true
}

fn hash_and_validate_wav(path: &std::path::Path, expected_sha256: &str) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|error| format!("Le WAV Gemini est introuvable pour vérification : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Impossible de lire le WAV Gemini : {error}"))?;
    if metadata.len() <= 44 {
        return Err("Le WAV Gemini est vide ou incomplet.".to_owned());
    }
    let mut header = [0u8; 12];
    file.read_exact(&mut header)
        .map_err(|error| format!("L’en-tête du WAV Gemini est tronqué : {error}"))?;
    if &header[..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return Err("Le fichier Gemini ne possède pas un en-tête RIFF/WAVE valide.".to_owned());
    }
    let mut hasher = Sha256::new();
    hasher.update(header);
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de lire le WAV Gemini : {error}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let actual = format!("{:x}", hasher.finalize());
    if actual != expected_sha256 {
        return Err("L’empreinte du WAV Gemini a changé depuis le rapport du runner.".to_owned());
    }
    Ok(actual)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_gemini_candidate_can_create_the_missing_voice_track() {
        let composition = crate::editing_studio::Composition::blank("project", "Fixture");

        assert!(validate_gemini_voice_track_target(&composition, true, None).is_ok());
        assert_eq!(
            validate_gemini_voice_track_target(&composition, false, None),
            Err("La composition ne possède aucune piste Voix.".to_owned())
        );
    }

    #[test]
    fn gemini_candidate_still_rejects_a_locked_voice_track() {
        let mut composition = crate::editing_studio::Composition::blank("project", "Fixture");
        composition.tracks[0].name = "Voix".to_owned();
        composition.tracks[0].locked = true;

        assert_eq!(
            validate_gemini_voice_track_target(&composition, true, None),
            Err("La piste Voix est verrouillée. Déverrouille-la pour insérer.".to_owned())
        );
    }

    #[test]
    fn gemini_report_requires_matching_dry_run_stage() {
        let dry =
            json!({"logs": [{"stream":"stdout", "message": r#"{"dryRun":true,"chunks":1}"#}]});
        assert!(parse_gemini_report(&dry, true).is_ok());
        assert!(parse_gemini_report(&dry, false).is_err());
        let generated = json!({"logs": [{"stream":"stdout", "message": json!({
            "chunks":1, "wordCues":false, "bytes":100,
            "sha256":"a".repeat(64), "durationSeconds":1.0, "output":"voice.wav"
        }).to_string()}]});
        assert!(parse_gemini_report(&generated, false).is_ok());
        assert!(parse_gemini_report(&generated, true).is_err());
    }
}
