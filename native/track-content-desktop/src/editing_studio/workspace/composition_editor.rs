use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

mod capcut_captions;
mod clip_clipboard;
mod motion_template_clip;
mod quiz_clip;
mod recap_clip;
mod track_clipboard;
use clip_clipboard::{ClipClipboardPayload, CopiedClipAttributes, SceneSplitWorkerMessage};
pub use recap_clip::{PreparedRecapClip, RECAP_TRACK_NAME, RecapClipReceipt, import_recap_media};
pub(crate) use track_clipboard::{Destination, apply_track_payload, capture_track};
pub use track_clipboard::{TrackPasteTiming, TrackTransferMode, TrackTransferTarget};

use super::timeline_tools::{RecordingEvent, TimelineToolsState};
use super::work_area::WorkAreaRange;
use eframe::egui;

use crate::editing_studio::composition::{
    DEFAULT_TRACK_ID, VoiceoverCandidateStatus, VoiceoverGenerationMetadata,
};
use crate::editing_studio::image_sequencer::ImageSequencerInstance;
use crate::editing_studio::peak_profile::{self, PeakProfile};
use crate::editing_studio::{
    AudioClip, AudioClipKind, BrollAssemblyReceipt, CanvasBackgroundMode, Composition,
    CompositionAspectRatio, CompositionAsset, CompositionAssetKind, GraphicClip, ImageClip,
    MediaFitMode, PreparedBrollAssembly, QuizClip, ReviewedSpeechInterval,
    SpeechClassificationTracks, StudioStore, TextAlignment, TextClip, TextClipBoxStyle,
    TimelineEdit, VideoClip, VideoScalingMode, import_composition_asset,
};

const MAX_UNDO_STEPS: usize = 100;
const DEFAULT_TEXT_DURATION_US: i64 = 3_000_000;
const EXTERNAL_SYNC_ERROR_PREFIX: &str = "Erreur d’actualisation externe du montage :";
const CHRONOLOGY_DELETE_PENDING_MESSAGE: &str =
    "Attends la fin de la suppression en cours avant d’en supprimer une autre.";
const CHRONOLOGY_REORDER_PENDING_MESSAGE: &str =
    "Attends la fin de la suppression avant de réordonner les chronologies.";
const CHRONOLOGY_ORDER_SAVE_PENDING_MESSAGE: &str =
    "Attends l’enregistrement de l’ordre des chronologies avant de le modifier à nouveau.";
const DEFAULT_IMAGE_DURATION_US: i64 = 5_000_000;
const MEDIA_PATH_CHECK_TIMEOUT: Duration = Duration::from_secs(8);
const MEDIA_PATH_CHECK_RETRY_DELAY: Duration = Duration::from_secs(60);
const MAX_ACTIVE_MEDIA_METADATA_WORKERS: usize = 8;

static ACTIVE_MEDIA_METADATA_WORKERS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackContentRole {
    Empty,
    Visual,
    Text,
    Audio,
    Mixed,
}

pub use crate::editing_studio::text_presets::{TextPresetKind, build_preset_clip_and_treatment};

pub struct CompositionEditorState {
    pub project_id: String,
    pub compositions: Vec<Composition>,
    pub active: Option<Composition>,
    pub selected_clip_id: Option<String>,
    pub selected_clip_ids: HashSet<String>,
    pub selected_media_asset_ids: HashSet<String>,
    pub selected_track_id: Option<String>,
    pub track_rename_target: Option<String>,
    pub track_rename_draft: String,
    pub chronology_rename_target: Option<String>,
    pub chronology_rename_draft: String,
    pub playhead_us: i64,
    /// Ephemeral work-area bounds. Timeline edits keep these absolute time anchors intact.
    pub work_area: Option<WorkAreaRange>,
    pub dirty: bool,
    pub saving: bool,
    pub loading: bool,
    pub load_failed: bool,
    /// A cached composition is visible while the project is revalidated.
    pub cached_state_stale: bool,
    /// Verrou temporaire pendant le rendu d'une variante proposée.
    pub proposal_preview_read_only: bool,
    /// Temporary cross-view guard while Code & Artefacts deletes project files.
    pub artifact_purge_in_progress: bool,
    /// Montage vierge créé en mémoire après un chargement réussi sans montage sauvegardé.
    auto_blank_ephemeral: bool,
    /// Retarde la création d’une deuxième chronologie jusqu’à l’enregistrement du premier montage vierge.
    pending_new_chronology_after_save: bool,
    pending_library_media_imports: VecDeque<PendingLibraryMediaImport>,
    pub error: Option<String>,
    pub notice: Option<String>,
    edit_revision: u64,
    loaded_project_id: String,
    load_rx: Option<Receiver<CompositionLoadMessage>>,
    save_rx: Option<Receiver<CompositionSaveMessage>>,
    chronology_save_rx: Vec<(String, Receiver<Result<Composition, String>>)>,
    chronology_delete_rx: Vec<(usize, Composition, Receiver<Result<(), String>>)>,
    pending_chronology_order_save: Option<(String, Vec<String>, Vec<String>)>,
    chronology_order_save_rx: Vec<(String, Vec<String>, Receiver<Result<(), String>>)>,
    file_dialog_rx: Option<Receiver<Vec<PathBuf>>>,
    file_dialog_intent: Option<ImportIntent>,
    file_dialog_track_id: Option<String>,
    file_dialog_context: Option<FileDialogContext>,
    import_rx: Option<Receiver<AssetImportMessage>>,
    gemini_import_expected_sha256: Option<String>,
    pending_voiceover_generation: Option<VoiceoverGenerationMetadata>,
    pending_voiceover_replace_clip_id: Option<String>,
    pending_voiceover_track_to_create: Option<crate::editing_studio::CompositionTrack>,
    temporary_soloed_voiceover_clip_id: Option<String>,
    missing_asset_removal_rx: Option<Receiver<MissingAssetRemovalMessage>>,
    pending_missing_asset_removal: Option<String>,
    saving_revision: Option<u64>,
    undo: Vec<Composition>,
    redo: Vec<Composition>,
    undo_edit_deadline: Option<Instant>,
    undo_edit_key: Option<String>,
    timeline_drag: Option<TimelineDrag>,
    timeline_drag_rejected: bool,
    timeline_tools: TimelineToolsState,
    timeline_drag_history: Option<TimelineDragHistory>,
    inactive_project_cache: Option<CompositionProjectCache>,
    video_preview_textures: HashMap<String, egui::TextureHandle>,
    video_preview_attempted: HashSet<String>,
    video_preview_errors: HashMap<String, String>,
    video_preview_rx: Option<Receiver<VideoPreviewMessage>>,
    asset_path_statuses: HashMap<String, (String, Option<(bool, String)>)>,
    asset_path_fingerprints: HashMap<String, AssetPathFingerprint>,
    media_path_retry_after: HashMap<String, Instant>,
    asset_path_scan_rx: Option<Receiver<AssetPathScanMessage>>,
    asset_path_scan_at: Option<Instant>,
    waveform_textures: HashMap<String, egui::TextureHandle>,
    waveform_attempted: HashSet<String>,
    waveform_rx: Option<Receiver<WaveformPreviewMessage>>,
    peak_profiles: HashMap<String, PeakProfile>,
    peak_attempted: HashSet<String>,
    peak_rx: Option<Receiver<PeakProfileMessage>>,
    sync_rx: Option<(String, u64, Receiver<CompositionLoadMessage>)>,
    sync_at: Instant,
    /// Sélection `Ctrl+C`/`Ctrl+X`, indépendante du presse-papiers système.
    pub(crate) clip_clipboard: Option<ClipClipboardPayload>,
    /// Piste entière copiée ; survit au changement de chronologie pour permettre le transfert.
    pub(crate) track_clipboard: Option<track_clipboard::TrackClipboardPayload>,
    /// Présentation `Ctrl+Maj+C`, appliquée aux clips compatibles par `Ctrl+Maj+V`.
    pub(crate) attribute_clipboard: Option<CopiedClipAttributes>,
    scene_split_rx: Option<Receiver<SceneSplitWorkerMessage>>,
    /// Clip visé par le dialogue d'ouverture de « Remplacer le clip ».
    pending_clip_replace_id: Option<String>,
}

struct CompositionProjectCache {
    project_id: String,
    compositions: Vec<Composition>,
    active: Option<Composition>,
    asset_path_statuses: HashMap<String, (String, Option<(bool, String)>)>,
    asset_path_fingerprints: HashMap<String, AssetPathFingerprint>,
    video_preview_textures: HashMap<String, egui::TextureHandle>,
    video_preview_attempted: HashSet<String>,
    video_preview_errors: HashMap<String, String>,
    waveform_textures: HashMap<String, egui::TextureHandle>,
    waveform_attempted: HashSet<String>,
    peak_profiles: HashMap<String, PeakProfile>,
    peak_attempted: HashSet<String>,
}

#[derive(Clone, Copy)]
pub enum TimelineDragMode {
    Move,
    TrimStart,
    TrimEnd,
}

struct TimelineDrag {
    clip_id: String,
    mode: TimelineDragMode,
    original: TimelineClipData,
    linked_originals: Vec<TimelineClipData>,
    last_requested_delta_us: i64,
}

struct TimelineDragHistory {
    dirty_before: bool,
    edit_revision_before: u64,
    selected_clip_before: Option<String>,
    selected_track_before: Option<String>,
    error_before: Option<String>,
    redo_before: Vec<Composition>,
}

#[derive(Clone, PartialEq)]
enum TimelineClipData {
    Video(VideoClip),
    Image(ImageClip),
    Text(TextClip),
    Graphic(GraphicClip),
    Quiz(QuizClip),
    Audio(AudioClip),
    Sequencer(ImageSequencerInstance),
}

struct WaveformPreviewMessage {
    asset_id: String,
    result: Result<egui::ColorImage, String>,
}

struct PeakProfileMessage {
    asset_id: String,
    result: Result<PeakProfile, String>,
}

struct VideoPreviewMessage {
    asset_id: String,
    result: Result<egui::ColorImage, String>,
}

struct AssetPathScanMessage {
    project_id: String,
    composition_id: String,
    results: Vec<(String, String, AssetPathCheck)>,
    complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AssetPathFingerprint {
    path: String,
    expected_sha256: String,
    size: u64,
    modified: Option<SystemTime>,
    unavailable: Option<(bool, String)>,
}

#[derive(Clone, Debug)]
struct AssetPathCheck {
    unavailable: Option<(bool, String)>,
    fingerprint: Option<AssetPathFingerprint>,
    verified: bool,
    retry_after_timeout: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ReplacementSourceIdentity {
    asset_id: String,
    path: String,
    sha256: String,
    kind: CompositionAssetKind,
}

struct FileDialogContext {
    project_id: String,
    composition_id: String,
    source: ReplacementSourceIdentity,
}

struct MissingAssetRemovalMessage {
    project_id: String,
    composition_id: String,
    source: ReplacementSourceIdentity,
    check: AssetPathCheck,
}

struct CompositionLoadMessage {
    project_id: String,
    result: Result<Vec<Composition>, String>,
}

struct CompositionSaveMessage {
    project_id: String,
    composition_id: String,
    edit_revision: u64,
    result: Result<Composition, String>,
}

#[derive(Clone, Copy)]
enum ImportIntent {
    AnyMedia,
    Image,
    Video,
    OpenToonzAnimation,
    Audio(AudioClipKind),
}

struct PendingLibraryMediaImport {
    project_id: String,
    composition_id: String,
    path: PathBuf,
    intent: ImportIntent,
}

fn media_import_intent_for_path(path: &Path) -> Option<ImportIntent> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if super::super::media::supported_image_extensions()
        .iter()
        .any(|supported| extension.eq_ignore_ascii_case(supported))
    {
        return Some(ImportIntent::Image);
    }
    match extension.as_str() {
        "mp4" => Some(ImportIntent::Video),
        "aac" | "flac" | "m4a" | "mp3" | "ogg" | "opus" | "wav" => {
            Some(ImportIntent::Audio(AudioClipKind::Music))
        }
        _ => None,
    }
}

impl ImportIntent {
    fn is_video(self) -> bool {
        matches!(self, Self::Video | Self::OpenToonzAnimation)
    }
}

struct AssetImportMessage {
    project_id: String,
    composition_id: String,
    intent: ImportIntent,
    insert_on_timeline: bool,
    expected_source_sha256: Option<String>,
    insert_start_us: Option<i64>,
    target_track_id: Option<String>,
    source_cleanup_path: Option<PathBuf>,
    replacement_source: Option<ReplacementSourceIdentity>,
    replacement_source_check: Option<AssetPathCheck>,
    imported_asset_fingerprint: Option<AssetPathFingerprint>,
    voiceover_generation: Option<VoiceoverGenerationMetadata>,
    replace_candidate_clip_id: Option<String>,
    voiceover_track_to_create: Option<crate::editing_studio::CompositionTrack>,
    /// Clip que le média importé doit repointer (« Remplacer le clip »), jamais un nouveau clip.
    replace_clip_id: Option<String>,
    result: Result<CompositionAsset, String>,
}

impl Default for CompositionEditorState {
    fn default() -> Self {
        Self {
            project_id: String::new(),
            compositions: Vec::new(),
            active: None,
            selected_clip_id: None,
            selected_clip_ids: HashSet::new(),
            selected_media_asset_ids: HashSet::new(),
            selected_track_id: None,
            track_rename_target: None,
            track_rename_draft: String::new(),
            chronology_rename_target: None,
            chronology_rename_draft: String::new(),
            playhead_us: 0,
            work_area: None,
            dirty: false,
            saving: false,
            loading: false,
            load_failed: false,
            cached_state_stale: false,
            proposal_preview_read_only: false,
            artifact_purge_in_progress: false,
            auto_blank_ephemeral: false,
            pending_new_chronology_after_save: false,
            pending_library_media_imports: VecDeque::new(),
            error: None,
            notice: None,
            edit_revision: 0,
            loaded_project_id: String::new(),
            load_rx: None,
            save_rx: None,
            chronology_save_rx: Vec::new(),
            chronology_delete_rx: Vec::new(),
            pending_chronology_order_save: None,
            chronology_order_save_rx: Vec::new(),
            file_dialog_rx: None,
            file_dialog_intent: None,
            file_dialog_track_id: None,
            file_dialog_context: None,
            import_rx: None,
            gemini_import_expected_sha256: None,
            pending_voiceover_generation: None,
            pending_voiceover_replace_clip_id: None,
            pending_voiceover_track_to_create: None,
            temporary_soloed_voiceover_clip_id: None,
            missing_asset_removal_rx: None,
            pending_missing_asset_removal: None,
            saving_revision: None,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_edit_deadline: None,
            undo_edit_key: None,
            timeline_drag: None,
            timeline_drag_rejected: false,
            timeline_tools: TimelineToolsState::default(),
            timeline_drag_history: None,
            inactive_project_cache: None,
            video_preview_textures: HashMap::new(),
            video_preview_attempted: HashSet::new(),
            video_preview_errors: HashMap::new(),
            video_preview_rx: None,
            asset_path_statuses: HashMap::new(),
            asset_path_fingerprints: HashMap::new(),
            media_path_retry_after: HashMap::new(),
            asset_path_scan_rx: None,
            asset_path_scan_at: None,
            waveform_textures: HashMap::new(),
            waveform_attempted: HashSet::new(),
            waveform_rx: None,
            peak_profiles: HashMap::new(),
            peak_attempted: HashSet::new(),
            peak_rx: None,
            sync_rx: None,
            sync_at: Instant::now(),
            clip_clipboard: None,
            track_clipboard: None,
            attribute_clipboard: None,
            scene_split_rx: None,
            pending_clip_replace_id: None,
        }
    }
}

impl CompositionEditorState {
    pub fn loaded_for(&self, project_id: &str) -> bool {
        !project_id.trim().is_empty() && self.loaded_project_id == project_id
    }

    pub fn loaded(&self) -> bool {
        !self.loaded_project_id.is_empty()
    }

    pub fn read_only(&self) -> bool {
        self.proposal_preview_read_only
            || self.cached_state_stale
            || self.artifact_purge_in_progress
    }

    pub fn cached_state_stale(&self) -> bool {
        self.cached_state_stale
    }

    fn reject_read_only_edit(&mut self) {
        if self.artifact_purge_in_progress {
            self.error = Some(
                "La timeline est temporairement verrouillée pendant la purge d’artefacts."
                    .to_owned(),
            );
        } else if self.proposal_preview_read_only {
            self.reject_proposal_preview_edit();
        } else if self.cached_state_stale {
            self.error = Some(
                "Le montage affiché vient du cache; attends la fin de sa vérification avant de le modifier."
                    .into(),
            );
        }
    }

    pub fn media_import_pending(&self) -> bool {
        self.file_dialog_rx.is_some()
            || self.import_rx.is_some()
            || self.missing_asset_removal_rx.is_some()
            || !self.pending_library_media_imports.is_empty()
            || self.timeline_tools.recording_active()
    }

    /// Imports a generated Gemini WAV as a Voiceover on the current voice track.
    /// The expected identity prevents a late UI result from targeting a different
    /// project or composition after the generation request started.
    pub fn import_generated_gemini_voiceover(
        &mut self,
        path: PathBuf,
        expected_project_id: &str,
        expected_composition_id: &str,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(self
                .error
                .clone()
                .unwrap_or_else(|| "Le montage est temporairement en lecture seule.".into()));
        }
        if self.loading || self.saving || self.media_import_pending() {
            let error =
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours.";
            self.error = Some(error.into());
            return Err(error.into());
        }
        if expected_project_id.trim().is_empty()
            || expected_composition_id.trim().is_empty()
            || self.project_id != expected_project_id
        {
            let error =
                "Le projet attendu n’est plus le projet actif; l’import de la voix est annulé.";
            self.error = Some(error.into());
            return Err(error.into());
        }

        let Some(composition) = self.active.as_ref() else {
            let error = "Aucune composition active ne correspond à la voix générée.";
            self.error = Some(error.into());
            return Err(error.into());
        };
        if composition.project_id != expected_project_id
            || composition.composition_id != expected_composition_id
        {
            let error = "Le projet ou la composition a changé; l’import de la voix est annulé.";
            self.error = Some(error.into());
            return Err(error.into());
        }

        let voice_tracks = composition
            .tracks
            .iter()
            .filter(|track| {
                let name = track.name.to_lowercase();
                name.contains("voix") || name.contains("voice")
            })
            .collect::<Vec<_>>();
        let track = match voice_tracks.as_slice() {
            [] => {
                let error = "La composition ne possède aucune piste Voix.";
                self.error = Some(error.into());
                return Err(error.into());
            }
            [track] => *track,
            _ => {
                let error = "Plusieurs pistes Voix correspondent; l’import est annulé.";
                self.error = Some(error.into());
                return Err(error.into());
            }
        };
        if track.locked {
            let error = "La piste Voix est verrouillée. Déverrouille-la pour insérer.";
            self.error = Some(error.into());
            return Err(error.into());
        }

        let track_id = track.track_id.clone();
        let insert_start_us = Some(self.playhead_us);
        self.error = None;
        self.start_asset_import_at(
            path,
            ImportIntent::Audio(AudioClipKind::Voiceover),
            insert_start_us,
            Some(track_id),
            false,
            None,
            true,
            None,
            ctx,
        );
        if self.import_rx.is_some() {
            Ok(())
        } else {
            Err(self
                .error
                .clone()
                .unwrap_or_else(|| "L’import de la voix n’a pas pu démarrer.".into()))
        }
    }

    pub fn import_verified_gemini_voiceover(
        &mut self,
        path: PathBuf,
        expected_project_id: &str,
        expected_composition_id: &str,
        expected_sha256: &str,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if expected_sha256.len() != 64
            || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("L’empreinte du WAV approuvé est invalide.".into());
        }
        self.import_generated_gemini_voiceover(
            path,
            expected_project_id,
            expected_composition_id,
            ctx,
        )?;
        self.gemini_import_expected_sha256 = Some(expected_sha256.to_ascii_lowercase());
        Ok(())
    }

    /// Imports generated speech directly as an editable candidate on the Voice track.
    /// The target identity is checked both before and after the asynchronous import.
    pub fn import_voiceover_candidate(
        &mut self,
        path: PathBuf,
        expected_project_id: &str,
        expected_composition_id: &str,
        mut generation: VoiceoverGenerationMetadata,
        replace_candidate_clip_id: Option<String>,
        expected_sha256: Option<&str>,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(self
                .error
                .clone()
                .unwrap_or_else(|| "Le montage est temporairement en lecture seule.".into()));
        }
        if self.loading || self.saving || self.media_import_pending() {
            let error =
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours.";
            self.error = Some(error.into());
            return Err(error.into());
        }
        if expected_project_id.trim().is_empty()
            || expected_composition_id.trim().is_empty()
            || self.project_id != expected_project_id
        {
            let error =
                "Le projet attendu n’est plus le projet actif; l’import de la voix est annulé.";
            self.error = Some(error.into());
            return Err(error.into());
        }
        if expected_sha256
            .is_some_and(|sha| sha.len() != 64 || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            let error = "L’empreinte du rendu vocal est invalide.";
            self.error = Some(error.into());
            return Err(error.into());
        }

        let Some(composition) = self.active.as_ref() else {
            let error = "Aucune composition active ne correspond à la voix générée.";
            self.error = Some(error.into());
            return Err(error.into());
        };
        if composition.project_id != expected_project_id
            || composition.composition_id != expected_composition_id
        {
            let error = "Le projet ou la composition a changé; l’import de la voix est annulé.";
            self.error = Some(error.into());
            return Err(error.into());
        }
        let (track_id, insert_start_us, voiceover_track_to_create) = if let Some(clip_id) =
            &replace_candidate_clip_id
        {
            let Some(clip) = composition.audio_clips.iter().find(|clip| {
                clip.clip_id == *clip_id
                    && clip.kind == AudioClipKind::Voiceover
                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status == VoiceoverCandidateStatus::Candidate
                    })
            }) else {
                let error = "La prise candidate à régénérer n’existe plus ou a déjà été validée.";
                self.error = Some(error.into());
                return Err(error.into());
            };
            let Some(track) = composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
            else {
                let error = "La piste de la prise candidate n’existe plus.";
                self.error = Some(error.into());
                return Err(error.into());
            };
            if track.locked {
                let error = "La piste de la prise candidate est verrouillée.";
                self.error = Some(error.into());
                return Err(error.into());
            }
            (clip.track_id.clone(), clip.start_us, None)
        } else {
            let voice_tracks = composition
                .tracks
                .iter()
                .filter(|track| {
                    let name = track.name.to_lowercase();
                    name.contains("voix") || name.contains("voice")
                })
                .collect::<Vec<_>>();
            match voice_tracks.as_slice() {
                [] => {
                    let mut staged = composition.clone();
                    let Some(track_id) = staged.add_track() else {
                        let error = "Le montage a atteint sa limite de pistes; la piste Voix ne peut pas être créée.";
                        self.error = Some(error.into());
                        return Err(error.into());
                    };
                    let Some(mut track) = staged
                        .tracks
                        .iter()
                        .find(|track| track.track_id == track_id)
                        .cloned()
                    else {
                        let error = "La piste Voix n’a pas pu être préparée.";
                        self.error = Some(error.into());
                        return Err(error.into());
                    };
                    track.name = "Voix".into();
                    (track_id, self.playhead_us, Some(track))
                }
                [track] if !track.locked => (track.track_id.clone(), self.playhead_us, None),
                [_] => {
                    let error = "La piste Voix est verrouillée. Déverrouille-la pour insérer.";
                    self.error = Some(error.into());
                    return Err(error.into());
                }
                _ => {
                    let error = "Plusieurs pistes Voix correspondent; l’import est annulé.";
                    self.error = Some(error.into());
                    return Err(error.into());
                }
            }
        };

        generation.status = VoiceoverCandidateStatus::Candidate;
        generation.source_text = generation.source_text.trim().to_owned();
        self.pending_voiceover_generation = Some(generation);
        self.pending_voiceover_replace_clip_id = replace_candidate_clip_id;
        self.pending_voiceover_track_to_create = voiceover_track_to_create;
        self.gemini_import_expected_sha256 = expected_sha256.map(str::to_ascii_lowercase);
        self.error = None;
        self.start_asset_import_at(
            path,
            ImportIntent::Audio(AudioClipKind::Voiceover),
            Some(insert_start_us),
            Some(track_id),
            false,
            None,
            true,
            None,
            ctx,
        );
        if self.import_rx.is_some() {
            Ok(())
        } else {
            self.pending_voiceover_generation = None;
            self.pending_voiceover_replace_clip_id = None;
            self.pending_voiceover_track_to_create = None;
            self.gemini_import_expected_sha256 = None;
            Err(self
                .error
                .clone()
                .unwrap_or_else(|| "L’import de la voix n’a pas pu démarrer.".into()))
        }
    }

    pub fn validate_voiceover_candidate(&mut self, clip_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(clip) = self.active.as_ref().and_then(|composition| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
        }) else {
            return false;
        };
        if clip.kind != AudioClipKind::Voiceover
            || clip
                .voiceover_generation
                .as_ref()
                .is_none_or(|metadata| metadata.status != VoiceoverCandidateStatus::Candidate)
        {
            return false;
        }
        self.snapshot_undo();
        if let Some(clip) = self.active.as_mut().and_then(|composition| {
            composition
                .audio_clips
                .iter_mut()
                .find(|clip| clip.clip_id == clip_id)
        }) {
            if let Some(metadata) = clip.voiceover_generation.as_mut() {
                metadata.status = VoiceoverCandidateStatus::Validated;
            }
        }
        if self.temporary_soloed_voiceover_clip_id.as_deref() == Some(clip_id) {
            self.temporary_soloed_voiceover_clip_id = None;
        }
        self.selected_clip_id = Some(clip_id.to_owned());
        self.mark_changed();
        self.notice = Some("Voix off validée sur la timeline.".into());
        true
    }

    pub fn toggle_temporary_voiceover_solo(&mut self, clip_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(clip) = self.active.as_ref().and_then(|composition| {
            composition.audio_clips.iter().find(|clip| {
                clip.clip_id == clip_id
                    && clip.kind == AudioClipKind::Voiceover
                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status == VoiceoverCandidateStatus::Candidate
                    })
            })
        }) else {
            return false;
        };
        let track_id = clip.track_id.clone();
        let already_soloed_track = self.temporary_solo_track_id() == Some(track_id.as_str());
        self.temporary_soloed_voiceover_clip_id =
            (!already_soloed_track).then(|| clip_id.to_owned());
        self.selected_clip_id = Some(clip_id.to_owned());
        self.selected_track_id = Some(track_id);
        self.notice = Some(if self.temporary_soloed_voiceover_clip_id.is_some() {
            "Écoute solo de la piste Voix activée.".into()
        } else {
            "Écoute solo désactivée.".into()
        });
        true
    }

    pub fn temporary_soloed_voiceover_clip_id(&self) -> Option<&str> {
        let clip_id = self.temporary_soloed_voiceover_clip_id.as_deref()?;
        self.active
            .as_ref()?
            .audio_clips
            .iter()
            .find(|clip| {
                clip.clip_id == clip_id
                    && clip.kind == AudioClipKind::Voiceover
                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status == VoiceoverCandidateStatus::Candidate
                    })
            })
            .map(|clip| clip.clip_id.as_str())
    }

    pub fn temporary_solo_track_id(&self) -> Option<&str> {
        let clip_id = self.temporary_soloed_voiceover_clip_id()?;
        self.active
            .as_ref()?
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| clip.track_id.as_str())
    }

    pub fn voiceover_candidate_track_is_soloed(&self, clip_id: &str) -> bool {
        let Some(track_id) = self.active.as_ref().and_then(|composition| {
            composition
                .audio_clips
                .iter()
                .find(|clip| {
                    clip.clip_id == clip_id
                        && clip.kind == AudioClipKind::Voiceover
                        && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                            metadata.status == VoiceoverCandidateStatus::Candidate
                        })
                })
                .map(|clip| clip.track_id.as_str())
        }) else {
            return false;
        };
        self.temporary_solo_track_id() == Some(track_id)
    }

    pub(crate) fn reject_proposal_preview_edit(&mut self) {
        self.error = Some(
            "Le preview d’une variante est en cours; l’édition du montage est temporairement désactivée."
                .into(),
        );
    }

    pub fn ensure_loaded(&mut self, project_id: &str, ctx: &egui::Context) {
        if self.project_id != project_id {
            if self.proposal_preview_read_only {
                self.reject_proposal_preview_edit();
                return;
            }
            self.switch_project(project_id);
        }
        if self.loaded_project_id == project_id
            || self.loading
            || self.load_failed
            || project_id.trim().is_empty()
        {
            return;
        }

        self.loading = true;
        self.load_failed = false;
        self.error = None;
        let project_id = project_id.to_owned();
        let worker_project_id = project_id.clone();
        let (tx, rx) = mpsc::channel();
        self.load_rx = Some(rx);
        let spawned = thread::Builder::new()
            .name("studio-composition-load".into())
            .spawn(move || {
                let result = StudioStore::open()
                    .and_then(|store| store.list_compositions(&worker_project_id));
                let _ = tx.send(CompositionLoadMessage { project_id, result });
            });
        if let Err(error) = spawned {
            self.loading = false;
            self.load_failed = true;
            self.load_rx = None;
            self.error = Some(format!(
                "Impossible de lancer le chargement du montage : {error}"
            ));
        }
        ctx.request_repaint_after(Duration::from_millis(150));
    }

    pub fn switch_project(&mut self, project_id: &str) {
        if self.project_id == project_id {
            return;
        }
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_context_change();
            selection.take_notice()
        };
        let _ = self.timeline_tools.stop_recording();
        self.timeline_tools.cancel_link();

        let outgoing_cache = self.take_project_cache();
        let previous_cache = self.inactive_project_cache.take();
        let (restored_cache, previous_cache) = match previous_cache {
            Some(cache) if cache.project_id == project_id => (Some(cache), None),
            cache => (None, cache),
        };
        self.inactive_project_cache = outgoing_cache.or(previous_cache);

        self.project_id = project_id.to_owned();
        self.auto_blank_ephemeral = false;
        self.pending_new_chronology_after_save = false;
        self.pending_library_media_imports.clear();
        self.compositions.clear();
        self.active = None;
        self.selected_clip_id = None;
        self.selected_track_id = None;
        self.playhead_us = 0;
        self.work_area = None;
        self.dirty = false;
        self.saving = false;
        self.loading = false;
        self.load_failed = false;
        self.cached_state_stale = false;
        self.proposal_preview_read_only = false;
        self.error = None;
        self.notice = share_notice;
        self.edit_revision = 0;
        self.loaded_project_id.clear();
        self.load_rx = None;
        self.save_rx = None;
        self.file_dialog_rx = None;
        self.file_dialog_intent = None;
        self.file_dialog_track_id = None;
        self.file_dialog_context = None;
        self.missing_asset_removal_rx = None;
        self.pending_missing_asset_removal = None;
        self.import_rx = None;
        self.gemini_import_expected_sha256 = None;
        self.pending_voiceover_generation = None;
        self.pending_voiceover_replace_clip_id = None;
        self.pending_voiceover_track_to_create = None;
        self.temporary_soloed_voiceover_clip_id = None;
        self.pending_voiceover_generation = None;
        self.pending_voiceover_replace_clip_id = None;
        self.pending_voiceover_track_to_create = None;
        self.temporary_soloed_voiceover_clip_id = None;
        self.saving_revision = None;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        self.timeline_drag = None;
        self.timeline_drag_history = None;
        self.video_preview_textures.clear();
        self.video_preview_attempted.clear();
        self.video_preview_errors.clear();
        self.video_preview_rx = None;
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.waveform_textures.clear();
        self.waveform_attempted.clear();
        self.waveform_rx = None;
        self.peak_profiles.clear();
        self.peak_attempted.clear();
        self.peak_rx = None;
        self.sync_rx = None;
        self.sync_at = Instant::now();

        if let Some(cache) = restored_cache {
            self.compositions = cache.compositions;
            self.active = cache.active;
            self.asset_path_statuses = cache.asset_path_statuses;
            self.asset_path_fingerprints = cache.asset_path_fingerprints;
            self.video_preview_textures = cache.video_preview_textures;
            self.video_preview_attempted = cache.video_preview_attempted;
            self.video_preview_errors = cache.video_preview_errors;
            self.waveform_textures = cache.waveform_textures;
            self.waveform_attempted = cache.waveform_attempted;
            self.peak_profiles = cache.peak_profiles;
            self.peak_attempted = cache.peak_attempted;
            self.cached_state_stale = true;
        }
    }

    fn take_project_cache(&mut self) -> Option<CompositionProjectCache> {
        if self.project_id.is_empty()
            || self.dirty
            || self.saving
            || (self.compositions.is_empty()
                && self.active.is_none()
                && self.video_preview_textures.is_empty()
                && self.waveform_textures.is_empty()
                && self.peak_profiles.is_empty())
        {
            return None;
        }

        let mut video_preview_textures = std::mem::take(&mut self.video_preview_textures);
        let mut waveform_textures = std::mem::take(&mut self.waveform_textures);
        limit_texture_cache(&mut video_preview_textures, 24 * 1024 * 1024, None);
        limit_texture_cache(&mut waveform_textures, 24 * 1024 * 1024, None);
        // Les crêtes tiennent dans un fichier recalculé : au-delà du budget,
        // tout est jeté plutôt que de trier arbitrairement un HashMap.
        const MAX_CACHED_PEAK_BUCKETS: usize = 2_000_000;
        let mut peak_profiles = std::mem::take(&mut self.peak_profiles);
        if peak_profiles
            .values()
            .map(|profile| profile.peaks.len())
            .sum::<usize>()
            > MAX_CACHED_PEAK_BUCKETS
        {
            peak_profiles.clear();
        }
        let video_preview_errors = std::mem::take(&mut self.video_preview_errors);
        let mut video_preview_attempted = std::mem::take(&mut self.video_preview_attempted);
        video_preview_attempted.retain(|key| {
            video_preview_textures.contains_key(key) || video_preview_errors.contains_key(key)
        });
        let mut waveform_attempted = std::mem::take(&mut self.waveform_attempted);
        waveform_attempted.retain(|key| waveform_textures.contains_key(key));
        let mut peak_attempted = std::mem::take(&mut self.peak_attempted);
        peak_attempted.retain(|key| peak_profiles.contains_key(key));

        Some(CompositionProjectCache {
            project_id: self.project_id.clone(),
            compositions: std::mem::take(&mut self.compositions),
            active: self.active.take(),
            asset_path_statuses: std::mem::take(&mut self.asset_path_statuses),
            asset_path_fingerprints: std::mem::take(&mut self.asset_path_fingerprints),
            video_preview_textures,
            video_preview_attempted,
            video_preview_errors,
            waveform_textures,
            waveform_attempted,
            peak_profiles,
            peak_attempted,
        })
    }

    pub fn prepare_project_change(&mut self) -> Result<(), String> {
        if self.proposal_preview_read_only {
            return Err("Le preview d’une variante est en cours. Attends sa fin avant de changer de projet.".into());
        }
        if self.dirty {
            self.start_save();
            return Err("Le montage est en cours de sauvegarde. Attends sa confirmation avant de changer de projet.".into());
        }
        if self.saving {
            return Err("Le montage est encore en cours de sauvegarde. Attends sa confirmation avant de changer de projet.".into());
        }
        if self.timeline_tools.recording_active() {
            return Err(
                "L’enregistrement micro est encore en cours. Arrête-le avant de changer de projet."
                    .into(),
            );
        }
        if self.file_dialog_rx.is_some()
            || self.import_rx.is_some()
            || self.missing_asset_removal_rx.is_some()
        {
            return Err("L’import d’un média est encore en cours. Attends sa fin avant de changer de projet.".into());
        }
        Ok(())
    }

    pub fn retry_load(&mut self, ctx: &egui::Context) {
        if !self.load_failed || self.loading {
            return;
        }
        self.load_failed = false;
        self.loaded_project_id.clear();
        let project_id = self.project_id.clone();
        self.ensure_loaded(&project_id, ctx);
    }

    pub fn request_reload(&mut self, ctx: &egui::Context) {
        if self.loading || self.saving || self.dirty {
            return;
        }
        self.load_failed = false;
        self.loaded_project_id.clear();
        let project_id = self.project_id.clone();
        self.ensure_loaded(&project_id, ctx);
    }

    pub fn poll_workers(&mut self, ctx: &egui::Context) {
        self.poll_chronology_order(ctx);
        self.poll_external_compositions(ctx);
        self.poll_asset_path_scan(ctx);
        self.poll_missing_asset_removal(ctx);
        self.poll_video_preview(ctx);
        self.poll_waveform(ctx);
        self.poll_peaks(ctx);
        self.poll_scene_split(ctx);
        self.poll_file_dialog(ctx);
        self.poll_recording(ctx);
        self.poll_asset_import(ctx);
        if let Some(rx) = &self.load_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if message.project_id == self.project_id {
                        self.loading = false;
                        match message.result {
                            Ok(compositions) => {
                                let project_id = message.project_id.clone();
                                self.loaded_project_id = project_id.clone();
                                self.load_failed = false;
                                let active_id = self
                                    .active
                                    .as_ref()
                                    .map(|active| active.composition_id.as_str());
                                let next = active_id
                                    .and_then(|active_id| {
                                        compositions
                                            .iter()
                                            .find(|item| item.composition_id.as_str() == active_id)
                                    })
                                    .cloned()
                                    .or_else(|| compositions.first().cloned());
                                let blank = compositions.is_empty().then(|| {
                                    self.active
                                        .as_ref()
                                        .filter(|active| {
                                            self.auto_blank_ephemeral
                                                && active.project_id == project_id
                                        })
                                        .cloned()
                                        .unwrap_or_else(|| {
                                            Composition::blank_with_aspect_ratio(
                                                &project_id,
                                                "Montage 1",
                                                CompositionAspectRatio::Landscape16x9,
                                            )
                                        })
                                });
                                self.compositions = compositions;
                                self.set_active_after_load(blank.clone().or(next));
                                if let Some(blank) = blank {
                                    self.compositions.push(blank);
                                    self.auto_blank_ephemeral = true;
                                }
                                self.cached_state_stale = false;
                            }
                            Err(error) => {
                                self.load_failed = true;
                                self.error = Some(error);
                            }
                        }
                    }
                    self.load_rx = None;
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.loading = false;
                    self.load_failed = true;
                    self.load_rx = None;
                    self.error = Some("Le chargement de la composition s’est interrompu.".into());
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }

        let mut finish_pending_new_chronology = false;
        if let Some(rx) = &self.save_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if message.project_id == self.project_id {
                        self.saving = false;
                        self.saving_revision = None;
                        match message.result {
                            Ok(saved) => {
                                let active_matches = self.active.as_ref().is_some_and(|active| {
                                    active.composition_id == message.composition_id
                                });
                                let mut latest_off_active = None;
                                if let Some(item) = self
                                    .compositions
                                    .iter_mut()
                                    .find(|item| item.composition_id == message.composition_id)
                                {
                                    if composition_payload_matches(item, &saved) {
                                        *item = saved.clone();
                                    } else {
                                        item.revision = saved.revision;
                                        if !active_matches {
                                            latest_off_active = Some(item.clone());
                                        }
                                    }
                                }
                                let active_has_newer_content = if let Some(active) =
                                    &mut self.active
                                    && active.composition_id == message.composition_id
                                {
                                    let changed = !composition_payload_matches(active, &saved);
                                    active.revision = saved.revision;
                                    if !changed {
                                        active.updated_at_ms = saved.updated_at_ms;
                                    }
                                    changed
                                } else {
                                    false
                                };
                                if active_matches
                                    && self.edit_revision == message.edit_revision
                                    && !active_has_newer_content
                                {
                                    self.dirty = false;
                                    self.error = None;
                                    self.notice = Some("Montage enregistré".into());
                                    self.auto_blank_ephemeral = false;
                                    if self.pending_new_chronology_after_save {
                                        self.pending_new_chronology_after_save = false;
                                        finish_pending_new_chronology = true;
                                    }
                                } else if active_matches {
                                    self.dirty = true;
                                } else if let Some(latest) = latest_off_active {
                                    self.start_chronology_save(latest);
                                }
                            }
                            Err(error) => {
                                if self.active.as_ref().is_some_and(|active| {
                                    active.composition_id == message.composition_id
                                }) {
                                    self.dirty = true;
                                }
                                self.error = Some(error);
                            }
                        }
                    }
                    self.save_rx = None;
                    ctx.request_repaint();
                    if finish_pending_new_chronology {
                        self.create_new_chronology();
                    }
                    if self.dirty && !self.saving && self.error.is_none() {
                        self.start_save();
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.saving = false;
                    self.saving_revision = None;
                    self.save_rx = None;
                    self.dirty = true;
                    self.error =
                        Some("La sauvegarde du montage s’est interrompue. Réessaie.".into());
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }

        let mut pending_chronology_saves = Vec::new();
        for (composition_id, rx) in std::mem::take(&mut self.chronology_save_rx) {
            match rx.try_recv() {
                Ok(Ok(saved)) => {
                    if let Some(slot) = self
                        .compositions
                        .iter_mut()
                        .find(|composition| composition.composition_id == composition_id)
                    {
                        *slot = saved.clone();
                    }
                    if let Some(active) = self
                        .active
                        .as_mut()
                        .filter(|active| active.composition_id == composition_id)
                    {
                        active.revision = saved.revision;
                        active.updated_at_ms = saved.updated_at_ms;
                    }
                    ctx.request_repaint();
                }
                Ok(Err(error)) => {
                    self.error = Some(error);
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.error =
                        Some("L’enregistrement du nom de chronologie s’est interrompu.".into());
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => {
                    pending_chronology_saves.push((composition_id, rx));
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
            }
        }
        self.chronology_save_rx = pending_chronology_saves;

        let mut pending_chronology_deletes = Vec::new();
        for (index, removed, rx) in std::mem::take(&mut self.chronology_delete_rx) {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    if removed.project_id == self.project_id {
                        self.compositions
                            .retain(|item| item.composition_id != removed.composition_id);
                    }
                    if self.error.as_deref().is_some_and(|message| {
                        message == CHRONOLOGY_DELETE_PENDING_MESSAGE
                            || message == CHRONOLOGY_REORDER_PENDING_MESSAGE
                    }) {
                        self.error = None;
                    }
                    ctx.request_repaint();
                }
                Ok(Err(error)) => {
                    if removed.project_id == self.project_id
                        && !self
                            .compositions
                            .iter()
                            .any(|item| item.composition_id == removed.composition_id)
                    {
                        self.compositions
                            .insert(index.min(self.compositions.len()), removed);
                    }
                    self.error = Some(error);
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    if removed.project_id == self.project_id
                        && !self
                            .compositions
                            .iter()
                            .any(|item| item.composition_id == removed.composition_id)
                    {
                        self.compositions
                            .insert(index.min(self.compositions.len()), removed);
                    }
                    self.error = Some("La suppression de la chronologie s’est interrompue.".into());
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => {
                    pending_chronology_deletes.push((index, removed, rx));
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
            }
        }
        self.chronology_delete_rx = pending_chronology_deletes;
        self.start_next_queued_media_import(ctx);
    }

    fn poll_chronology_order(&mut self, ctx: &egui::Context) {
        if let Some((project_id, previous_order, order)) = self.pending_chronology_order_save.take()
        {
            let (tx, rx) = mpsc::channel();
            let worker_project_id = project_id.clone();
            self.chronology_order_save_rx
                .push((project_id.clone(), previous_order.clone(), rx));
            if let Err(error) = thread::Builder::new()
                .name("studio-chronology-order-save".into())
                .spawn(move || {
                    let result = StudioStore::open().and_then(|mut store| {
                        store.save_composition_order(&worker_project_id, &order)
                    });
                    let _ = tx.send(result);
                })
            {
                self.chronology_order_save_rx
                    .retain(|(pending_project_id, _, _)| pending_project_id != &project_id);
                self.restore_chronology_order(&project_id, &previous_order);
                if project_id == self.project_id {
                    self.error = Some(format!(
                        "Impossible de lancer l’enregistrement de l’ordre : {error}"
                    ));
                }
            }
        }

        let mut pending = Vec::new();
        for (project_id, previous_order, rx) in std::mem::take(&mut self.chronology_order_save_rx) {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    if project_id == self.project_id
                        && self.error.as_deref() == Some(CHRONOLOGY_ORDER_SAVE_PENDING_MESSAGE)
                    {
                        self.error = None;
                    }
                    ctx.request_repaint();
                }
                Ok(Err(error)) => {
                    self.restore_chronology_order(&project_id, &previous_order);
                    if project_id == self.project_id {
                        self.error = Some(error);
                    }
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.restore_chronology_order(&project_id, &previous_order);
                    if project_id == self.project_id {
                        self.error = Some(
                            "L’enregistrement de l’ordre des chronologies s’est interrompu.".into(),
                        );
                    }
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => {
                    pending.push((project_id, previous_order, rx));
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
            }
        }
        self.chronology_order_save_rx = pending;
    }

    fn restore_chronology_order(&mut self, project_id: &str, order: &[String]) {
        let order_by_id = order
            .iter()
            .enumerate()
            .map(|(index, composition_id)| (composition_id.as_str(), index))
            .collect::<HashMap<_, _>>();
        let restore = |compositions: &mut Vec<Composition>| {
            compositions.sort_by_key(|composition| {
                order_by_id
                    .get(composition.composition_id.as_str())
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        };
        if self.project_id == project_id {
            restore(&mut self.compositions);
        }
        if let Some(cache) = self
            .inactive_project_cache
            .as_mut()
            .filter(|cache| cache.project_id == project_id)
        {
            restore(&mut cache.compositions);
            self.cached_state_stale = true;
        }
    }

    fn chronology_order_save_pending_for(&self, project_id: &str) -> bool {
        self.pending_chronology_order_save
            .as_ref()
            .is_some_and(|(pending_project_id, _, _)| pending_project_id == project_id)
            || self
                .chronology_order_save_rx
                .iter()
                .any(|(pending_project_id, _, _)| pending_project_id == project_id)
    }

    fn sync_result_is_current(&self, project_id: &str, revision: u64) -> bool {
        project_id == self.project_id
            && revision == self.edit_revision
            && !self.dirty
            && !self.saving
            && !self.loading
            && !self.load_failed
            && !self.proposal_preview_read_only
            && !self.media_import_pending()
            && self.timeline_drag.is_none()
            // External snapshots must not replace a list while deletion is pending.
            && self.chronology_delete_rx.is_empty()
            // Nor may a stale snapshot erase an order that is being persisted.
            && !self.chronology_order_save_pending_for(project_id)
    }

    fn clear_external_sync_error(&mut self) {
        if self
            .error
            .as_deref()
            .is_some_and(|message| message.starts_with(EXTERNAL_SYNC_ERROR_PREFIX))
        {
            self.error = None;
        }
        if self
            .notice
            .as_deref()
            .is_some_and(|message| message.starts_with(EXTERNAL_SYNC_ERROR_PREFIX))
        {
            self.notice = None;
        }
    }

    fn report_external_sync_error(&mut self, message: String) {
        self.error.get_or_insert_with(|| message.clone());
        self.notice = Some(message);
    }

    fn poll_external_compositions(&mut self, ctx: &egui::Context) {
        if let Some((sync_project_id, revision, rx)) = &self.sync_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if message.project_id == *sync_project_id
                        && self.sync_result_is_current(sync_project_id, *revision)
                    {
                        let compositions = match message.result {
                            Ok(compositions) => compositions,
                            Err(error) => {
                                let message = format!("{EXTERNAL_SYNC_ERROR_PREFIX} {error:#}");
                                self.report_external_sync_error(message);
                                self.sync_rx = None;
                                self.sync_at = Instant::now();
                                ctx.request_repaint();
                                return;
                            }
                        };
                        let next = self
                            .active
                            .as_ref()
                            .and_then(|active| {
                                compositions
                                    .iter()
                                    .find(|item| item.composition_id == active.composition_id)
                            })
                            .cloned()
                            .or_else(|| {
                                if self.auto_blank_ephemeral {
                                    compositions
                                        .first()
                                        .cloned()
                                        .or_else(|| self.active.clone())
                                } else if self.active.is_none() {
                                    compositions.first().cloned()
                                } else {
                                    None
                                }
                            });
                        let changed = match (&self.active, &next) {
                            (Some(a), Some(b)) => {
                                a.composition_id != b.composition_id || a.revision != b.revision
                            }
                            (Some(_), None) | (None, Some(_)) => true,
                            _ => false,
                        };
                        let same_active_composition =
                            self.active.as_ref().zip(next.as_ref()).is_some_and(
                                |(current, updated)| {
                                    current.composition_id == updated.composition_id
                                },
                            );
                        self.compositions = compositions;
                        if self.auto_blank_ephemeral && self.compositions.is_empty() {
                            if let Some(active) = self.active.as_ref() {
                                self.compositions.push(active.clone());
                            }
                        }
                        self.clear_external_sync_error();
                        if changed {
                            let playhead = self.playhead_us;
                            let selection = self.selected_clip_id.clone();
                            let selected_track = self.selected_track_id.clone();
                            let work_area = self.work_area.clone();
                            let active_was_removed = self.active.is_some() && next.is_none();
                            self.set_active_after_load(next);
                            self.selected_clip_id = selection;
                            self.clear_stale_selection();
                            self.set_playhead_us(playhead);
                            if same_active_composition {
                                if selected_track.as_ref().is_some_and(|track_id| {
                                    self.active.as_ref().is_some_and(|active| {
                                        active
                                            .tracks
                                            .iter()
                                            .any(|track| &track.track_id == track_id)
                                    })
                                }) {
                                    self.selected_track_id = selected_track;
                                }
                                let work_area_tracks_still_exist = work_area
                                    .as_ref()
                                    .and_then(|area| area.track_ids.as_ref())
                                    .is_none_or(|track_ids| {
                                        self.active.as_ref().is_some_and(|active| {
                                            track_ids.iter().all(|track_id| {
                                                active
                                                    .tracks
                                                    .iter()
                                                    .any(|track| &track.track_id == track_id)
                                            })
                                        })
                                    });
                                if work_area_tracks_still_exist {
                                    self.work_area = work_area;
                                }
                            }
                            self.notice = Some(if active_was_removed {
                                "Le montage actif a été supprimé depuis une autre session.".into()
                            } else {
                                "Montage actualisé depuis les modifications externes.".into()
                            });
                        }
                    }
                    self.sync_rx = None;
                    self.sync_at = Instant::now();
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    if self.sync_result_is_current(sync_project_id, *revision) {
                        let message = format!(
                            "{EXTERNAL_SYNC_ERROR_PREFIX} le worker s’est interrompu avant de renvoyer un résultat."
                        );
                        self.report_external_sync_error(message);
                    }
                    self.sync_rx = None;
                    self.sync_at = Instant::now();
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150));
                }
            }
        }
        if self.sync_rx.is_none()
            && !self.loading
            && !self.load_failed
            && !self.dirty
            && !self.saving
            && !self.proposal_preview_read_only
            && !self.media_import_pending()
            && self.timeline_drag.is_none()
            && self.chronology_delete_rx.is_empty()
            && !self.project_id.is_empty()
            && self.loaded_project_id == self.project_id
            && self.sync_at.elapsed() >= Duration::from_secs(2)
        {
            let project_id = self.project_id.clone();
            let worker_project_id = project_id.clone();
            let (tx, rx) = mpsc::channel();
            match thread::Builder::new()
                .name("studio-timeline-sync".into())
                .spawn(move || {
                    let result = StudioStore::open()
                        .and_then(|store| store.list_compositions(&worker_project_id));
                    let _ = tx.send(CompositionLoadMessage {
                        project_id: worker_project_id,
                        result,
                    });
                }) {
                Ok(_) => self.sync_rx = Some((project_id, self.edit_revision, rx)),
                Err(error) => self.report_external_sync_error(format!(
                    "{EXTERNAL_SYNC_ERROR_PREFIX} impossible de démarrer le worker : {error}"
                )),
            }
            self.sync_at = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(2));
    }

    pub fn retry_save(&mut self) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.dirty && !self.saving {
            self.error = None;
            self.start_save();
        }
    }

    pub fn request_video_import(&mut self, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.request_file_import(ImportIntent::Video, ctx);
    }

    pub fn request_opentoonz_animation_import(&mut self, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error =
                Some("Sélectionne un projet avant d’importer une animation OpenToonz.".into());
            return;
        }
        self.open_media_file_dialog(ImportIntent::OpenToonzAnimation, None, None, ctx);
    }

    pub fn request_media_import(&mut self, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.loading || self.load_failed || self.active.is_none() {
            self.error =
                Some("Attends la fin du chargement du montage avant d’importer un média.".into());
            return;
        }
        self.request_file_import(ImportIntent::AnyMedia, ctx);
    }

    pub fn request_media_import_from_paths(
        &mut self,
        paths: Vec<PathBuf>,
        ctx: &egui::Context,
    ) -> usize {
        if self.read_only() {
            self.reject_read_only_edit();
            return 0;
        }
        if self.loading || self.load_failed {
            self.error =
                Some("Attends la fin du chargement du montage avant d’importer des médias.".into());
            return 0;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return 0;
        }
        let Some(composition) = self.active.as_ref() else {
            self.error = Some("Ouvre un montage actif avant d’ajouter des médias.".into());
            return 0;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let mut supported = 0;
        let mut unsupported = 0;
        for path in paths {
            if let Some(intent) = media_import_intent_for_path(&path) {
                self.pending_library_media_imports
                    .push_back(PendingLibraryMediaImport {
                        project_id: project_id.clone(),
                        composition_id: composition_id.clone(),
                        path,
                        intent,
                    });
                supported += 1;
            } else {
                unsupported += 1;
            }
        }
        if supported == 0 {
            if unsupported > 0 {
                self.error = Some(
                    "Formats acceptés : vidéo MP4, audio AAC/FLAC/M4A/MP3/OGG/OPUS/WAV et images prises en charge.".into(),
                );
            }
            return 0;
        }
        if unsupported > 0 {
            self.notice = Some(format!(
                "{} média(s) pris en charge ajouté(s) à la file; {} fichier(s) ignoré(s) car leur format n’est pas pris en charge.",
                supported, unsupported
            ));
        }
        self.start_next_queued_media_import(ctx);
        supported
    }

    fn start_next_queued_media_import(&mut self, ctx: &egui::Context) {
        if self.dirty && !self.saving && self.error.is_none() {
            self.start_save();
        }
        if self.read_only()
            || self.loading
            || self.load_failed
            || self.dirty
            || self.saving
            || self.file_dialog_rx.is_some()
            || self.import_rx.is_some()
            || self.missing_asset_removal_rx.is_some()
            || self.timeline_tools.recording_active()
        {
            return;
        }
        while let Some(pending) = self.pending_library_media_imports.pop_front() {
            let composition_matches = self
                .active
                .as_ref()
                .is_some_and(|composition| composition.composition_id == pending.composition_id);
            if pending.project_id != self.project_id || !composition_matches {
                self.notice = Some(
                    "Un import en attente a été ignoré car le projet ou le montage actif a changé."
                        .into(),
                );
                continue;
            }
            self.start_asset_import_at(
                pending.path,
                pending.intent,
                None,
                None,
                false,
                None,
                false,
                None,
                ctx,
            );
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }
    }

    pub fn request_image_import_from_path(&mut self, path: PathBuf, ctx: &egui::Context) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return false;
        }
        if self.project_id.trim().is_empty() || self.active.is_none() {
            self.error = Some("Ouvre un montage actif avant d’ajouter ce média.".into());
            return false;
        }
        self.start_asset_import_at(
            path,
            ImportIntent::Image,
            Some(self.playhead_us),
            self.selected_track_id.clone(),
            false,
            None,
            true,
            None,
            ctx,
        );
        self.import_rx.is_some()
    }

    /// Jumeau vidéo de `request_image_import_from_path` : le sourcing distant
    /// (Pixabay / Pexels) fournit un MP4 déjà posé dans le hub projet, il n'y a
    /// donc pas de boîte de dialogue à ouvrir.
    pub fn request_video_import_from_path(&mut self, path: PathBuf, ctx: &egui::Context) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return false;
        }
        if self.project_id.trim().is_empty() || self.active.is_none() {
            self.error = Some("Ouvre un montage actif avant d’ajouter ce média.".into());
            return false;
        }
        self.start_asset_import_at(
            path,
            ImportIntent::Video,
            Some(self.playhead_us),
            self.selected_track_id.clone(),
            false,
            None,
            true,
            None,
            ctx,
        );
        self.import_rx.is_some()
    }

    pub fn request_image_asset_import_from_path(
        &mut self,
        path: PathBuf,
        expected_sha256: Option<String>,
        ctx: &egui::Context,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return false;
        }
        if self.project_id.trim().is_empty() || self.active.is_none() {
            self.error = Some("Ouvre un montage actif avant d’ajouter ce média.".into());
            return false;
        }
        self.start_asset_import_at(
            path,
            ImportIntent::Image,
            None,
            None,
            false,
            None,
            false,
            expected_sha256,
            ctx,
        );
        self.import_rx.is_some()
    }

    pub fn request_audio_import(&mut self, kind: AudioClipKind, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.request_file_import(ImportIntent::Audio(kind), ctx);
    }

    pub fn request_missing_asset_replacement(&mut self, asset_id: &str, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        let Some(asset) = self
            .active
            .as_ref()
            .and_then(|composition| composition.asset(asset_id))
        else {
            self.error = Some("La source à remplacer n’existe plus dans ce montage.".into());
            return;
        };
        if self.media_path_check_retry_blocked(&asset.path) {
            self.error = Some(
                "La vérification de ce chemin a expiré; réessaie après un court délai.".into(),
            );
            return;
        }
        if self.asset_path_unavailable(asset_id, &asset.path).is_none() {
            self.error =
                Some("Cette source est de nouveau accessible; actualise le bac Médias.".into());
            return;
        }
        let intent = match asset.kind {
            CompositionAssetKind::Image => ImportIntent::Image,
            CompositionAssetKind::Video => ImportIntent::Video,
            CompositionAssetKind::Audio => ImportIntent::Audio(AudioClipKind::Music),
        };
        self.open_media_file_dialog(intent, None, Some(asset_id.to_owned()), ctx);
    }

    pub fn pending_missing_asset_removal(&self) -> Option<&str> {
        self.pending_missing_asset_removal.as_deref()
    }

    pub fn missing_asset_removal_check_pending(&self, asset_id: &str) -> bool {
        self.pending_missing_asset_removal.as_deref() == Some(asset_id)
            && self.missing_asset_removal_rx.is_some()
    }

    pub fn request_missing_asset_removal_confirmation(&mut self, asset_id: &str) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return;
        }
        let Some(asset) = self
            .active
            .as_ref()
            .and_then(|composition| composition.asset(asset_id))
            .cloned()
        else {
            self.error = Some("La source à retirer n’existe plus dans ce montage.".into());
            return;
        };
        if self.asset_path_unavailable(asset_id, &asset.path).is_none() {
            self.error =
                Some("Le chemin doit être vérifié dans le bac Médias avant son retrait.".into());
            return;
        }
        self.pending_missing_asset_removal = Some(asset_id.to_owned());
    }

    pub fn cancel_missing_asset_removal(&mut self) {
        self.pending_missing_asset_removal = None;
        self.missing_asset_removal_rx = None;
    }

    pub fn remove_missing_asset(&mut self, asset_id: &str, ctx: &egui::Context) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return false;
        }
        if self.pending_missing_asset_removal.as_deref() != Some(asset_id) {
            self.error = Some("Confirme le retrait de la source avant de continuer.".into());
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            self.pending_missing_asset_removal = None;
            self.error = Some("Le montage actif a changé; le retrait est annulé.".into());
            return false;
        };
        let Some(asset) = composition.asset(asset_id) else {
            self.pending_missing_asset_removal = None;
            self.error = Some("La source à retirer n’existe plus dans ce montage.".into());
            return false;
        };
        if self.media_path_check_retry_blocked(&asset.path) {
            self.error = Some(
                "La vérification de ce chemin a expiré; réessaie après un court délai.".into(),
            );
            return false;
        }
        let source = replacement_source_identity(asset);
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let (tx, rx) = mpsc::channel();
        self.missing_asset_removal_rx = Some(rx);
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-missing-media-removal-check".into())
            .spawn(move || {
                let check = inspect_media_asset(&source.path, &source.sha256, None);
                let _ = tx.send(MissingAssetRemovalMessage {
                    project_id,
                    composition_id,
                    source,
                    check,
                });
                ctx.request_repaint();
            })
        {
            self.missing_asset_removal_rx = None;
            self.error = Some(format!(
                "Impossible de vérifier la source avant son retrait : {error}"
            ));
            return false;
        }
        false
    }

    fn commit_missing_asset_removal(&mut self, source: &ReplacementSourceIdentity) -> bool {
        let Some(mut updated) = self.active.clone() else {
            self.pending_missing_asset_removal = None;
            self.error = Some("Le montage actif a changé; le retrait est annulé.".into());
            return false;
        };
        let Some(asset) = updated.asset(&source.asset_id).cloned() else {
            self.pending_missing_asset_removal = None;
            self.error = Some("La source à retirer n’existe plus dans ce montage.".into());
            return false;
        };
        if !asset_matches_identity(&asset, source) {
            self.pending_missing_asset_removal = None;
            self.error = Some("La source a changé; le retrait est annulé.".into());
            return false;
        }
        let (removed_clip_count, cleared_sequencer_slots) =
            match updated.remove_asset_cascade(&source.asset_id, true) {
                Ok(counts) => counts,
                Err(error) => {
                    self.error = Some(format!(
                        "La source ne peut pas être retirée sans invalider le montage : {error}"
                    ));
                    return false;
                }
            };

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_clip_id = self.selected_clip_id.take().filter(|clip_id| {
            self.active
                .as_ref()
                .is_some_and(|composition| composition.clip_exists(clip_id))
        });
        self.clear_stale_selection();
        self.invalidate_asset_previews();
        self.asset_path_statuses.remove(&source.asset_id);
        self.asset_path_fingerprints.remove(&source.asset_id);
        self.pending_missing_asset_removal = None;
        self.mark_changed();
        self.notice = Some(format!(
            "Source retirée avec {} clip(s) et {} emplacement(s) de séquenceur libéré(s). Le fichier reste sur le disque; Annuler restaure le montage.",
            removed_clip_count, cleared_sequencer_slots
        ));
        true
    }

    fn poll_missing_asset_removal(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.missing_asset_removal_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                self.missing_asset_removal_rx = None;
                let source_is_current = message.project_id == self.project_id
                    && self.active.as_ref().is_some_and(|composition| {
                        composition.composition_id == message.composition_id
                            && composition
                                .asset(&message.source.asset_id)
                                .is_some_and(|asset| asset_matches_identity(asset, &message.source))
                    })
                    && self.pending_missing_asset_removal.as_deref()
                        == Some(message.source.asset_id.as_str());
                if !source_is_current {
                    self.pending_missing_asset_removal = None;
                    self.error =
                        Some("La source ou le montage a changé; le retrait est annulé.".into());
                    ctx.request_repaint();
                    return;
                }

                let availability_changed = self
                    .asset_path_statuses
                    .get(&message.source.asset_id)
                    .filter(|(path, _)| path == &message.source.path)
                    .is_some_and(|(_, previous)| {
                        previous.is_some() != message.check.unavailable.is_some()
                    });
                let fingerprint_changed =
                    self.asset_path_fingerprints.get(&message.source.asset_id)
                        != message.check.fingerprint.as_ref();
                self.asset_path_statuses.insert(
                    message.source.asset_id.clone(),
                    (
                        message.source.path.clone(),
                        message.check.unavailable.clone(),
                    ),
                );
                if let Some(fingerprint) = message.check.fingerprint.clone() {
                    self.asset_path_fingerprints
                        .insert(message.source.asset_id.clone(), fingerprint);
                } else {
                    self.asset_path_fingerprints
                        .remove(&message.source.asset_id);
                }
                if availability_changed || fingerprint_changed {
                    self.invalidate_asset_previews();
                }

                if !message.check.verified {
                    if message.check.retry_after_timeout {
                        self.note_media_path_check_timeout(&message.source.path);
                    }
                    self.pending_missing_asset_removal = None;
                    self.error = Some(if message.check.retry_after_timeout {
                        "La vérification du chemin ne répond pas. Le retrait est annulé; tu peux continuer le montage et réessayer après une minute.".into()
                    } else {
                        "La vérification du chemin est temporairement indisponible. Le retrait est annulé; tu peux continuer le montage et réessayer.".into()
                    });
                } else if message.check.unavailable.is_none() {
                    self.pending_missing_asset_removal = None;
                    self.error = Some(
                        "Cette source est de nouveau accessible; le retrait est annulé.".into(),
                    );
                } else {
                    self.commit_missing_asset_removal(&message.source);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.missing_asset_removal_rx = None;
                self.pending_missing_asset_removal = None;
                self.error = Some("La vérification du média s’est interrompue.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
        }
    }

    fn commit_missing_asset_replacement(
        &mut self,
        source: &ReplacementSourceIdentity,
        mut replacement: CompositionAsset,
        source_check: AssetPathCheck,
        imported_fingerprint: Option<AssetPathFingerprint>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            remove_imported_asset(replacement);
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            remove_imported_asset(replacement);
            self.error = Some("Le montage actif a changé; le média importé a été écarté.".into());
            return false;
        };
        let Some(index) = updated
            .assets
            .iter()
            .position(|asset| asset.asset_id == source.asset_id)
        else {
            remove_imported_asset(replacement);
            self.error = Some("La source à remplacer n’existe plus dans ce montage.".into());
            return false;
        };
        if !asset_matches_identity(&updated.assets[index], source) {
            remove_imported_asset(replacement);
            self.error =
                Some("La source a changé pendant l’import; le remplacement est annulé.".into());
            return false;
        }
        if !source_check.verified {
            if source_check.retry_after_timeout {
                self.note_media_path_check_timeout(&source.path);
            }
            remove_imported_asset(replacement);
            self.error = Some(if source_check.retry_after_timeout {
                "La disponibilité de la source n’a pas pu être vérifiée. Le remplacement est annulé; tu peux continuer le montage et réessayer après une minute.".into()
            } else {
                "La disponibilité de la source est temporairement indisponible. Le remplacement est annulé; tu peux continuer le montage et réessayer.".into()
            });
            return false;
        }
        self.asset_path_statuses.insert(
            source.asset_id.clone(),
            (source.path.clone(), source_check.unavailable.clone()),
        );
        if let Some(fingerprint) = source_check.fingerprint.clone() {
            self.asset_path_fingerprints
                .insert(source.asset_id.clone(), fingerprint);
        } else {
            self.asset_path_fingerprints.remove(&source.asset_id);
        }
        if source_check.unavailable.is_none() {
            remove_imported_asset(replacement);
            self.error =
                Some("Cette source est de nouveau accessible; le remplacement est annulé.".into());
            return false;
        }
        if updated.assets[index].kind != replacement.kind || source.kind != replacement.kind {
            remove_imported_asset(replacement);
            self.error = Some("Le fichier choisi n’a pas le même type que la source.".into());
            return false;
        }

        replacement.asset_id = source.asset_id.clone();
        let replacement_name = replacement.name.clone();
        let replacement_path = replacement.path.clone();
        updated.assets[index] = replacement.clone();
        if let Err(error) = updated.validate() {
            remove_imported_asset(replacement);
            self.error = Some(format!(
                "Le média choisi ne peut pas remplacer cette source : {error}"
            ));
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.clear_stale_selection();
        self.invalidate_asset_previews();
        self.asset_path_statuses
            .insert(source.asset_id.clone(), (replacement_path, None));
        if let Some(fingerprint) = imported_fingerprint {
            self.asset_path_fingerprints
                .insert(source.asset_id.clone(), fingerprint);
        } else {
            self.asset_path_fingerprints.remove(&source.asset_id);
        }
        self.pending_missing_asset_removal = None;
        self.mark_changed();
        self.notice = Some(format!(
            "Source remplacée par « {replacement_name} ». Les clips existants restent liés au média."
        ));
        true
    }

    pub fn create_blank(&mut self, project_id: &str) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.dirty || self.saving {
            self.error = Some(
                "Enregistre les modifications du montage actif avant d’en créer un autre.".into(),
            );
            return;
        }
        if self.file_dialog_rx.is_some()
            || self.import_rx.is_some()
            || self.missing_asset_removal_rx.is_some()
        {
            self.error =
                Some("Attends la fin de l’import du média avant de créer un autre montage.".into());
            return;
        }
        if project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant de créer un montage.".into());
            return;
        }
        let composition = Composition::blank(project_id, "Montage sans titre");
        self.set_active(composition, true);
    }

    pub fn chronology_display_name(&self, composition_id: &str) -> String {
        let index = self
            .compositions
            .iter()
            .position(|composition| composition.composition_id == composition_id)
            .unwrap_or(0);
        let raw_name = self
            .compositions
            .iter()
            .find(|composition| composition.composition_id == composition_id)
            .or_else(|| {
                self.active
                    .as_ref()
                    .filter(|composition| composition.composition_id == composition_id)
            })
            .map(|composition| composition.name.as_str())
            .unwrap_or("");
        if raw_name.is_empty()
            || raw_name == "Montage sans titre"
            || raw_name == "Montage principal"
        {
            format!("Chronologie {:02}", index + 1)
        } else {
            raw_name.to_owned()
        }
    }

    pub fn next_chronology_created_at_ms(&self) -> i64 {
        self.compositions
            .iter()
            .map(|composition| composition.created_at_ms)
            .max()
            .map_or_else(now_ms, |latest| now_ms().max(latest.saturating_add(1)))
    }

    pub fn next_chronology_name(&self) -> String {
        let mut number = self.compositions.len().max(1) + 1;
        loop {
            let candidate = format!("Chronologie {number:02}");
            let exists = self
                .compositions
                .iter()
                .enumerate()
                .any(|(index, composition)| {
                    composition.name.eq_ignore_ascii_case(&candidate)
                        || self
                            .chronology_display_name(&composition.composition_id)
                            .eq_ignore_ascii_case(&candidate)
                        || index + 1 == number
                });
            if !exists {
                return candidate;
            }
            number += 1;
        }
    }

    pub fn can_create_chronology(&self) -> bool {
        !self.read_only()
            && !self.loading
            && !self.media_import_pending()
            && !self.pending_new_chronology_after_save
            && !self.chronology_order_save_pending_for(&self.project_id)
            && !self.project_id.trim().is_empty()
    }

    pub fn chronology_creation_pending(&self) -> bool {
        self.pending_new_chronology_after_save
    }

    pub fn create_new_chronology(&mut self) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.loading || self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        if self.pending_new_chronology_after_save {
            self.error = Some(
                "Attends l’enregistrement de Chronologie 01 avant d’en créer une autre.".into(),
            );
            return None;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant de créer une chronologie.".into());
            return None;
        }

        if let Some(active) = self.active.clone() {
            if let Some(slot) = self
                .compositions
                .iter_mut()
                .find(|composition| composition.composition_id == active.composition_id)
            {
                *slot = active;
            } else {
                self.compositions.push(active);
            }
        }
        let initial_ephemeral = self.auto_blank_ephemeral;
        let normalized = if let Some(first) = self.compositions.first_mut()
            && (first.name == "Montage sans titre"
                || first.name == "Montage principal"
                || (self.auto_blank_ephemeral && first.name == "Montage 1"))
        {
            first.name = "Chronologie 01".into();
            Some(first.composition_id.clone())
        } else {
            None
        };
        if let Some(first_id) = normalized.as_deref() {
            if let Some(active) = self
                .active
                .as_mut()
                .filter(|active| active.composition_id == first_id)
            {
                active.name = "Chronologie 01".into();
            }
            self.dirty = true;
            self.edit_revision = self.edit_revision.wrapping_add(1);
        }
        if initial_ephemeral {
            if !self.dirty {
                self.dirty = true;
                self.edit_revision = self.edit_revision.wrapping_add(1);
            }
            self.pending_new_chronology_after_save = true;
            self.notice =
                Some("Enregistrement de Chronologie 01 avant la création de la suivante.".into());
            if !self.saving {
                self.start_save();
            }
            return None;
        }
        let name = if self.compositions.is_empty() {
            "Chronologie 01".to_owned()
        } else {
            self.next_chronology_name()
        };
        if self.dirty && !self.saving {
            self.start_save();
        }

        let mut next = Composition::blank(&self.project_id, &name);
        next.created_at_ms = self.next_chronology_created_at_ms();
        next.updated_at_ms = next.created_at_ms;
        if let Some(reference) = self.active.as_ref().or_else(|| self.compositions.first()) {
            next.width = reference.width;
            next.height = reference.height;
            next.aspect_ratio = reference.aspect_ratio;
            next.fps_num = reference.fps_num;
            next.fps_den = reference.fps_den;
            next.render_engine = reference.render_engine;
            next.assets = reference.assets.clone();
        }
        let id = next.composition_id.clone();
        self.set_active(next, true);
        self.notice = Some(format!("Nouvelle chronologie « {name} » créée."));
        Some(id)
    }

    pub fn duplicate_chronology(&mut self, composition_id: &str) -> Option<String> {
        if !self.can_create_chronology() {
            return None;
        }
        if self.dirty
            && self
                .active
                .as_ref()
                .is_some_and(|active| active.composition_id == composition_id)
        {
            self.error = Some(
                "Enregistre les modifications de cette chronologie avant de la dupliquer.".into(),
            );
            return None;
        }
        let source = self
            .active
            .as_ref()
            .filter(|composition| composition.composition_id == composition_id)
            .cloned()
            .or_else(|| {
                self.compositions
                    .iter()
                    .find(|composition| composition.composition_id == composition_id)
                    .cloned()
            })?;
        let mut duplicated = source;
        let now = self.next_chronology_created_at_ms();
        duplicated.composition_id = uuid::Uuid::new_v4().to_string();
        duplicated.revision = 0;
        duplicated.name = self.next_chronology_name();
        duplicated.created_at_ms = now;
        duplicated.updated_at_ms = now;
        for clip in &mut duplicated.image_clips {
            clip.design_frame_id = None;
        }
        let new_id = duplicated.composition_id.clone();
        self.set_active(duplicated, true);
        Some(new_id)
    }

    pub fn set_primary_chronology(&mut self, composition_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if !self.chronology_delete_rx.is_empty() {
            self.error = Some(CHRONOLOGY_REORDER_PENDING_MESSAGE.into());
            return false;
        }
        if self.chronology_order_save_pending_for(&self.project_id) {
            self.error = Some(CHRONOLOGY_ORDER_SAVE_PENDING_MESSAGE.into());
            return false;
        }
        let Some(index) = self
            .compositions
            .iter()
            .position(|composition| composition.composition_id == composition_id)
        else {
            return false;
        };
        if index == 0 {
            return true;
        }
        let previous_order = self
            .compositions
            .iter()
            .map(|composition| composition.composition_id.clone())
            .collect::<Vec<_>>();
        let item = self.compositions.remove(index);
        self.compositions.insert(0, item);
        if !self.project_id.trim().is_empty() {
            let next_order = self
                .compositions
                .iter()
                .map(|composition| composition.composition_id.clone())
                .collect::<Vec<_>>();
            self.pending_chronology_order_save =
                Some((self.project_id.clone(), previous_order, next_order));
            self.sync_rx = None;
            self.sync_at = Instant::now();
        }
        true
    }

    pub fn delete_chronology(&mut self, composition_id: &str) -> bool {
        self.delete_chronology_inner(composition_id, None)
    }

    pub fn delete_chronology_checked(
        &mut self,
        composition_id: &str,
        expected_revision: u64,
    ) -> bool {
        self.delete_chronology_inner(composition_id, Some(expected_revision))
    }

    fn delete_chronology_inner(
        &mut self,
        composition_id: &str,
        expected_revision: Option<u64>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if !self.chronology_delete_rx.is_empty() {
            self.error = Some(CHRONOLOGY_DELETE_PENDING_MESSAGE.into());
            return false;
        }
        if self.chronology_order_save_pending_for(&self.project_id) {
            self.error = Some(CHRONOLOGY_ORDER_SAVE_PENDING_MESSAGE.into());
            return false;
        }
        if (self.saving
            && self
                .active
                .as_ref()
                .is_some_and(|active| active.composition_id == composition_id))
            || self
                .chronology_save_rx
                .iter()
                .any(|(pending_id, _)| pending_id == composition_id)
        {
            self.error = Some(
                "Attends la fin de l’enregistrement avant de supprimer cette chronologie.".into(),
            );
            return false;
        }
        if self.compositions.len() <= 1 {
            self.error = Some("Le projet doit conserver au moins une chronologie.".into());
            return false;
        }
        let Some(index) = self
            .compositions
            .iter()
            .position(|composition| composition.composition_id == composition_id)
        else {
            return false;
        };
        // Discard any snapshot read before this removal; poll again after deletion settles.
        self.sync_rx = None;
        self.sync_at = Instant::now();
        let removed = self.compositions.remove(index);
        if expected_revision.is_some_and(|expected| expected != removed.revision) {
            self.compositions.insert(index, removed);
            self.error = Some(
                "La chronologie a été modifiée ailleurs. Recharge-la avant de la supprimer.".into(),
            );
            return false;
        }
        if removed.revision > 0 && !self.project_id.trim().is_empty() {
            let project_id = self.project_id.clone();
            let composition_id = removed.composition_id.clone();
            let (tx, rx) = mpsc::channel();
            self.chronology_delete_rx.push((index, removed.clone(), rx));
            if let Err(error) = thread::Builder::new()
                .name("studio-composition-delete".into())
                .spawn(move || {
                    let result =
                        StudioStore::open().and_then(|mut store| match expected_revision {
                            Some(expected_revision) => store.delete_composition_checked(
                                &project_id,
                                &composition_id,
                                expected_revision,
                                true,
                            ),
                            None => store.delete_composition(&project_id, &composition_id),
                        });
                    let _ = tx.send(result);
                })
            {
                self.chronology_delete_rx
                    .retain(|(_, item, _)| item.composition_id != removed.composition_id);
                self.error = Some(format!("Impossible de lancer la suppression : {error}"));
                self.compositions.insert(index, removed);
                return false;
            }
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.composition_id == composition_id)
        {
            let next_index = index.min(self.compositions.len().saturating_sub(1));
            if let Some(next) = self.compositions.get(next_index).cloned() {
                self.set_active(next, false);
            }
        }
        self.notice = Some(format!("Chronologie « {} » supprimée.", removed.name));
        true
    }

    pub fn begin_chronology_rename(&mut self, composition_id: &str) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if !self
            .compositions
            .iter()
            .any(|composition| composition.composition_id == composition_id)
            && !self
                .active
                .as_ref()
                .is_some_and(|active| active.composition_id == composition_id)
        {
            return;
        }
        self.chronology_rename_target = Some(composition_id.to_owned());
        self.chronology_rename_draft = self.chronology_display_name(composition_id);
    }

    pub fn cancel_chronology_rename(&mut self) {
        self.chronology_rename_target = None;
        self.chronology_rename_draft.clear();
    }

    pub fn finish_chronology_rename(&mut self) -> bool {
        let Some(target_id) = self.chronology_rename_target.clone() else {
            return false;
        };
        let name = self.chronology_rename_draft.trim().to_owned();
        if name.is_empty() || name.chars().count() > 80 {
            self.error =
                Some("Le nom de la chronologie doit contenir de 1 à 80 caractères.".into());
            return false;
        }
        let is_active = self
            .active
            .as_ref()
            .is_some_and(|active| active.composition_id == target_id);
        let Some(mut target) = self
            .active
            .as_ref()
            .filter(|active| active.composition_id == target_id)
            .cloned()
            .or_else(|| {
                self.compositions
                    .iter()
                    .find(|composition| composition.composition_id == target_id)
                    .cloned()
            })
        else {
            self.cancel_chronology_rename();
            return false;
        };
        target.name = name;
        if is_active {
            self.active = Some(target.clone());
            self.mark_changed();
        } else if self
            .chronology_save_rx
            .iter()
            .any(|(pending_id, _)| pending_id == &target_id)
        {
            self.error =
                Some("Attends la fin de l’enregistrement du nom de cette chronologie.".into());
            return false;
        } else if self
            .compositions
            .iter()
            .any(|composition| composition.composition_id == target_id)
        {
            if let Some(slot) = self
                .compositions
                .iter_mut()
                .find(|composition| composition.composition_id == target_id)
            {
                *slot = target.clone();
            }
            self.start_chronology_save(target);
        }
        self.cancel_chronology_rename();
        true
    }

    pub fn rename_chronology(
        &mut self,
        composition_id: &str,
        new_name: &str,
    ) -> Result<String, String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(self
                .error
                .take()
                .unwrap_or_else(|| "Montage en lecture seule.".into()));
        }
        let trimmed = new_name.trim().to_owned();
        if trimmed.is_empty() || trimmed.chars().count() > 80 {
            return Err("Le nom de la chronologie doit contenir de 1 à 80 caractères.".into());
        }
        let exists = self
            .compositions
            .iter()
            .any(|composition| composition.composition_id == composition_id)
            || self
                .active
                .as_ref()
                .is_some_and(|composition| composition.composition_id == composition_id);
        if !exists {
            return Err("La chronologie demandée est absente de ce projet.".into());
        }
        self.chronology_rename_target = Some(composition_id.to_owned());
        self.chronology_rename_draft = trimmed.clone();
        if !self.finish_chronology_rename() {
            let message = self
                .error
                .take()
                .unwrap_or_else(|| "Impossible de renommer cette chronologie.".into());
            self.cancel_chronology_rename();
            return Err(message);
        }
        Ok(trimmed)
    }

    fn start_chronology_save(&mut self, composition: Composition) {
        if composition.revision == 0
            || self.project_id.trim().is_empty()
            || composition.project_id != self.project_id
            || self
                .chronology_save_rx
                .iter()
                .any(|(composition_id, _)| composition_id == &composition.composition_id)
        {
            return;
        }
        let composition_id = composition.composition_id.clone();
        let (tx, rx) = mpsc::channel();
        self.chronology_save_rx.push((composition_id.clone(), rx));
        if let Err(error) = thread::Builder::new()
            .name("studio-chronology-save".into())
            .spawn(move || {
                let result =
                    StudioStore::open().and_then(|mut store| store.save_composition(&composition));
                let _ = tx.send(result);
            })
        {
            self.chronology_save_rx
                .retain(|(pending_id, _)| pending_id != &composition_id);
            self.error = Some(format!(
                "Impossible de lancer l’enregistrement de la chronologie : {error}"
            ));
        }
    }

    pub fn select_composition(&mut self, composition_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let blocked = if self.loading {
            Some("Attends la fin du chargement avant de changer de chronologie.")
        } else if self.file_dialog_rx.is_some() {
            Some("Termine ou annule la sélection du fichier avant de changer de chronologie.")
        } else if self.import_rx.is_some() {
            Some("Attends la fin de l’import avant de changer de chronologie.")
        } else if self.missing_asset_removal_rx.is_some() {
            Some("Attends la fin du retrait du média avant de changer de chronologie.")
        } else if self
            .chronology_save_rx
            .iter()
            .any(|(pending_id, _)| pending_id == composition_id)
        {
            Some("Attends la fin de l’enregistrement de cette chronologie.")
        } else {
            None
        };
        if let Some(reason) = blocked {
            self.error = Some(reason.into());
            return false;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.composition_id == composition_id)
        {
            return true;
        }
        if let Some(active) = self.active.clone() {
            if let Some(slot) = self
                .compositions
                .iter_mut()
                .find(|item| item.composition_id == active.composition_id)
            {
                *slot = active;
            }
            if self.dirty && !self.saving {
                self.start_save();
            }
        }
        let Some(composition) = self
            .compositions
            .iter()
            .find(|composition| composition.composition_id == composition_id)
            .cloned()
        else {
            self.error = Some("Cette chronologie n’existe plus dans le projet actif.".into());
            return false;
        };
        self.set_active(composition, false);
        true
    }

    pub fn set_active(&mut self, mut composition: Composition, persist: bool) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.auto_blank_ephemeral = false;
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_context_change();
            selection.take_notice()
        };
        composition.normalize_linked_clip_groups();
        let (source_sync_changed, source_sync_notice) =
            match composition.sync_text_audio_from_source_track() {
                Ok(changed) => (changed, None),
                Err(error) => (false, Some(error)),
            };
        self.timeline_tools.cancel_link();
        self.selected_clip_id = None;
        self.selected_track_id = composition
            .tracks
            .first()
            .map(|track| track.track_id.clone());
        self.playhead_us = 0;
        self.work_area = None;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        self.pending_missing_asset_removal = None;
        self.cancel_chronology_rename();
        self.video_preview_textures.clear();
        self.video_preview_attempted.clear();
        self.video_preview_errors.clear();
        self.video_preview_rx = None;
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.active = Some(composition.clone());
        if let Some(item) = self
            .compositions
            .iter_mut()
            .find(|item| item.composition_id == composition.composition_id)
        {
            *item = composition;
        } else {
            self.compositions.push(composition);
        }
        self.dirty = persist || source_sync_changed;
        self.error = None;
        self.notice = source_sync_notice.or(share_notice);
        self.edit_revision = self.edit_revision.wrapping_add(1);
        if self.dirty {
            self.start_save();
        }
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn set_diagnostic_composition(&mut self, composition: Composition) -> Result<(), String> {
        composition.validate()?;
        self.project_id = composition.project_id.clone();
        self.compositions.clear();
        self.set_active(composition, false);
        self.loaded_project_id = self.project_id.clone();
        self.selected_clip_id = Some("mixed-text".to_owned());
        self.playhead_us = 9_000_000;
        self.dirty = false;
        self.sync_at = Instant::now() + Duration::from_secs(60);
        Ok(())
    }

    pub fn snapshot_undo(&mut self) {
        self.push_undo_snapshot();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
    }

    pub fn snapshot_undo_coalesced(&mut self, edit_key: &str) {
        let now = Instant::now();
        if self.undo_edit_key.as_deref() != Some(edit_key)
            || self
                .undo_edit_deadline
                .is_none_or(|deadline| now >= deadline)
        {
            self.push_undo_snapshot();
        }
        self.undo_edit_deadline = Some(now + Duration::from_millis(450));
        self.undo_edit_key = Some(edit_key.to_owned());
    }

    fn invalidate_asset_previews(&mut self) {
        // A single worker receiver is shared by thumbnails. Clear its caches
        // together so a late result cannot paint the replaced source under its
        // stable asset ID; the visible cards request fresh previews next frame.
        self.video_preview_textures.clear();
        self.video_preview_attempted.clear();
        self.video_preview_errors.clear();
        self.video_preview_rx = None;
        self.waveform_textures.clear();
        self.waveform_attempted.clear();
        self.waveform_rx = None;
        self.peak_profiles.clear();
        self.peak_attempted.clear();
        self.peak_rx = None;
    }

    fn push_undo_snapshot(&mut self) {
        if let Some(active) = &self.active {
            self.undo.push(active.clone());
            if self.undo.len() > MAX_UNDO_STEPS {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    pub fn undo(&mut self) {
        if self.media_import_pending() {
            self.error =
                Some("Attends la fin de l’opération média en cours avant d’annuler.".into());
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        let Some(mut previous) = self.undo.pop() else {
            return;
        };
        if let Some(active) = self.active.take() {
            previous.revision = active.revision;
            self.redo.push(active);
        }
        self.active = Some(previous);
        self.clear_stale_selection();
        self.invalidate_asset_previews();
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.mark_changed();
    }

    pub fn redo(&mut self) {
        if self.media_import_pending() {
            self.error =
                Some("Attends la fin de l’opération média en cours avant de rétablir.".into());
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        let Some(mut next) = self.redo.pop() else {
            return;
        };
        if let Some(active) = self.active.take() {
            next.revision = active.revision;
            self.undo.push(active);
        }
        self.active = Some(next);
        self.clear_stale_selection();
        self.invalidate_asset_previews();
        self.asset_path_statuses.clear();
        self.asset_path_fingerprints.clear();
        self.asset_path_scan_rx = None;
        self.asset_path_scan_at = None;
        self.mark_changed();
    }

    fn clear_stale_selection(&mut self) {
        if self.selected_track_id.as_deref().is_some_and(|track_id| {
            self.active
                .as_ref()
                .is_none_or(|composition| composition.track_index(track_id).is_none())
        }) {
            self.selected_track_id = self
                .active
                .as_ref()
                .and_then(|composition| composition.tracks.first())
                .map(|track| track.track_id.clone());
        }
        if self
            .timeline_tools
            .pending_link_source()
            .is_some_and(|clip_id| {
                self.active
                    .as_ref()
                    .is_none_or(|composition| !composition.clip_exists(clip_id))
            })
        {
            self.timeline_tools.cancel_link();
        }
        if let Some(composition) = &self.active {
            self.selected_clip_ids
                .retain(|clip_id| composition.clip_exists(clip_id));
        } else {
            self.selected_clip_ids.clear();
        }
        let Some(selected_id) = self.selected_clip_id.as_deref() else {
            if !self.selected_clip_ids.is_empty() {
                self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
            }
            return;
        };
        let exists = self.active.as_ref().is_some_and(|composition| {
            composition
                .video_clips
                .iter()
                .any(|clip| clip.clip_id == selected_id)
                || composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected_id)
                || composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected_id)
                || composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected_id)
        });
        if !exists {
            self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.read_only() && !self.media_import_pending() && !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.read_only() && !self.media_import_pending() && !self.redo.is_empty()
    }

    pub fn edit_revision(&self) -> u64 {
        self.edit_revision
    }

    pub fn bump_edit_revision(&mut self) {
        self.edit_revision = self.edit_revision.wrapping_add(1);
    }

    /// Force le lecteur à transmettre un manifeste temporaire ou restauré,
    /// sans marquer la composition modifiée ni déclencher une sauvegarde.
    #[cfg(test)]
    pub fn invalidate_preview_manifest(&mut self) {
        self.edit_revision = self.edit_revision.wrapping_add(1);
    }

    pub fn timeline_share_selection(&self) -> &super::timeline_tools::TimelineShareSelection {
        self.timeline_tools.share_selection()
    }

    pub fn timeline_share_selection_mut(
        &mut self,
    ) -> &mut super::timeline_tools::TimelineShareSelection {
        self.timeline_tools.share_selection_mut()
    }

    pub fn mark_changed(&mut self) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        let Some(active) = self.active.as_mut() else {
            return;
        };
        let active_project_id = active.project_id.clone();
        let source_sync_notice = active.sync_text_audio_from_source_track().err();
        active.updated_at_ms = now_ms();
        let active_snapshot = active.clone();
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_edit();
            selection.take_notice()
        };
        if share_notice.is_some() {
            self.notice = share_notice;
        }
        if source_sync_notice.is_some() {
            self.notice = source_sync_notice;
        }
        if let Some(slot) = self
            .compositions
            .iter_mut()
            .find(|composition| composition.composition_id == active_snapshot.composition_id)
        {
            *slot = active_snapshot.clone();
        } else {
            self.compositions.push(active_snapshot.clone());
        }
        for composition in self
            .compositions
            .iter_mut()
            .filter(|composition| composition.project_id == active_project_id)
        {
            for asset in &active_snapshot.assets {
                if !composition
                    .assets
                    .iter()
                    .any(|existing| existing.asset_id == asset.asset_id)
                {
                    composition.assets.push(asset.clone());
                }
            }
        }
        self.dirty = true;
        self.error = None;
        self.edit_revision = self.edit_revision.wrapping_add(1);
        self.start_save();
    }

    pub fn can_add_text_clip(&self) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        !self.read_only()
            && !self.media_import_pending()
            && (composition.tracks.iter().any(|track| {
                !track.locked
                    && matches!(
                        track_content_role(composition, &track.track_id),
                        TrackContentRole::Text | TrackContentRole::Empty
                    )
            }) || self.can_add_track())
    }

    pub fn add_text_preset_clip(&mut self, preset: TextPresetKind) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        let preferred_track_id = self.active_track_id();
        self.add_text_preset_clip_at(preferred_track_id.as_deref(), self.playhead_us, preset)
    }

    pub fn add_text_preset_clip_at(
        &mut self,
        preferred_track_id: Option<&str>,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        let active = self.active.as_ref()?;
        let requested_start_us = requested_start_us.max(0);
        let duration_us = DEFAULT_TEXT_DURATION_US.min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(requested_start_us),
        );
        if duration_us <= 0 {
            self.error = Some("La tête de lecture a atteint la durée maximale du montage.".into());
            return None;
        }
        let mut candidate = active.clone();
        let Some((track_id, start_us)) = resolve_or_create_capcut_track(
            &mut candidate,
            preferred_track_id,
            TrackContentRole::Text,
            requested_start_us,
            duration_us,
        ) else {
            self.error = Some(
                "Aucune piste texte disponible; le nombre maximal de pistes est atteint.".into(),
            );
            return None;
        };
        self.commit_text_preset_clip(
            candidate,
            track_id,
            start_us,
            duration_us,
            requested_start_us,
            preset,
        )
    }

    fn commit_text_preset_clip(
        &mut self,
        mut candidate: Composition,
        track_id: String,
        start_us: i64,
        duration_us: i64,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        let clip_id = uuid::Uuid::new_v4().to_string();
        let (clip, treatment) = build_preset_clip_and_treatment(
            clip_id.clone(),
            track_id.clone(),
            start_us,
            duration_us,
            preset,
        );
        candidate.text_clips.push(clip);
        if let Some(treatment) = treatment {
            candidate
                .text_audio
                .treatments
                .retain(|existing| existing.clip_id != clip_id);
            candidate.text_audio.treatments.push(treatment);
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return None;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip_id.clone());
        self.mark_changed();
        self.notice = (start_us != requested_start_us)
            .then(|| "Le texte a été placé dans le créneau libre le plus proche.".into());
        Some(clip_id)
    }

    pub fn drop_text_preset_on_track(
        &mut self,
        target_track_id: &str,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        self.add_text_preset_clip_at(Some(target_track_id), requested_start_us, preset)
    }

    pub fn drop_text_preset_on_new_track(
        &mut self,
        requested_start_us: i64,
        preset: TextPresetKind,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return None;
        }
        let Some(mut candidate) = self.active.clone() else {
            return None;
        };
        if candidate.tracks.len() >= crate::editing_studio::composition::MAX_COMPOSITION_TRACKS {
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return None;
        }
        let Some(track_id) = candidate.add_track() else {
            self.error = Some("Impossible de créer une piste texte.".into());
            return None;
        };
        let Some(index) = candidate.track_index(&track_id) else {
            return None;
        };
        let new_track = candidate.tracks.remove(index);
        candidate.tracks.insert(0, new_track);
        let requested_start_us = requested_start_us.max(0);
        let duration_us = DEFAULT_TEXT_DURATION_US.min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(requested_start_us),
        );
        if duration_us <= 0 {
            self.error = Some("La tête de lecture a atteint la durée maximale du montage.".into());
            return None;
        }
        self.commit_text_preset_clip(
            candidate,
            track_id,
            requested_start_us,
            duration_us,
            requested_start_us,
            preset,
        )
    }

    pub fn insert_asset_at_playhead(
        &mut self,
        asset_id: &str,
        audio_kind: Option<AudioClipKind>,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’opération média en cours.".into());
            return false;
        }
        let Some(active) = self.active.as_ref() else {
            return false;
        };
        let Some(asset) = active.asset(asset_id).cloned() else {
            self.error = Some("Cette source n’existe plus dans le chutier du projet.".into());
            return false;
        };
        let intent = match asset.kind {
            CompositionAssetKind::Image => ImportIntent::Image,
            CompositionAssetKind::Video => ImportIntent::Video,
            CompositionAssetKind::Audio => {
                ImportIntent::Audio(audio_kind.unwrap_or(AudioClipKind::Music))
            }
        };
        let preferred_track_id = self
            .active_track_id()
            .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
        let insertion = build_imported_asset_composition(
            active,
            &asset,
            intent,
            &preferred_track_id,
            self.playhead_us,
        );
        match insertion {
            Ok((candidate, clip_id, start_us, shifted)) => {
                let inserted_track_id = candidate
                    .clip_timing_on_track(&clip_id)
                    .map(|(_, _, track_id)| track_id.to_owned());
                self.snapshot_undo();
                self.active = Some(candidate);
                self.selected_track_id = inserted_track_id;
                self.selected_clip_id = Some(clip_id);
                self.mark_changed();
                self.notice = Some(if shifted {
                    format!(
                        "Le média a été placé dans un intervalle libre à {:.3} s.",
                        start_us as f64 / 1_000_000.0
                    )
                } else {
                    "Média ajouté au montage à la tête de lecture.".into()
                });
                true
            }
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    pub fn can_split_selected(&self) -> bool {
        if self.read_only() {
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let targets: Vec<&str> = if self.selected_clip_ids.is_empty() {
            let Some(clip_id) = self.selected_clip_id.as_deref() else {
                return false;
            };
            vec![clip_id]
        } else {
            self.selected_clip_ids.iter().map(String::as_str).collect()
        };
        !targets.is_empty()
            && targets.iter().all(|clip_id| {
                !composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
                    && !composition
                        .image_sequencers
                        .iter()
                        .any(|instance| instance.instance_id == *clip_id)
                    && composition.clip_timing_on_track(clip_id).is_some_and(
                        |(start, duration, track_id)| {
                            !composition.track_is_locked(track_id)
                                && self.playhead_us > start
                                && self.playhead_us < start.saturating_add(duration)
                        },
                    )
            })
    }

    pub fn can_delete_selected(&self) -> bool {
        if self.read_only() {
            return false;
        }
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let targets: Vec<&str> = if self.selected_clip_ids.is_empty() {
            let Some(clip_id) = self.selected_clip_id.as_deref() else {
                return false;
            };
            vec![clip_id]
        } else {
            self.selected_clip_ids.iter().map(String::as_str).collect()
        };
        !targets.is_empty()
            && targets
                .iter()
                .all(|clip_id| composition.clip_timing_on_track(clip_id).is_some())
    }

    pub fn can_delete_selected_side(&self) -> bool {
        !self.read_only() && self.selected_clip_ids.len() <= 1 && self.can_split_selected()
    }

    pub fn delete_left_of_playhead(&mut self) -> bool {
        self.delete_selected_side(true)
    }

    pub fn delete_right_of_playhead(&mut self) -> bool {
        self.delete_selected_side(false)
    }

    fn delete_selected_side(&mut self, delete_left: bool) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if !self.can_delete_selected_side() {
            return false;
        }
        let Some(clip_id) = self.selected_clip_id.clone() else {
            return false;
        };
        let Some((clip_start_us, _, track_id)) = self
            .active
            .as_ref()
            .and_then(|composition| composition.clip_timing_on_track(&clip_id))
        else {
            return false;
        };
        let track_id = track_id.to_owned();
        let playhead_us = self.playhead_us;
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let retained_clip_id = match updated.apply_timeline_edit(&TimelineEdit::Split {
            clip_id: clip_id.clone(),
            at_us: playhead_us,
        }) {
            Ok(Some(suffix_id)) => suffix_id,
            Ok(None) => {
                self.error = Some("La coupe n’a créé aucun segment à conserver.".into());
                return false;
            }
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        let deleted_clip_id = if delete_left {
            clip_id.clone()
        } else {
            retained_clip_id.clone()
        };
        let main_track_id = updated.tracks.first().map(|track| track.track_id.clone());
        let sequence_ripple = updated.sequences.iter().any(|sequence| {
            sequence
                .clip_ids
                .iter()
                .any(|member| member == &deleted_clip_id)
        });
        let track_magnet_ripple = !sequence_ripple
            && self.timeline_tools.main_track_magnet_enabled()
            && main_track_id.as_deref() == Some(track_id.as_str());
        let delete_result = if track_magnet_ripple {
            updated.apply_timeline_edit(&TimelineEdit::DeleteWithTrackRipple {
                clip_id: deleted_clip_id,
                track_id: track_id.clone(),
            })
        } else {
            updated.apply_timeline_edit(&TimelineEdit::Delete {
                clip_id: deleted_clip_id,
                ripple: false,
            })
        };
        if let Err(error) = delete_result {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.select_clip(Some(if delete_left {
            retained_clip_id
        } else {
            clip_id
        }));
        self.set_playhead_us(if delete_left {
            clip_start_us
        } else {
            playhead_us
        });
        self.clear_stale_selection();
        self.mark_changed();
        self.notice = Some(if track_magnet_ripple {
            if delete_left {
                "La partie gauche a été supprimée; la piste principale est raccordée au curseur."
                    .into()
            } else {
                "La partie droite a été supprimée; la piste principale est raccordée au curseur."
                    .into()
            }
        } else if sequence_ripple {
            if delete_left {
                "La partie gauche a été supprimée; la séquence narrative est raccordée au curseur."
                    .into()
            } else {
                "La partie droite a été supprimée; la séquence narrative est raccordée au curseur."
                    .into()
            }
        } else if delete_left {
            "La partie gauche a été supprimée; les autres clips gardent leur position.".into()
        } else {
            "La partie droite a été supprimée; les autres clips gardent leur position.".into()
        });
        true
    }

    pub fn can_add_timeline_marker(&self) -> bool {
        !self.read_only() && self.active.is_some()
    }

    pub fn add_timeline_marker(&mut self) -> bool {
        if !self.can_add_timeline_marker() {
            if self.read_only() {
                self.reject_read_only_edit();
            }
            return false;
        }
        let label_index = self
            .active
            .as_ref()
            .map_or(1, |composition| composition.timeline_markers.len() + 1);
        self.apply_edit(TimelineEdit::AddMarker {
            marker_id: uuid::Uuid::new_v4().to_string(),
            time_us: self.playhead_us,
            label: format!("Marqueur {label_index}"),
        })
    }

    pub fn apply_edit(&mut self, edit: TimelineEdit) -> bool {
        self.apply_edits(&[edit])
    }

    /// Moves one graphic layer inside the canvas as one undoable edit.
    pub fn update_graphic_clip_position(&mut self, clip_id: &str, x_percent: f32, y_percent: f32) {
        let _ = self.apply_edit(TimelineEdit::UpdateGraphicClip {
            clip_id: clip_id.to_owned(),
            label: None,
            color_hex: None,
            x_percent: Some(x_percent),
            y_percent: Some(y_percent),
            box_style: None,
        });
    }

    /// Adds the reviewed three-track speech classification as one undoable
    /// composition change. The selected source clip remains untouched.
    pub fn apply_speech_classification(
        &mut self,
        source_clip_id: &str,
        intervals: &[ReviewedSpeechInterval],
    ) -> Result<SpeechClassificationTracks, String> {
        if self.read_only() {
            return Err(
                "Le montage est en lecture seule; le classement ne peut pas être appliqué.".into(),
            );
        }
        if self.media_import_pending() {
            return Err("Attends la fin de l’enregistrement ou de l’import en cours avant de créer les pistes.".into());
        }
        if self.selected_clip_id.as_deref() != Some(source_clip_id) {
            return Err(
                "La vidéo sélectionnée a changé. Relance l’analyse sur le clip courant.".into(),
            );
        }
        let mut updated = self
            .active
            .clone()
            .ok_or("Aucun montage actif ne peut recevoir les pistes classées.")?;
        let result = updated.create_speech_classification_tracks(source_clip_id, intervals)?;

        self.snapshot_undo();
        self.active = Some(updated);
        self.clear_stale_selection();
        self.set_playhead_us(self.playhead_us);
        self.mark_changed();
        self.notice = Some(
            "Les trois pistes classées ont été créées et masquées pour préserver l’image actuelle. L’audio source reste inchangé.".into(),
        );
        Ok(result)
    }

    /// Commits the A/B timeline transformation as one undoable composition edit.
    #[allow(dead_code)]
    pub fn assemble_video_ab(&mut self, clip_a_id: &str, clip_b_id: &str) -> bool {
        self.assemble_video_ab_with_options(
            clip_a_id,
            clip_b_id,
            crate::editing_studio::VideoAbOptions::default(),
        )
    }

    /// Commits the A/B timeline transformation with user options as one undoable composition edit.
    pub fn assemble_video_ab_with_options(
        &mut self,
        clip_a_id: &str,
        clip_b_id: &str,
        options: crate::editing_studio::VideoAbOptions,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let result = match updated.assemble_video_ab_with_options(clip_a_id, clip_b_id, options) {
            Ok(result) => result,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_clip_id = Some(result.first_clip_id);
        self.clear_stale_selection();
        self.set_playhead_us(result.start_us);
        self.mark_changed();
        self.notice = Some(
            "Alternance A/B créée dans la séquence active. Annuler restaure l’ordre précédent."
                .into(),
        );
        true
    }

    pub fn apply_edits(&mut self, edits: &[TimelineEdit]) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let mut selected = self.selected_clip_id.clone();
        for edit in edits {
            match updated.apply_timeline_edit(edit) {
                Ok(id)
                    if !matches!(
                        edit,
                        TimelineEdit::AddTrack { .. }
                            | TimelineEdit::RenameTrack { .. }
                            | TimelineEdit::MoveTrack { .. }
                            | TimelineEdit::DeleteTrack { .. }
                            | TimelineEdit::SetTrackState { .. }
                            | TimelineEdit::SetAspectRatio { .. }
                            | TimelineEdit::SetRenderEngine { .. }
                            | TimelineEdit::SetFitMode { .. }
                            | TimelineEdit::SetFramingMode { .. }
                            | TimelineEdit::SetClipVariation { .. }
                            | TimelineEdit::SetClipsEnabled { .. }
                            | TimelineEdit::AddMarker { .. }
                            | TimelineEdit::DeleteMarker { .. }
                            | TimelineEdit::LinkClipGroup { .. }
                            | TimelineEdit::UnlinkClipGroup { .. }
                    ) =>
                {
                    selected = id
                }
                Ok(_) => {}
                Err(error) => {
                    self.error = Some(error);
                    return false;
                }
            }
        }
        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_clip_id = selected;
        self.clear_stale_selection();
        self.set_playhead_us(self.playhead_us);
        self.mark_changed();
        true
    }

    /// Commits the prepared B-roll assets and clips as one undoable composition
    /// change. All validation happens on a clone before the current state moves.
    pub fn apply_broll_assembly(
        &mut self,
        prepared: PreparedBrollAssembly,
        scaling_mode: VideoScalingMode,
    ) -> Result<BrollAssemblyReceipt, String> {
        let reject = |error: String, copied_paths: &[PathBuf]| {
            for path in copied_paths {
                let _ = std::fs::remove_file(path);
            }
            error
        };
        if self.read_only() {
            self.reject_read_only_edit();
            return Err(reject(
                self.error
                    .clone()
                    .unwrap_or_else(|| "Le montage est temporairement en lecture seule.".into()),
                &prepared.copied_paths,
            ));
        }
        if self.loading || self.saving || self.media_import_pending() {
            let error = "Attends la fin du chargement, de l’enregistrement ou de l’import avant d’appliquer le B-roll.";
            self.error = Some(error.into());
            return Err(reject(error.into(), &prepared.copied_paths));
        }
        if self.edit_revision != prepared.edit_revision {
            return Err(reject(
                "Le montage a changé pendant la préparation; aucun clip n’a été inséré.".into(),
                &prepared.copied_paths,
            ));
        }
        let Some(mut candidate) = self.active.clone() else {
            return Err(reject(
                "Aucune composition active ne peut recevoir les B-rolls.".into(),
                &prepared.copied_paths,
            ));
        };
        if candidate.project_id != prepared.project_id
            || candidate.composition_id != prepared.composition_id
        {
            return Err(reject(
                "Le projet ou la composition a changé pendant la préparation B-roll.".into(),
                &prepared.copied_paths,
            ));
        }
        let Some(track) = candidate
            .tracks
            .iter()
            .find(|track| track.track_id == prepared.plan.target_track_id)
        else {
            return Err(reject(
                "La piste cible n’existe plus dans la composition.".into(),
                &prepared.copied_paths,
            ));
        };
        if track.locked {
            return Err(reject(
                "La piste cible a été verrouillée pendant la préparation.".into(),
                &prepared.copied_paths,
            ));
        }
        for asset in prepared.assets {
            if let Some(existing) = candidate.asset(&asset.asset_id) {
                if existing != &asset {
                    return Err(reject(
                        "Un identifiant média B-roll existe déjà avec un contenu différent.".into(),
                        &prepared.copied_paths,
                    ));
                }
            } else {
                candidate.assets.push(asset);
            }
        }
        let first_clip_id = prepared.plan.clips.first().map(|clip| clip.clip_id.clone());
        for planned in &prepared.plan.clips {
            candidate.video_clips.push(VideoClip {
                clip_id: planned.clip_id.clone(),
                asset_id: planned.asset_id.clone(),
                track_id: planned.track_id.clone(),
                start_us: planned.start_us,
                source_in_us: planned.source_in_us,
                duration_us: planned.duration_us,
            });
            candidate
                .source_audio_muted_clip_ids
                .insert(planned.clip_id.clone());
            let fit_result = match scaling_mode {
                VideoScalingMode::CenterCrop => {
                    candidate.set_media_fit_mode(&planned.clip_id, MediaFitMode::Cover)
                }
                VideoScalingMode::FitBlurBackdrop => candidate
                    .set_media_fit_mode(&planned.clip_id, MediaFitMode::Contain)
                    .and_then(|()| {
                        candidate.set_canvas_background_mode(
                            &planned.clip_id,
                            CanvasBackgroundMode::Blur,
                        )
                    }),
            };
            if let Err(error) = fit_result {
                return Err(reject(error, &prepared.copied_paths));
            }
        }
        let target_track_clips = candidate
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == prepared.plan.target_track_id)
            .cloned()
            .collect::<Vec<_>>();
        if let Err(error) =
            super::super::timeline_edit::validate_video_sequence(&target_track_clips)
        {
            return Err(reject(
                format!("La piste cible ne peut pas recevoir ces B-rolls : {error}"),
                &prepared.copied_paths,
            ));
        }
        if let Err(error) = candidate.validate() {
            return Err(reject(
                format!("La transaction B-roll invalide a été annulée : {error}"),
                &prepared.copied_paths,
            ));
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_clip_id = first_clip_id;
        self.selected_track_id = Some(prepared.plan.target_track_id.clone());
        self.set_playhead_us(prepared.plan.start_us);
        self.mark_changed();
        self.notice = Some(format!(
            "{} clip(s) B-roll inséré(s) · annulation disponible avec Ctrl+Z.",
            prepared.plan.clips.len()
        ));
        Ok(BrollAssemblyReceipt {
            status: "applied",
            project_id: prepared.plan.project_id,
            composition_id: prepared.plan.composition_id,
            target_track_id: prepared.plan.target_track_id,
            start_us: prepared.plan.start_us,
            end_us: prepared.plan.coverage_end_us,
            requested_duration_us: prepared.plan.requested_duration_us,
            coverage_us: prepared.plan.coverage_us,
            inserted_clip_count: prepared.plan.clips.len(),
            clips: prepared.plan.clips,
            warnings: prepared.plan.warnings,
            undo_available: self.can_undo(),
        })
    }

    fn apply_sequence_change(
        &mut self,
        change: impl FnOnce(&mut Composition) -> Result<(), String>,
        success_notice: &'static str,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        if let Err(error) = change(&mut updated) {
            self.error = Some(error);
            return false;
        }
        if let Err(error) = updated.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo();
        self.active = Some(updated);
        self.clear_stale_selection();
        self.mark_changed();
        self.notice = Some(success_notice.into());
        true
    }

    pub fn create_sequence_from_selected_clip(&mut self) -> bool {
        let Some(clip_id) = self.selected_clip_id.clone() else {
            self.error = Some("Sélectionne un clip pour créer la séquence narrative.".into());
            return false;
        };
        let sequence_id = format!("sequence-{}", uuid::Uuid::new_v4());
        self.apply_sequence_change(
            move |composition| {
                composition.create_sequence(&sequence_id, "Séquence narrative")?;
                composition.add_clip_to_sequence(&sequence_id, &clip_id)
            },
            "Ordre narratif créé; la Timeline est synchronisée.",
        )
    }

    pub fn add_selected_clip_to_sequence(&mut self, sequence_id: &str) -> bool {
        let Some(clip_id) = self.selected_clip_id.clone() else {
            self.error = Some("Sélectionne un clip à ajouter à la séquence.".into());
            return false;
        };
        let sequence_id = sequence_id.to_owned();
        self.apply_sequence_change(
            move |composition| composition.add_clip_to_sequence(&sequence_id, &clip_id),
            "Clip ajouté à l’ordre narratif; la Timeline est synchronisée.",
        )
    }

    pub fn reorder_sequence_clip(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        self.apply_sequence_change(
            move |composition| composition.reorder_sequence_clip(&sequence_id, &clip_id, index),
            "Ordre narratif modifié; la Timeline est synchronisée.",
        )
    }

    pub fn move_sequence_clip(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        track_id: &str,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        let track_id = track_id.to_owned();
        self.apply_sequence_change(
            move |composition| {
                composition.move_sequence_clip(&sequence_id, &clip_id, index, &track_id)
            },
            "Clip narratif déplacé; l’ordre et les liens sont synchronisés.",
        )
    }

    pub fn move_sequence_clip_to(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        track_id: &str,
        target_start_us: i64,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        let track_id = track_id.to_owned();
        self.apply_sequence_change(
            move |composition| {
                composition.move_sequence_clip_to(
                    &sequence_id,
                    &clip_id,
                    index,
                    &track_id,
                    target_start_us,
                )
            },
            "Séquence déplacée; l’ordre, les liens et la piste sont synchronisés.",
        )
    }

    pub fn move_sequence_clip_to_new_track(
        &mut self,
        sequence_id: &str,
        clip_id: &str,
        index: usize,
        target_start_us: Option<i64>,
    ) -> bool {
        let sequence_id = sequence_id.to_owned();
        let clip_id = clip_id.to_owned();
        let mut created_track_id = None;
        let moved = self.apply_sequence_change(
            |composition| {
                let track_id = composition
                    .add_track()
                    .ok_or_else(crate::editing_studio::track_limit_reached_message)?;
                if let Some(target_start_us) = target_start_us {
                    composition.move_sequence_clip_to(
                        &sequence_id,
                        &clip_id,
                        index,
                        &track_id,
                        target_start_us,
                    )?;
                } else {
                    composition.move_sequence_clip(&sequence_id, &clip_id, index, &track_id)?;
                }
                created_track_id = Some(track_id);
                Ok(())
            },
            "Clip narratif déplacé vers une nouvelle piste; l’ordre et les liens sont synchronisés.",
        );
        if moved {
            self.selected_track_id = created_track_id;
        }
        moved
    }

    pub fn resolve_sequence_drag_start(
        &self,
        sequence_id: &str,
        clip_id: &str,
        requested_start_us: i64,
        snap_enabled: bool,
        snap_tolerance_us: i64,
        playhead_us: i64,
    ) -> Option<i64> {
        let composition = self.active.as_ref()?;
        let sequence = composition
            .sequences
            .iter()
            .find(|sequence| sequence.sequence_id == sequence_id)?;
        if !sequence.clip_ids.iter().any(|member| member == clip_id) {
            return None;
        }
        let original = timeline_clip_data(composition, clip_id)?;
        let (original_start_us, _) = timeline_clip_bounds(&original);
        let mut moved_clip_ids = sequence.clip_ids.iter().cloned().collect::<HashSet<_>>();
        for member_id in &sequence.clip_ids {
            if let Some(group) = composition.linked_clip_group(member_id) {
                moved_clip_ids.extend(group.iter().cloned());
            }
        }
        let drag = TimelineDrag {
            clip_id: clip_id.to_owned(),
            mode: TimelineDragMode::Move,
            original,
            linked_originals: Vec::new(),
            last_requested_delta_us: 0,
        };
        let requested_delta_us = quantize_delta_to_frame(
            requested_start_us.saturating_sub(original_start_us),
            composition.fps_num,
            composition.fps_den,
        );
        let resolved_delta_us = if snap_enabled {
            snap_timeline_drag_delta(
                composition,
                &drag,
                requested_delta_us,
                playhead_us,
                snap_tolerance_us,
                &moved_clip_ids,
            )
        } else {
            requested_delta_us
        };
        Some(original_start_us.saturating_add(resolved_delta_us).max(0))
    }

    pub fn trim_sequence_clip_by_delta(
        &mut self,
        clip_id: &str,
        mode: TimelineDragMode,
        requested_delta_us: i64,
    ) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let fps_num = composition.fps_num;
        let fps_den = composition.fps_den;
        let clip_bounds = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.source_in_us,
                    clip.duration_us,
                    composition
                        .asset(&clip.asset_id)
                        .map(|asset| asset.duration_us),
                )
            })
            .or_else(|| {
                composition
                    .image_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, 0, clip.duration_us, None))
            })
            .or_else(|| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| (clip.start_us, 0, clip.duration_us, None))
            })
            .or_else(|| {
                composition
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .map(|clip| {
                        (
                            clip.start_us,
                            clip.source_in_us,
                            clip.duration_us,
                            composition
                                .asset(&clip.asset_id)
                                .map(|asset| asset.duration_us),
                        )
                    })
            });
        let Some((start_us, source_in_us, duration_us, source_duration_us)) = clip_bounds else {
            self.error = Some("Le clip sélectionné n’existe plus.".into());
            return false;
        };
        if !matches!(
            mode,
            TimelineDragMode::TrimStart | TimelineDragMode::TrimEnd
        ) {
            return false;
        }
        let delta_us = quantize_delta_to_frame(requested_delta_us, fps_num, fps_den);
        let minimum_duration_us = frame_duration_us(fps_num, fps_den).min(duration_us.max(1));
        let (next_source_in_us, next_duration_us) = match mode {
            TimelineDragMode::Move => unreachable!(),
            TimelineDragMode::TrimStart => {
                let minimum_delta =
                    source_duration_us.map_or(-start_us, |_| -start_us.min(source_in_us));
                let actual_delta = delta_us.clamp(
                    minimum_delta,
                    duration_us.saturating_sub(minimum_duration_us),
                );
                (
                    if source_duration_us.is_some() {
                        source_in_us.saturating_add(actual_delta)
                    } else {
                        0
                    },
                    duration_us.saturating_sub(actual_delta),
                )
            }
            TimelineDragMode::TrimEnd => {
                let mut maximum_duration_us =
                    crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                        .saturating_sub(start_us);
                if let Some(source_duration_us) = source_duration_us {
                    maximum_duration_us =
                        maximum_duration_us.min(source_duration_us.saturating_sub(source_in_us));
                }
                if maximum_duration_us < minimum_duration_us {
                    self.error = Some("Le clip ne peut pas être rogné davantage.".into());
                    return false;
                }
                (
                    source_in_us,
                    duration_us
                        .saturating_add(delta_us)
                        .clamp(minimum_duration_us, maximum_duration_us),
                )
            }
        };
        self.apply_edit(TimelineEdit::Trim {
            clip_id: clip_id.to_owned(),
            source_in_us: next_source_in_us,
            duration_us: next_duration_us,
        })
    }

    pub fn split_selected(&mut self) -> bool {
        let targets: Vec<String> = if !self.selected_clip_ids.is_empty() {
            self.selected_clip_ids.iter().cloned().collect()
        } else if let Some(clip_id) = &self.selected_clip_id {
            vec![clip_id.clone()]
        } else {
            return false;
        };
        if self.active.as_ref().is_some_and(|composition| {
            targets.iter().any(|clip_id| {
                composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == *clip_id)
            })
        }) {
            self.error = Some(
                "Un clip Quiz est atomique; éclate-le en calques natifs avant de le couper.".into(),
            );
            return false;
        }
        if !self.can_split_selected() {
            return false;
        }
        let edits: Vec<TimelineEdit> = targets
            .into_iter()
            .map(|clip_id| TimelineEdit::Split {
                clip_id,
                at_us: self.playhead_us,
            })
            .collect();
        self.apply_edits(&edits)
    }

    pub fn remove_selected(&mut self) -> bool {
        self.remove_selected_with_ripple(false)
    }

    pub fn remove_selected_with_ripple(&mut self, ripple: bool) -> bool {
        let targets: Vec<String> = if !self.selected_clip_ids.is_empty() {
            self.selected_clip_ids.iter().cloned().collect()
        } else if let Some(clip_id) = &self.selected_clip_id {
            vec![clip_id.clone()]
        } else {
            return false;
        };
        let clears_temporary_solo = self
            .temporary_soloed_voiceover_clip_id
            .as_deref()
            .is_some_and(|soloed_id| targets.iter().any(|target| target == soloed_id));
        let main_track_id = self
            .active
            .as_ref()
            .and_then(|composition| composition.tracks.first())
            .map(|track| track.track_id.clone());
        let main_track_magnet_enabled = self.timeline_tools.main_track_magnet_enabled();
        let image_sequencers_present = self
            .active
            .as_ref()
            .is_some_and(|composition| !composition.image_sequencers.is_empty());
        let magnet_ripple_deferred =
            !ripple && main_track_magnet_enabled && image_sequencers_present;
        let edits: Vec<TimelineEdit> = targets
            .into_iter()
            .map(|clip_id| {
                let selected_is_main_track = main_track_magnet_enabled
                    && main_track_id.as_deref().is_some_and(|main_track_id| {
                        self.active.as_ref().is_some_and(|composition| {
                            composition
                                .clip_timing_on_track(&clip_id)
                                .is_some_and(|(_, _, clip_track_id)| clip_track_id == main_track_id)
                        })
                    });
                if !ripple && selected_is_main_track && !image_sequencers_present {
                    if let Some(track_id) = main_track_id.clone() {
                        TimelineEdit::DeleteWithTrackRipple { clip_id, track_id }
                    } else {
                        TimelineEdit::Delete { clip_id, ripple }
                    }
                } else {
                    TimelineEdit::Delete { clip_id, ripple }
                }
            })
            .collect();
        let success = self.apply_edits(&edits);
        if success {
            if clears_temporary_solo {
                self.temporary_soloed_voiceover_clip_id = None;
            }
            self.selected_clip_ids.clear();
            self.selected_clip_id = None;
            if magnet_ripple_deferred {
                self.notice = Some(
                    "La suppression a été appliquée sans ripple : le ripple multi-piste reste bloqué tant qu’un séquenceur d’images est présent.".into(),
                );
            }
        }
        success
    }

    pub fn select_clip(&mut self, clip_id: Option<String>) {
        self.selected_clip_id = clip_id.clone();
        self.selected_clip_ids.clear();
        if let Some(id) = clip_id {
            self.selected_clip_ids.insert(id);
        }
    }

    pub fn toggle_media_asset_selection(&mut self, asset_id: &str, additive: bool) {
        if !additive {
            self.selected_media_asset_ids.clear();
        }
        if additive && self.selected_media_asset_ids.contains(asset_id) {
            self.selected_media_asset_ids.remove(asset_id);
        } else {
            self.selected_media_asset_ids.insert(asset_id.to_owned());
        }
    }

    /// Replaces one sequencer slot with an image from the composition media panel.
    pub fn assign_image_sequencer_slot_asset(
        &mut self,
        instance_id: &str,
        slot_id: &str,
        asset_id: &str,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’import avant de remplacer cette image.".into());
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir cette image.".into());
            return false;
        };
        let Some(instance) = updated
            .image_sequencers
            .iter()
            .find(|instance| instance.instance_id == instance_id)
        else {
            self.error = Some("Le séquenceur ciblé n’existe plus.".into());
            return false;
        };
        if updated.track_is_locked(&instance.track_id) {
            self.error = Some("La piste du séquenceur est verrouillée.".into());
            return false;
        }
        let track_id = instance.track_id.clone();
        let Some(asset) = updated.asset(asset_id) else {
            self.error = Some("L’image déposée n’appartient plus à ce montage.".into());
            return false;
        };
        if asset.kind != CompositionAssetKind::Image {
            self.error = Some("Un slot de séquenceur accepte uniquement une image.".into());
            return false;
        }
        let asset_name = asset.name.clone();
        let Some(slot_index) = instance
            .slots
            .iter()
            .position(|slot| slot.slot_id == slot_id)
        else {
            self.error = Some("Le slot ciblé n’existe plus dans ce séquenceur.".into());
            return false;
        };
        if instance.slots[slot_index].asset_id.as_deref() == Some(asset_id) {
            return false;
        }
        if let Err(error) = updated.update_sequencer_slot(instance_id, slot_index, |slot| {
            slot.asset_id = Some(asset_id.to_owned());
            slot.custom_label = asset_name;
        }) {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_track_id = Some(track_id);
        self.select_clip(Some(instance_id.to_owned()));
        self.mark_changed();
        self.error = None;
        self.notice = Some("L’image du slot a été remplacée depuis le panneau Médias.".into());
        true
    }

    /// Creates one undoable image-sequencer container from the selected image assets.
    /// An empty selection creates one unassigned slot that can be filled in the inspector.
    pub fn create_image_sequencer(&mut self, asset_ids: &[String]) -> bool {
        self.create_image_sequencer_with_config(
            asset_ids,
            crate::editing_studio::image_sequencer::SequencerLayout::default(),
            crate::editing_studio::image_sequencer::DEFAULT_SEQUENCER_CADENCE_US,
        )
    }

    /// Creates one image-sequencer container with its initial layout and cadence in one undo step.
    pub fn create_image_sequencer_with_config(
        &mut self,
        asset_ids: &[String],
        layout: crate::editing_studio::image_sequencer::SequencerLayout,
        cadence_us: i64,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’import avant de créer un séquenceur.".into());
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            self.error = Some("Aucun montage actif ne peut recevoir ce séquenceur.".into());
            return false;
        };
        let track_id = self
            .active_track_id()
            .unwrap_or_else(|| "track-v1".to_owned());
        if updated.track_index(&track_id).is_none() {
            self.error = Some("La piste cible du séquenceur n’existe plus.".into());
            return false;
        }
        if updated.track_is_locked(&track_id) {
            self.error = Some("La piste cible du séquenceur est verrouillée.".into());
            return false;
        }

        let mut ordered_asset_ids = Vec::new();
        let mut seen_asset_ids = HashSet::new();
        for asset_id in asset_ids {
            if !seen_asset_ids.insert(asset_id.as_str()) {
                continue;
            }
            let Some(asset) = updated.asset(asset_id) else {
                self.error = Some("Une image sélectionnée n’appartient plus à ce montage.".into());
                return false;
            };
            if asset.kind != CompositionAssetKind::Image {
                self.error = Some("Un séquenceur d’images accepte uniquement des images.".into());
                return false;
            }
            ordered_asset_ids.push(asset_id.clone());
        }

        let instance_id = format!("sequencer-{}", uuid::Uuid::new_v4().simple());
        let cadence_us = cadence_us.clamp(
            crate::editing_studio::image_sequencer::MIN_SEQUENCER_CADENCE_US,
            crate::editing_studio::image_sequencer::MAX_SEQUENCER_CADENCE_US,
        );
        let slot_count = ordered_asset_ids.len().max(1);
        let duration_us = cadence_us.saturating_mul(slot_count as i64);
        let start_us = self.playhead_us.clamp(
            0,
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(duration_us),
        );
        let slots = ordered_asset_ids
            .iter()
            .enumerate()
            .map(|(index, asset_id)| {
                let mut slot = crate::editing_studio::image_sequencer::SequencerSlot::new(
                    format!("{instance_id}-slot-{}", index + 1),
                    index,
                    Some(asset_id.clone()),
                    cadence_us,
                );
                slot.custom_label = updated
                    .asset(asset_id)
                    .map_or_else(String::new, |asset| asset.name.clone());
                slot
            })
            .chain((ordered_asset_ids.is_empty()).then(|| {
                crate::editing_studio::image_sequencer::SequencerSlot::new(
                    format!("{instance_id}-slot-1"),
                    0,
                    None,
                    duration_us,
                )
            }))
            .collect::<Vec<_>>();
        let instance = crate::editing_studio::image_sequencer::ImageSequencerInstance::new(
            &instance_id,
            &track_id,
            start_us,
            duration_us,
            slots,
        );
        let mut instance = instance;
        instance.layout = layout;
        instance.cadence_us = cadence_us;
        if let Err(error) = updated.add_image_sequencer(instance) {
            self.error = Some(error);
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.selected_media_asset_ids.clear();
        self.selected_track_id = Some(track_id);
        self.select_clip(Some(instance_id));
        self.mark_changed();
        self.error = None;
        self.notice = Some("Séquenceur d’images créé sur la piste active.".into());
        true
    }

    pub fn is_clip_selected(&self, clip_id: &str) -> bool {
        self.selected_clip_ids.contains(clip_id)
            || self.selected_clip_id.as_deref() == Some(clip_id)
    }

    pub fn toggle_clip_selection(&mut self, clip_id: &str) {
        if self.selected_clip_ids.contains(clip_id) {
            self.selected_clip_ids.remove(clip_id);
            if self.selected_clip_id.as_deref() == Some(clip_id) {
                self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
            }
        } else {
            self.selected_clip_ids.insert(clip_id.to_owned());
            self.selected_clip_id = Some(clip_id.to_owned());
        }
    }

    #[allow(dead_code)]
    pub fn set_selected_clips(&mut self, ids: HashSet<String>) {
        self.selected_clip_ids = ids;
        if let Some(ref current) = self.selected_clip_id {
            if !self.selected_clip_ids.contains(current) {
                self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
            }
        } else {
            self.selected_clip_id = self.selected_clip_ids.iter().next().cloned();
        }
    }

    pub fn clear_clip_selection(&mut self) {
        self.selected_clip_id = None;
        self.selected_clip_ids.clear();
    }

    pub fn selected_clip_track_is_locked(&self) -> bool {
        let (Some(composition), Some(clip_id)) =
            (self.active.as_ref(), self.selected_clip_id.as_deref())
        else {
            return false;
        };
        timeline_clip_data(composition, clip_id)
            .is_some_and(|clip| composition.track_is_locked(timeline_clip_track_id(&clip)))
    }

    pub fn select_timeline_clip(&mut self, clip_id: &str) {
        let Some(source_id) = self.timeline_tools.pending_link_source().map(str::to_owned) else {
            self.select_clip(Some(clip_id.to_owned()));
            return;
        };
        if self.read_only() {
            self.timeline_tools.cancel_link();
            self.reject_read_only_edit();
            return;
        }
        self.timeline_tools.cancel_link();
        if !self.selected_clip_ids.contains(clip_id) {
            self.selected_clip_ids.clear();
            self.selected_clip_ids.insert(clip_id.to_owned());
        }
        self.selected_clip_id = Some(clip_id.to_owned());
        if source_id == clip_id {
            self.notice = Some("Liaison annulée : choisis un autre clip cible.".into());
            return;
        }
        if !self
            .active
            .as_ref()
            .is_some_and(|active| active.clip_exists(&source_id) && active.clip_exists(clip_id))
        {
            self.error = Some("Un des clips à lier n’existe plus dans ce montage.".into());
            return;
        }
        if let Some(active) = self.active.as_ref() {
            let source_locked = active
                .clip_timing_on_track(&source_id)
                .is_some_and(|(_, _, track_id)| active.track_is_locked(track_id));
            let target_locked = active
                .clip_timing_on_track(clip_id)
                .is_some_and(|(_, _, track_id)| active.track_is_locked(track_id));
            if source_locked || target_locked {
                self.error = Some("Une piste du groupe est verrouillée.".into());
                return;
            }
            if let Err(error) = active.can_link_clips(&source_id, clip_id) {
                self.error = Some(error);
                return;
            }
        }
        let Some(mut updated) = self.active.clone() else {
            self.error = Some("Aucun montage n’est actif.".into());
            return;
        };
        if let Err(error) = updated.link_clips(&source_id, clip_id) {
            self.error = Some(error);
            return;
        }
        if let Err(error) = updated.validate() {
            self.error = Some(error);
            return;
        }
        self.snapshot_undo();
        self.active = Some(updated);
        self.mark_changed();
        self.notice = Some("Clips liés : ils se déplaceront ensemble.".into());
    }

    pub fn toggle_snap(&mut self) -> bool {
        self.timeline_tools.toggle_snap()
    }

    pub fn set_snap_enabled(&mut self, enabled: bool) -> bool {
        self.timeline_tools.set_snap_enabled(enabled)
    }

    pub fn main_track_magnet_enabled(&self) -> bool {
        self.timeline_tools.main_track_magnet_enabled()
    }

    pub fn set_main_track_magnet_enabled(&mut self, enabled: bool) -> bool {
        self.timeline_tools.set_main_track_magnet_enabled(enabled)
    }

    pub fn selected_clip_is_on_main_track(&self) -> bool {
        let (Some(composition), Some(clip_id)) =
            (self.active.as_ref(), self.selected_clip_id.as_deref())
        else {
            return false;
        };
        let Some(main_track_id) = composition
            .tracks
            .first()
            .map(|track| track.track_id.as_str())
        else {
            return false;
        };
        composition
            .clip_timing_on_track(clip_id)
            .is_some_and(|(_, _, track_id)| track_id == main_track_id)
    }

    pub fn toggle_main_track_magnet(&mut self) -> bool {
        self.timeline_tools.toggle_main_track_magnet()
    }

    pub fn snap_enabled(&self) -> bool {
        self.timeline_tools.snap_enabled()
    }

    pub fn cancel_pending_link(&mut self) {
        let was_pending = self.timeline_tools.pending_link_source().is_some();
        self.timeline_tools.cancel_link();
        if was_pending {
            self.notice = Some("Liaison de clips en attente annulée.".into());
        }
    }

    pub fn link_pending(&self) -> bool {
        self.timeline_tools.pending_link_source().is_some()
    }

    pub fn pending_link_source(&self) -> Option<&str> {
        self.timeline_tools.pending_link_source()
    }

    pub fn can_toggle_link_selected(&self) -> bool {
        if self.link_pending() {
            return true;
        }
        !self.read_only()
            && !self.selected_clip_track_is_locked()
            && self
                .selected_clip_id
                .as_deref()
                .zip(self.active.as_ref())
                .is_some_and(|(clip_id, composition)| composition.clip_exists(clip_id))
    }

    pub fn selected_clip_is_linked(&self) -> bool {
        self.selected_clip_id.as_deref().is_some_and(|clip_id| {
            self.active
                .as_ref()
                .and_then(|composition| composition.linked_clip_group(clip_id))
                .is_some()
        })
    }

    pub fn toggle_link_selected(&mut self) {
        if self.timeline_tools.pending_link_source().is_some() {
            self.timeline_tools.cancel_link();
            self.notice = Some("Liaison annulée.".into());
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.selected_clip_track_is_locked() {
            self.error = Some("La piste du clip sélectionné est verrouillée.".into());
            return;
        }
        let Some(clip_id) = self.selected_clip_id.clone() else {
            self.error = Some("Sélectionne un clip avant de le lier.".into());
            return;
        };
        let is_linked = self.selected_clip_is_linked();
        if is_linked {
            self.snapshot_undo();
            if let Some(active) = &mut self.active {
                active.unlink_clip(&clip_id);
            }
            self.mark_changed();
            self.notice = Some("Clip détaché du groupe.".into());
        } else if self
            .active
            .as_ref()
            .is_some_and(|composition| composition.clip_exists(&clip_id))
        {
            self.timeline_tools.set_pending_link_source(Some(clip_id));
            self.notice = Some("Choisis le second clip à lier.".into());
        } else {
            self.error = Some("Le clip sélectionné n’existe plus dans ce montage.".into());
        }
    }

    pub fn recording_active(&self) -> bool {
        self.timeline_tools.recording_active()
    }

    pub fn recording_is_capturing(&self) -> bool {
        self.timeline_tools.recording_is_capturing()
    }

    pub fn can_toggle_voiceover_recording(&self) -> bool {
        if self.timeline_tools.recording_active() {
            return true;
        }
        if self.read_only() || self.loading || self.saving || self.media_import_pending() {
            return false;
        }
        self.active.as_ref().is_some_and(|composition| {
            let track_id = self
                .active_track_id()
                .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
            !composition.track_is_locked(&track_id)
        })
    }

    pub fn toggle_voiceover_recording(
        &mut self,
        ffmpeg: Result<PathBuf, String>,
        ctx: &egui::Context,
    ) {
        if self.timeline_tools.recording_active() {
            if let Err(error) = self.timeline_tools.stop_recording() {
                self.error = Some(error);
            } else {
                self.notice = Some("Finalisation de la voix off…".into());
            }
            return;
        }
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        if self.loading || self.saving || self.media_import_pending() {
            self.error = Some(
                "Attends la fin du chargement, de l’enregistrement ou de l’import en cours avant de démarrer une voix off."
                    .into(),
            );
            return;
        }
        let Some(composition) = &self.active else {
            self.error = Some("Ouvre un montage avant d’enregistrer une voix off.".into());
            return;
        };
        let track_id = self
            .active_track_id()
            .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
        if composition.track_is_locked(&track_id) {
            self.error = Some("La piste sélectionnée est verrouillée.".into());
            return;
        }
        let ffmpeg = match ffmpeg {
            Ok(ffmpeg) => ffmpeg,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        match self.timeline_tools.start_recording(
            ffmpeg,
            self.project_id.clone(),
            composition.composition_id.clone(),
            track_id,
            self.playhead_us,
            ctx,
        ) {
            Ok(()) => {
                self.error = None;
                self.notice = Some("Recherche d’un micro…".into());
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub fn select_track(&mut self, track_id: &str) {
        if self
            .active
            .as_ref()
            .is_some_and(|composition| composition.track_index(track_id).is_some())
        {
            self.selected_track_id = Some(track_id.to_owned());
        }
    }

    pub fn begin_track_rename(&mut self, track_id: &str) -> bool {
        let Some(track) = self.active.as_ref().and_then(|composition| {
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == track_id)
        }) else {
            return false;
        };
        self.track_rename_target = Some(track.track_id.clone());
        self.track_rename_draft = track.name.clone();
        true
    }

    pub fn finish_track_rename(&mut self) -> bool {
        let Some(track_id) = self.track_rename_target.clone() else {
            return false;
        };
        if !self.apply_edit(TimelineEdit::RenameTrack {
            track_id,
            name: self.track_rename_draft.trim().to_owned(),
        }) {
            return false;
        }
        self.cancel_track_rename();
        true
    }

    pub fn cancel_track_rename(&mut self) {
        self.track_rename_target = None;
        self.track_rename_draft.clear();
    }

    pub fn can_add_track(&self) -> bool {
        !self.read_only()
            && self.active.as_ref().is_some_and(|composition| {
                composition.tracks.len()
                    < crate::editing_studio::composition::MAX_COMPOSITION_TRACKS
            })
    }

    pub fn insert_track_relative(
        &mut self,
        reference_track_id: &str,
        above: bool,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if !self.can_add_track() {
            return None;
        }
        let mut candidate = self.active.clone()?;
        let reference_index = candidate.track_index(reference_track_id)?;
        let track_id = candidate.add_track()?;
        let appended_index = candidate.track_index(&track_id)?;
        let new_track = candidate.tracks.remove(appended_index);
        let insertion_index = reference_index + usize::from(!above);
        candidate
            .tracks
            .insert(insertion_index.min(candidate.tracks.len()), new_track);
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return None;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id.clone());
        self.mark_changed();
        Some(track_id)
    }

    pub(crate) fn active_track_id(&self) -> Option<String> {
        let composition = self.active.as_ref()?;
        if let Some(track_id) = self.selected_track_id.as_deref()
            && composition.track_index(track_id).is_some()
        {
            return Some(track_id.to_owned());
        }
        composition
            .tracks
            .first()
            .map(|track| track.track_id.clone())
    }

    pub fn timeline_drag_active(&self) -> bool {
        self.timeline_drag.is_some()
    }

    pub fn timeline_drag_rejected(&self) -> bool {
        self.timeline_drag_rejected
    }

    pub fn timeline_drag_can_create_track(&self) -> bool {
        self.timeline_drag
            .as_ref()
            .is_some_and(|drag| matches!(drag.mode, TimelineDragMode::Move))
    }

    pub fn timeline_drag_requested_delta_us(&self) -> Option<i64> {
        self.timeline_drag
            .as_ref()
            .map(|drag| drag.last_requested_delta_us)
    }

    pub fn timeline_drag_clip_id(&self) -> Option<&str> {
        let drag = self.timeline_drag.as_ref()?;
        matches!(drag.mode, TimelineDragMode::Move).then_some(drag.clip_id.as_str())
    }

    pub fn preview_asset_drop(
        &self,
        asset_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
    ) -> Option<(i64, i64)> {
        let composition = self.active.as_ref()?;
        let asset = composition.asset(asset_id)?;
        if self.asset_path_unavailable(asset_id, &asset.path).is_some() {
            return None;
        }
        if let Some(track_id) = target_track_id {
            if composition.track_index(track_id).is_none() || composition.track_is_locked(track_id)
            {
                return None;
            }
        }
        let duration_us = if asset.kind == CompositionAssetKind::Image {
            DEFAULT_IMAGE_DURATION_US
        } else {
            asset.duration_us
        };
        if duration_us <= 0 {
            return None;
        }
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, asset);
        let start_us = snap_to_frame(requested_start_us.max(0), fps_num, fps_den).min(
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                .saturating_sub(duration_us),
        );
        let start_us = if let Some(track_id) = target_track_id {
            if asset.kind == CompositionAssetKind::Video {
                video_insert_start_for_track(composition, track_id, start_us, duration_us)?
            } else {
                nearest_track_insert_start(composition, track_id, start_us, duration_us, false)?
            }
        } else {
            start_us
        };
        Some((
            start_us,
            duration_us.min(
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(start_us),
            ),
        ))
    }

    pub fn drop_asset_on_track(
        &mut self,
        asset_id: &str,
        track_id: &str,
        requested_start_us: i64,
    ) -> bool {
        self.drop_asset(asset_id, Some(track_id), requested_start_us)
    }

    pub fn drop_asset_on_new_track(&mut self, asset_id: &str, requested_start_us: i64) -> bool {
        self.drop_asset(asset_id, None, requested_start_us)
    }

    fn drop_asset(
        &mut self,
        asset_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
    ) -> bool {
        let Some(composition) = self.active.as_ref() else {
            return false;
        };
        let Some(asset) = composition.asset(asset_id).cloned() else {
            return false;
        };
        if let Some((_, reason)) = self.asset_path_unavailable(asset_id, &asset.path) {
            self.error = Some(format!(
                "Cette source est indisponible; répare-la avant de créer un clip. {reason}"
            ));
            return false;
        }
        let creates_track = target_track_id.is_none();
        if let Some(track_id) = target_track_id
            && composition.track_index(track_id).is_none()
        {
            return false;
        }
        if target_track_id.is_some_and(|track_id| composition.track_is_locked(track_id)) {
            self.error = Some("La piste de destination est verrouillée.".into());
            return false;
        }
        if creates_track
            && composition.tracks.len()
                >= crate::editing_studio::composition::MAX_COMPOSITION_TRACKS
        {
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return false;
        }
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, &asset);
        let snapped_start_us = snap_to_frame(requested_start_us.max(0), fps_num, fps_den);
        let Some((start_us, clip_duration_us)) =
            self.preview_asset_drop(asset_id, target_track_id, requested_start_us)
        else {
            self.error = Some(
                "Aucun intervalle libre sur cette piste ne peut accueillir ce média dans les six heures autorisées.".into(),
            );
            return false;
        };
        let shifted_to_free_slot = target_track_id.is_some() && start_us != snapped_start_us;
        if clip_duration_us <= 0 {
            return false;
        }

        let clip_id = uuid::Uuid::new_v4().to_string();
        let mut candidate = composition.clone();
        let track_id = if let Some(track_id) = target_track_id {
            track_id.to_owned()
        } else if let Some(track_id) = candidate.add_track() {
            track_id
        } else {
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return false;
        };
        match asset.kind {
            CompositionAssetKind::Image => {
                if candidate.should_adopt_first_visual_media_canvas() {
                    (candidate.width, candidate.height) =
                        crate::editing_studio::composition_canvas_size(asset.width, asset.height);
                }
                candidate.image_clips.push(ImageClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id.clone(),
                    track_id: track_id.clone(),
                    start_us,
                    duration_us: clip_duration_us,
                    design_frame_id: None,
                    scene_id: None,
                    auto_timing: false,
                });
            }
            CompositionAssetKind::Video => {
                if candidate.should_adopt_first_visual_media_canvas() {
                    (candidate.width, candidate.height) =
                        crate::editing_studio::composition_canvas_size(asset.width, asset.height);
                    (candidate.fps_num, candidate.fps_den) =
                        crate::editing_studio::composition_frame_rate(asset.fps_num, asset.fps_den);
                }
                candidate.video_clips.push(VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id.clone(),
                    track_id: track_id.clone(),
                    start_us,
                    source_in_us: 0,
                    duration_us: clip_duration_us,
                });
            }
            CompositionAssetKind::Audio => candidate.audio_clips.push(AudioClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id.clone(),
                track_id: track_id.clone(),
                kind: AudioClipKind::Voiceover,
                start_us,
                source_in_us: 0,
                duration_us: clip_duration_us,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: String::new(),
                voiceover_generation: None,
            }),
        }
        if let Err(error) = candidate.validate() {
            self.error = Some(error);
            return false;
        }
        self.snapshot_undo();
        self.active = Some(candidate);
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip_id);
        self.mark_changed();
        self.notice = Some(if shifted_to_free_slot {
            "Le média a été placé dans le créneau libre le plus proche sur cette piste.".into()
        } else if creates_track {
            "Piste créée et média ajouté à la position du dépôt.".into()
        } else {
            "Clip ajouté à la piste".into()
        });
        true
    }

    pub fn set_playhead_us(&mut self, playhead_us: i64) {
        let duration_us = self.active.as_ref().map_or(0, Composition::duration_us);
        self.playhead_us = playhead_us.clamp(0, duration_us.max(0));
    }

    /// Changes a linked design frame's duration and ripples later V1 frames by
    /// the same amount so the composition remains the timeline authority.
    #[allow(dead_code)]
    pub fn trim_design_clip_with_ripple(
        &mut self,
        clip_id: &str,
        requested_duration_us: i64,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        if let Err(error) = updated.trim_design_clip_ripple(clip_id, requested_duration_us) {
            self.error = Some(error);
            return false;
        }
        if self.active.as_ref() == Some(&updated) {
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.mark_changed();
        true
    }

    /// Trims the left edge of a linked frame while keeping its end fixed. When
    /// V1 is contiguous, the preceding frame absorbs the opposite duration
    /// change so the cut remains gapless.
    #[allow(dead_code)]
    pub fn trim_design_clip_start_with_roll(
        &mut self,
        clip_id: &str,
        requested_start_us: i64,
    ) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        if let Err(error) = updated.trim_design_clip_roll_start(clip_id, requested_start_us) {
            self.error = Some(error);
            return false;
        }
        if self.active.as_ref() == Some(&updated) {
            return false;
        }

        self.snapshot_undo();
        self.active = Some(updated);
        self.mark_changed();
        true
    }

    pub fn begin_timeline_drag(&mut self, clip_id: &str, mode: TimelineDragMode) {
        self.timeline_drag_rejected = false;
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        let Some(active) = &self.active else { return };
        let original = timeline_clip_data(active, clip_id);
        let Some(original) = original else { return };
        if active
            .sequences
            .iter()
            .any(|sequence| sequence.clip_ids.iter().any(|member| member == clip_id))
        {
            self.error = Some(
                "Un clip narratif se réordonne par sa séquence; utilise l’éditeur Montage ou glisse-le horizontalement dans Timeline.".into(),
            );
            return;
        }
        if active.track_is_locked(timeline_clip_track_id(&original)) {
            self.error = Some("La piste du clip sélectionné est verrouillée.".into());
            return;
        }
        let linked_originals = if matches!(mode, TimelineDragMode::Move) {
            let mut linked_ids: HashSet<String> = HashSet::new();
            if let Some(group) = active.linked_clip_group(clip_id) {
                linked_ids.extend(group.iter().cloned());
            }
            if self.selected_clip_ids.contains(clip_id) {
                linked_ids.extend(self.selected_clip_ids.iter().cloned());
            }
            linked_ids.remove(clip_id);
            linked_ids
                .iter()
                .filter_map(|member| timeline_clip_data(active, member))
                .collect()
        } else {
            Vec::new()
        };
        if linked_originals.iter().any(|linked| {
            active.sequences.iter().any(|sequence| {
                sequence
                    .clip_ids
                    .iter()
                    .any(|member| member == timeline_clip_id(linked))
            })
        }) {
            self.error = Some(
                "Un clip lié appartient à une séquence narrative; son déplacement doit rester synchronisé.".into(),
            );
            return;
        }
        if linked_originals
            .iter()
            .any(|linked| active.track_is_locked(timeline_clip_track_id(linked)))
        {
            self.error = Some("Un clip lié se trouve sur une piste verrouillée.".into());
            return;
        }
        let history = TimelineDragHistory {
            dirty_before: self.dirty,
            edit_revision_before: self.edit_revision,
            selected_clip_before: self.selected_clip_id.clone(),
            selected_track_before: self.selected_track_id.clone(),
            error_before: self.error.clone(),
            redo_before: std::mem::take(&mut self.redo),
        };
        self.snapshot_undo();
        self.timeline_drag_history = Some(history);
        if !self.selected_clip_ids.contains(clip_id) {
            self.selected_clip_ids.clear();
            self.selected_clip_ids.insert(clip_id.to_owned());
        }
        self.selected_clip_id = Some(clip_id.to_owned());
        self.timeline_drag = Some(TimelineDrag {
            clip_id: clip_id.to_owned(),
            mode,
            original,
            linked_originals,
            last_requested_delta_us: 0,
        });
    }

    #[cfg(test)]
    pub fn update_timeline_drag(&mut self, delta_us: i64, target_track_id: Option<&str>) {
        self.update_timeline_drag_with_snap(delta_us, target_track_id, false, 0, self.playhead_us);
    }

    pub fn update_timeline_drag_with_snap(
        &mut self,
        delta_us: i64,
        target_track_id: Option<&str>,
        snap_enabled: bool,
        snap_tolerance_us: i64,
        playhead_us: i64,
    ) {
        if let Some(drag) = self.timeline_drag.as_mut() {
            drag.last_requested_delta_us = delta_us;
            self.timeline_drag_rejected = false;
        }
        let delta_us = self.active.as_ref().map_or(delta_us, |c| {
            let frames = (delta_us as f64 * c.fps_num as f64
                / (1_000_000.0 * c.fps_den.max(1) as f64))
                .round();
            (frames * 1_000_000.0 * c.fps_den.max(1) as f64 / c.fps_num.max(1) as f64).round()
                as i64
        });
        let minimum_duration_us = self.active.as_ref().map_or(1, |composition| {
            frame_duration_us(composition.fps_num, composition.fps_den)
        });
        let Some(drag) = self.timeline_drag.as_ref().map(|drag| TimelineDrag {
            clip_id: drag.clip_id.clone(),
            mode: drag.mode,
            original: drag.original.clone(),
            linked_originals: drag.linked_originals.clone(),
            last_requested_delta_us: drag.last_requested_delta_us,
        }) else {
            return;
        };
        let Some(active) = &mut self.active else {
            return;
        };
        let target_track_id = target_track_id.filter(|track_id| {
            active.track_index(track_id).is_some() && !active.track_is_locked(track_id)
        });
        let delta_us = if snap_enabled {
            snap_timeline_drag_delta(
                active,
                &drag,
                delta_us,
                playhead_us,
                snap_tolerance_us,
                &HashSet::new(),
            )
        } else {
            delta_us
        };

        if timeline_drag_range_overlaps_sequence(
            active,
            &drag,
            delta_us,
            target_track_id,
            minimum_duration_us,
        ) {
            self.timeline_drag_rejected = true;
            self.notice = Some(
                "Ce déplacement chevaucherait une séquence narrative; place l’overlay dans un autre intervalle ou sur un autre calque.".into(),
            );
            return;
        }

        let mut move_applied = true;
        if matches!(drag.mode, TimelineDragMode::Move) && !drag.linked_originals.is_empty() {
            move_applied = move_linked_group(active, &drag, delta_us, target_track_id);
        } else {
            match &drag.original {
                TimelineClipData::Video(original) => {
                    let collision_track_id = if matches!(drag.mode, TimelineDragMode::Move) {
                        target_track_id.unwrap_or(&original.track_id)
                    } else {
                        &original.track_id
                    };
                    let other_clips = active
                        .video_clips
                        .iter()
                        .filter(|clip| {
                            clip.clip_id != drag.clip_id && clip.track_id == collision_track_id
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    let source_duration_us = active
                        .asset(&original.asset_id)
                        .map(|asset| asset.duration_us);
                    if let Some(clip) = active
                        .video_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        move_applied = apply_video_timeline_change(
                            clip,
                            original,
                            &other_clips,
                            drag.mode,
                            delta_us,
                            source_duration_us,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Image(original) => {
                    if let Some(clip) = active
                        .image_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            0,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            None,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Text(original) => {
                    let other_clips = active
                        .text_clips
                        .iter()
                        .filter(|clip| {
                            clip.clip_id != drag.clip_id && clip.track_id == original.track_id
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    if let Some(clip) = active
                        .text_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_text_timeline_change(
                            clip,
                            original,
                            &other_clips,
                            drag.mode,
                            delta_us,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Quiz(original) => {
                    if let Some(clip) = active
                        .quiz_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            0,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            None,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Graphic(original) => {
                    if let Some(clip) = active
                        .graphic_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            0,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            None,
                            minimum_duration_us,
                        );
                    }
                }
                TimelineClipData::Audio(original) => {
                    let source_duration_us = active
                        .asset(&original.asset_id)
                        .map(|asset| asset.duration_us);
                    if let Some(clip) = active
                        .audio_clips
                        .iter_mut()
                        .find(|clip| clip.clip_id == drag.clip_id)
                    {
                        apply_timeline_change(
                            clip,
                            original.start_us,
                            original.source_in_us,
                            original.duration_us,
                            drag.mode,
                            delta_us,
                            source_duration_us,
                            minimum_duration_us,
                        );
                        clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
                        clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
                    }
                }
                TimelineClipData::Sequencer(original) => {
                    let (start_us, duration_us) = image_sequencer_drag_bounds(
                        original.start_us,
                        original.duration_us,
                        drag.mode,
                        delta_us,
                        minimum_duration_us,
                    );
                    let mut candidate = active.clone();
                    let edit = if matches!(drag.mode, TimelineDragMode::Move) {
                        TimelineEdit::Move {
                            clip_id: original.instance_id.clone(),
                            start_us,
                        }
                    } else {
                        TimelineEdit::SetBounds {
                            clip_id: original.instance_id.clone(),
                            start_us,
                            source_in_us: 0,
                            duration_us,
                        }
                    };
                    let result = candidate.apply_timeline_edit(&edit).and_then(|_| {
                        if matches!(drag.mode, TimelineDragMode::Move)
                            && let Some(track_id) = target_track_id
                            && track_id != original.track_id
                        {
                            candidate.apply_timeline_edit(&TimelineEdit::SetClipTrack {
                                clip_id: original.instance_id.clone(),
                                track_id: track_id.to_owned(),
                            })?;
                        }
                        Ok(())
                    });
                    match result {
                        Ok(()) => *active = candidate,
                        Err(error) => {
                            move_applied = false;
                            self.error = Some(error);
                        }
                    }
                }
            }
        }
        self.timeline_drag_rejected = !move_applied;
        if matches!(drag.mode, TimelineDragMode::Move)
            && move_applied
            && let Some(target_track_id) = target_track_id
            && active.track_index(target_track_id).is_some()
        {
            self.selected_track_id = Some(target_track_id.to_owned());
            if let Some(clip) = active
                .video_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .image_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .text_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .graphic_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .quiz_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .audio_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            } else if let Some(clip) = active
                .image_sequencers
                .iter_mut()
                .find(|clip| clip.instance_id == drag.clip_id)
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        let changed_clip_ids = std::iter::once(&drag.original)
            .chain(drag.linked_originals.iter())
            .filter_map(|original| {
                let clip_id = timeline_clip_id(original);
                timeline_clip_data(active, clip_id)
                    .as_ref()
                    .is_some_and(|current| current != original)
                    .then(|| clip_id.to_owned())
            })
            .collect::<HashSet<_>>();
        if !changed_clip_ids.is_empty() {
            super::super::timeline_edit::mark_text_audio_passages_for_timeline_changes(
                active,
                &changed_clip_ids,
            );
            let share_notice = {
                let selection = self.timeline_tools.share_selection_mut();
                selection.invalidate_for_edit();
                selection.take_notice()
            };
            if share_notice.is_some() {
                self.notice = share_notice;
            }
            active.updated_at_ms = now_ms();
            self.dirty = true;
            self.error = None;
            self.edit_revision = self.edit_revision.wrapping_add(1);
        }
    }

    pub fn finish_timeline_drag(&mut self) {
        self.timeline_drag_rejected = false;
        let Some(drag) = self.timeline_drag.take() else {
            return;
        };
        if matches!(drag.mode, TimelineDragMode::Move)
            && let Some(active) = self.active.as_mut()
        {
            let moved_text_ids = std::iter::once(&drag.original)
                .chain(drag.linked_originals.iter())
                .filter_map(|original| match original {
                    TimelineClipData::Text(clip) => Some(clip.clip_id.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let mut auto_moved_track = false;
            let mut auto_shifted_time = false;
            for text_clip_id in moved_text_ids {
                let Some((track_id, start_us, duration_us)) = active
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == text_clip_id)
                    .map(|clip| (clip.track_id.clone(), clip.start_us, clip.duration_us))
                else {
                    continue;
                };
                if super::super::timeline_edit::track_text_range_is_free(
                    active,
                    &track_id,
                    Some(&text_clip_id),
                    start_us,
                    duration_us,
                ) {
                    continue;
                }
                let (resolved_track_id, resolved_start_us) =
                    super::super::timeline_edit::resolve_text_clip_lane(
                        active,
                        Some(&text_clip_id),
                        &track_id,
                        start_us,
                        duration_us,
                    );
                if resolved_track_id != track_id {
                    auto_moved_track = true;
                }
                if resolved_start_us != start_us {
                    auto_shifted_time = true;
                }
                if let Some(clip) = active
                    .text_clips
                    .iter_mut()
                    .find(|clip| clip.clip_id == text_clip_id)
                {
                    clip.track_id = resolved_track_id.clone();
                    clip.start_us = resolved_start_us;
                }
                if text_clip_id == drag.clip_id {
                    self.selected_track_id = Some(resolved_track_id);
                }
            }
            if auto_moved_track {
                self.notice =
                    Some("Le clip texte a été placé automatiquement sur une piste libre.".into());
            } else if auto_shifted_time {
                self.notice =
                    Some("Le clip texte a été placé dans le créneau libre le plus proche.".into());
            }
        }
        let unchanged = self
            .active
            .as_ref()
            .zip(self.undo.last())
            .is_some_and(|(active, before)| active == before);
        if unchanged {
            self.undo.pop();
            if let Some(history) = self.timeline_drag_history.take() {
                self.redo = history.redo_before;
                self.dirty = history.dirty_before;
                self.edit_revision = history.edit_revision_before;
                self.error = history.error_before;
            }
            return;
        }
        self.timeline_drag_history = None;
        if self.dirty && !self.saving {
            self.start_save();
        }
    }

    pub fn finish_timeline_drag_on_new_track(
        &mut self,
        delta_us: i64,
        snap_enabled: bool,
        snap_tolerance_us: i64,
        playhead_us: i64,
    ) -> bool {
        let Some(drag) = self
            .timeline_drag
            .as_ref()
            .filter(|drag| matches!(drag.mode, TimelineDragMode::Move))
        else {
            return false;
        };
        let clip_id = drag.clip_id.clone();
        if self.read_only() {
            self.cancel_timeline_drag();
            self.reject_read_only_edit();
            return false;
        }
        let track_id = self
            .active
            .as_mut()
            .and_then(|composition| composition.add_track());
        let Some(track_id) = track_id else {
            self.cancel_timeline_drag();
            self.error = Some(crate::editing_studio::track_limit_reached_message());
            return false;
        };

        self.update_timeline_drag_with_snap(
            delta_us,
            Some(&track_id),
            snap_enabled,
            snap_tolerance_us,
            playhead_us,
        );
        let moved_to_new_track = self
            .active
            .as_ref()
            .and_then(|composition| composition.clip_timing_on_track(&clip_id))
            .is_some_and(|(_, _, current_track_id)| current_track_id == track_id.as_str());
        if !moved_to_new_track {
            self.cancel_timeline_drag();
            return false;
        }
        self.finish_timeline_drag();
        true
    }

    pub fn cancel_timeline_drag(&mut self) {
        self.timeline_drag_rejected = false;
        if self.timeline_drag.take().is_none() {
            return;
        }
        if let Some(before) = self.undo.pop() {
            self.active = Some(before);
        }
        if let Some(history) = self.timeline_drag_history.take() {
            self.redo = history.redo_before;
            self.dirty = history.dirty_before;
            self.edit_revision = history.edit_revision_before;
            self.selected_clip_id = history.selected_clip_before;
            self.selected_track_id = history.selected_track_before;
            self.error = history.error_before;
        }
    }

    pub fn waveform_texture(&self, asset_id: &str) -> Option<&egui::TextureHandle> {
        self.waveform_textures.get(asset_id)
    }

    /// Crêtes vectorielles du média, prêtes à échantillonner par le timeline ;
    /// `None` tant que le calcul d’arrière-plan court ou s’il a échoué.
    pub fn peak_profile(&self, asset_id: &str) -> Option<&PeakProfile> {
        self.peak_profiles.get(asset_id)
    }

    pub fn asset_path_status_checked(&self, asset_id: &str, path: &str) -> bool {
        self.asset_path_statuses
            .get(asset_id)
            .is_some_and(|(checked_path, _)| checked_path == path)
    }

    pub fn asset_path_unavailable(&self, asset_id: &str, path: &str) -> Option<(bool, String)> {
        self.asset_path_statuses
            .get(asset_id)
            .filter(|(checked_path, _)| checked_path == path)
            .and_then(|(_, unavailable)| unavailable.clone())
    }

    fn media_path_check_retry_blocked(&self, path: &str) -> bool {
        self.media_path_retry_after
            .get(path)
            .is_some_and(|retry_after| *retry_after > Instant::now())
    }

    fn note_media_path_check_timeout(&mut self, path: &str) {
        self.media_path_retry_after.insert(
            path.to_owned(),
            Instant::now() + MEDIA_PATH_CHECK_RETRY_DELAY,
        );
    }

    fn poll_asset_path_scan(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.asset_path_scan_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                if message.complete {
                    self.asset_path_scan_rx = None;
                }
                if message.project_id == self.project_id
                    && self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.composition_id == message.composition_id)
                {
                    for (asset_id, path, check) in message.results {
                        let still_current = self.active.as_ref().is_some_and(|active| {
                            active.asset(&asset_id).is_some_and(|asset| {
                                asset.path == path
                                    && check.fingerprint.as_ref().is_none_or(|fingerprint| {
                                        fingerprint
                                            .expected_sha256
                                            .eq_ignore_ascii_case(&asset.sha256)
                                    })
                            })
                        });
                        if still_current {
                            let availability_changed = self
                                .asset_path_statuses
                                .get(&asset_id)
                                .filter(|(checked_path, _)| checked_path == &path)
                                .is_some_and(|(_, previous)| {
                                    previous.is_some() != check.unavailable.as_ref().is_some()
                                });
                            let fingerprint_changed = self.asset_path_fingerprints.get(&asset_id)
                                != check.fingerprint.as_ref();
                            if check.verified {
                                self.media_path_retry_after.remove(&path);
                            } else if check.retry_after_timeout {
                                self.note_media_path_check_timeout(&path);
                            }
                            self.asset_path_statuses
                                .insert(asset_id.clone(), (path.clone(), check.unavailable));
                            if let Some(fingerprint) = check.fingerprint {
                                self.asset_path_fingerprints
                                    .insert(asset_id.clone(), fingerprint);
                            } else {
                                self.asset_path_fingerprints.remove(&asset_id);
                            }
                            if availability_changed || fingerprint_changed {
                                self.invalidate_asset_previews();
                            }
                        }
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.asset_path_scan_rx = None;
                self.asset_path_scan_at = None;
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    pub fn refresh_asset_path_status(&mut self, assets: &[CompositionAsset], ctx: &egui::Context) {
        if assets.is_empty() || self.asset_path_scan_rx.is_some() {
            return;
        }
        if self
            .asset_path_scan_at
            .is_some_and(|checked_at| checked_at.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        let Some(composition) = self.active.as_ref() else {
            return;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let now = Instant::now();
        self.media_path_retry_after
            .retain(|_, retry_after| *retry_after > now);
        let mut paths = Vec::new();
        for asset in assets {
            if self.media_path_check_retry_blocked(&asset.path) {
                self.asset_path_statuses.insert(
                    asset.asset_id.clone(),
                    (
                        asset.path.clone(),
                        Some((
                            false,
                            "La vérification du chemin a expiré; nouvelle tentative différée."
                                .into(),
                        )),
                    ),
                );
                continue;
            }
            paths.push((
                asset.asset_id.clone(),
                asset.path.clone(),
                asset.sha256.clone(),
                self.asset_path_fingerprints.get(&asset.asset_id).cloned(),
            ));
        }
        if paths.is_empty() {
            self.asset_path_scan_at = Some(now);
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.asset_path_scan_rx = Some(rx);
        self.asset_path_scan_at = Some(Instant::now());
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-composition-media-path-scan".into())
            .spawn(move || {
                let next = AtomicUsize::new(0);
                let worker_count = paths.len().min(2);
                thread::scope(|scope| {
                    for _ in 0..worker_count {
                        let tx = tx.clone();
                        let ctx = ctx.clone();
                        let project_id = project_id.clone();
                        let composition_id = composition_id.clone();
                        let paths = &paths;
                        let next = &next;
                        scope.spawn(move || {
                            loop {
                                let index = next.fetch_add(1, Ordering::Relaxed);
                                let Some((asset_id, path, sha256, previous)) =
                                    paths.get(index).cloned()
                                else {
                                    break;
                                };
                                let check = inspect_media_asset(&path, &sha256, previous.as_ref());
                                if tx
                                    .send(AssetPathScanMessage {
                                        project_id: project_id.clone(),
                                        composition_id: composition_id.clone(),
                                        results: vec![(asset_id, path, check)],
                                        complete: false,
                                    })
                                    .is_err()
                                {
                                    break;
                                }
                                ctx.request_repaint();
                            }
                        });
                    }
                });
                let _ = tx.send(AssetPathScanMessage {
                    project_id,
                    composition_id,
                    results: Vec::new(),
                    complete: true,
                });
                ctx.request_repaint();
            })
        {
            self.asset_path_scan_rx = None;
            self.asset_path_scan_at = Some(Instant::now());
            self.error = Some(format!(
                "Impossible de vérifier les chemins des médias : {error}"
            ));
        }
    }

    pub fn video_preview_texture(&self, preview_id: &str) -> Option<&egui::TextureHandle> {
        self.video_preview_textures.get(preview_id)
    }

    pub fn video_preview_error(&self, preview_id: &str) -> Option<&str> {
        self.video_preview_errors
            .get(preview_id)
            .map(String::as_str)
    }

    pub fn request_video_preview(
        &mut self,
        preview_id: &str,
        path: &str,
        frame_index: u64,
        ctx: &egui::Context,
    ) {
        if self.video_preview_attempted.contains(preview_id)
            || self.video_preview_errors.contains_key(preview_id)
            || self.video_preview_rx.is_some()
        {
            return;
        }
        let preview_id = preview_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.video_preview_rx = Some(rx);
        self.video_preview_attempted.insert(preview_id.clone());
        let worker_preview_id = preview_id.clone();
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-video-thumbnail".into())
            .spawn(move || {
                let result = read_video_preview(&path, frame_index);
                let _ = tx.send(VideoPreviewMessage {
                    asset_id: worker_preview_id,
                    result,
                });
                ctx.request_repaint();
            })
        {
            self.video_preview_rx = None;
            self.video_preview_attempted.remove(&preview_id);
            self.video_preview_errors.insert(
                preview_id,
                format!("Impossible de préparer la vignette vidéo : {error}"),
            );
        }
    }

    pub fn request_image_preview(&mut self, asset_id: &str, path: &str, ctx: &egui::Context) {
        if self.video_preview_attempted.contains(asset_id)
            || self.video_preview_errors.contains_key(asset_id)
            || self.video_preview_rx.is_some()
        {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.video_preview_rx = Some(rx);
        self.video_preview_attempted.insert(asset_id.clone());
        let worker_asset_id = asset_id.clone();
        let ctx = ctx.clone();
        if let Err(error) = thread::Builder::new()
            .name("studio-image-thumbnail".into())
            .spawn(move || {
                let result = read_image_preview(&path);
                let _ = tx.send(VideoPreviewMessage {
                    asset_id: worker_asset_id,
                    result,
                });
                ctx.request_repaint();
            })
        {
            self.video_preview_rx = None;
            self.video_preview_attempted.remove(&asset_id);
            self.video_preview_errors.insert(
                asset_id,
                format!("Impossible de préparer la vignette image : {error}"),
            );
        }
    }

    fn poll_video_preview(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.video_preview_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(message) => {
                self.video_preview_rx = None;
                match message.result {
                    Ok(image) => {
                        self.video_preview_errors.remove(&message.asset_id);
                        self.video_preview_textures.insert(
                            message.asset_id,
                            ctx.load_texture(
                                "studio-video-thumbnail",
                                image,
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                    }
                    Err(error) => {
                        self.video_preview_errors.insert(message.asset_id, error);
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.video_preview_rx = None;
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    pub fn request_waveform_preview(&mut self, asset_id: &str, path: &str, ctx: &egui::Context) {
        if self.waveform_attempted.contains(asset_id) || self.waveform_rx.is_some() {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.waveform_rx = Some(rx);
        self.waveform_attempted.insert(asset_id.clone());
        let worker_asset_id = asset_id.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("studio-waveform-preview".into())
            .spawn(move || {
                let result = read_waveform_preview(&path);
                let _ = tx.send(WaveformPreviewMessage {
                    asset_id: worker_asset_id,
                    result,
                });
                ctx.request_repaint();
            })
            .map_err(|error| {
                self.waveform_rx = None;
                self.waveform_attempted.remove(&asset_id);
                self.error = Some(format!("Impossible de charger la forme d’onde : {error}"));
            })
            .ok();
    }

    fn poll_waveform(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.waveform_rx else { return };
        match rx.try_recv() {
            Ok(message) => {
                self.waveform_rx = None;
                match message.result {
                    Ok(image) => {
                        self.waveform_textures.insert(
                            message.asset_id,
                            ctx.load_texture(
                                "studio-audio-waveform",
                                image,
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                    }
                    Err(error) => self.error = Some(error),
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.waveform_rx = None;
                self.error = Some("Le chargement de la forme d’onde s’est interrompu.".into());
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    /// Demande le profil de crêtes d’un média audio. Un seul calcul court à la
    /// fois : les autres clips le réclament à la frame suivante, quand celui-ci
    /// a rendu son résultat.
    pub fn request_peak_profile(
        &mut self,
        asset_id: &str,
        path: &str,
        duration_us: i64,
        ctx: &egui::Context,
    ) {
        if self.peak_attempted.contains(asset_id)
            || self.peak_rx.is_some()
            || !(1..=peak_profile::MAX_PEAK_PROFILE_DURATION_US).contains(&duration_us)
        {
            return;
        }
        let asset_id = asset_id.to_owned();
        let path = PathBuf::from(path);
        let (tx, rx) = mpsc::channel();
        self.peak_rx = Some(rx);
        self.peak_attempted.insert(asset_id.clone());
        let worker_asset_id = asset_id.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("studio-peak-profile".into())
            .spawn(move || {
                let result = peak_profile::load_or_build(&path, duration_us);
                let _ = tx.send(PeakProfileMessage {
                    asset_id: worker_asset_id,
                    result,
                });
                ctx.request_repaint();
            })
            .map_err(|error| {
                self.peak_rx = None;
                self.peak_attempted.remove(&asset_id);
                self.error = Some(format!("Impossible de calculer les crêtes : {error}"));
            })
            .ok();
    }

    fn poll_peaks(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.peak_rx else { return };
        match rx.try_recv() {
            Ok(message) => {
                self.peak_rx = None;
                // Un échec se tait : le timeline garde le corps plein du clip
                // et le média marqué n’est pas ressassé à chaque rendu.
                if let Ok(profile) = message.result {
                    self.peak_profiles.insert(message.asset_id, profile);
                    ctx.request_repaint();
                }
            }
            Err(TryRecvError::Disconnected) => self.peak_rx = None,
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn start_save(&mut self) {
        if self.saving {
            return;
        }
        let Some(composition) = self.active.clone() else {
            return;
        };
        let project_id = self.project_id.clone();
        if project_id.is_empty() || composition.project_id != project_id {
            return;
        }
        let composition_id = composition.composition_id.clone();
        let edit_revision = self.edit_revision;
        let (tx, rx) = mpsc::channel();
        self.saving = true;
        self.saving_revision = Some(edit_revision);
        self.save_rx = Some(rx);
        let spawned = thread::Builder::new()
            .name("studio-composition-save".into())
            .spawn(move || {
                let result =
                    StudioStore::open().and_then(|mut store| store.save_composition(&composition));
                let _ = tx.send(CompositionSaveMessage {
                    project_id,
                    composition_id,
                    edit_revision,
                    result,
                });
            });
        if let Err(error) = spawned {
            self.saving = false;
            self.saving_revision = None;
            self.save_rx = None;
            self.dirty = true;
            self.error = Some(format!(
                "Impossible de lancer la sauvegarde du montage : {error}"
            ));
        }
    }

    fn request_file_import(&mut self, intent: ImportIntent, ctx: &egui::Context) {
        if self.loading || self.load_failed || self.active.is_none() {
            self.error =
                Some("Attends la fin du chargement du montage avant d’importer un média.".into());
            return;
        }
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return;
        }
        self.open_media_file_dialog(intent, self.active_track_id(), None, ctx);
    }

    fn open_media_file_dialog(
        &mut self,
        intent: ImportIntent,
        target_track_id: Option<String>,
        replacement_asset_id: Option<String>,
        ctx: &egui::Context,
    ) {
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.file_dialog_rx = Some(rx);
        self.file_dialog_intent = Some(intent);
        self.file_dialog_track_id = target_track_id;
        self.file_dialog_context = replacement_asset_id.as_ref().and_then(|asset_id| {
            let composition = self.active.as_ref()?;
            let asset = composition.asset(asset_id)?;
            Some(FileDialogContext {
                project_id: self.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                source: replacement_source_identity(asset),
            })
        });
        if replacement_asset_id.is_some() && self.file_dialog_context.is_none() {
            self.file_dialog_rx = None;
            self.file_dialog_intent = None;
            self.file_dialog_track_id = None;
            self.error =
                Some("Aucun montage actif ne peut recevoir le média de remplacement.".into());
            return;
        }
        let ctx = ctx.clone();
        let spawned = thread::Builder::new()
            .name("studio-composition-file-dialog".into())
            .spawn(move || {
                let replacing = replacement_asset_id.is_some();
                let dialog = rfd::FileDialog::new().set_title(match (replacing, intent) {
                    (false, ImportIntent::AnyMedia) => "Importer des médias dans le montage",
                    (false, ImportIntent::Image) => "Ajouter une image fixe au montage",
                    (false, ImportIntent::Video) => "Ajouter une vidéo au montage",
                    (false, ImportIntent::OpenToonzAnimation) => "Importer une animation OpenToonz",
                    (false, ImportIntent::Audio(_)) => "Ajouter un média audio au montage",
                    (true, ImportIntent::Image) => "Choisir l’image de remplacement",
                    (true, ImportIntent::Video) => "Choisir la vidéo de remplacement",
                    (true, ImportIntent::OpenToonzAnimation) => {
                        "Choisir le rendu OpenToonz de remplacement"
                    }
                    (true, ImportIntent::Audio(_)) => "Choisir le média audio de remplacement",
                    (true, ImportIntent::AnyMedia) => "Choisir le média de remplacement",
                });
                let picked: Vec<PathBuf> = match intent {
                    ImportIntent::AnyMedia => {
                        let mut extensions = super::super::media::supported_image_extensions();
                        extensions
                            .extend(["mp4", "aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"]);
                        let filtered = dialog.add_filter("Vidéos, audios et photos", &extensions);
                        if replacing {
                            filtered.pick_file().into_iter().collect()
                        } else {
                            filtered.pick_files().unwrap_or_default()
                        }
                    }
                    ImportIntent::Image => dialog
                        .add_filter(
                            "Images fixes",
                            &super::super::media::supported_image_extensions(),
                        )
                        .pick_file()
                        .into_iter()
                        .collect(),
                    ImportIntent::Video => dialog
                        .add_filter("Vidéo MP4 H.264", &["mp4"])
                        .pick_file()
                        .into_iter()
                        .collect(),
                    ImportIntent::OpenToonzAnimation => dialog
                        .add_filter("Animation OpenToonz WebM VP9 avec alpha", &["webm"])
                        .pick_file()
                        .into_iter()
                        .collect(),
                    ImportIntent::Audio(_) => dialog
                        .add_filter(
                            "Audio",
                            &["aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"],
                        )
                        .pick_file()
                        .into_iter()
                        .collect(),
                };
                let _ = tx.send(picked);
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.file_dialog_rx = None;
            self.file_dialog_intent = None;
            self.file_dialog_track_id = None;
            self.file_dialog_context = None;
            self.error = Some(format!(
                "Impossible d’ouvrir le sélecteur de médias : {error}"
            ));
        }
    }

    fn poll_file_dialog(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.file_dialog_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(mut paths) => {
                let intent = self.file_dialog_intent.take();
                let target_track_id = self.file_dialog_track_id.take();
                let dialog_context = self.file_dialog_context.take();
                let clip_replace_id = self.pending_clip_replace_id.take();
                self.file_dialog_rx = None;
                if paths.is_empty() {
                    ctx.request_repaint();
                    return;
                }
                let Some(intent) = intent else {
                    ctx.request_repaint();
                    return;
                };
                if paths.len() > 1 && dialog_context.is_none() && clip_replace_id.is_none() {
                    if self.active.is_none() {
                        let composition =
                            Composition::blank(&self.project_id, "Montage sans titre");
                        self.set_active(composition, false);
                    }
                    let _ = self.request_media_import_from_paths(paths, ctx);
                    ctx.request_repaint();
                    return;
                }
                let path = paths.remove(0);
                let intent = if matches!(intent, ImportIntent::AnyMedia) {
                    match media_import_intent_for_path(&path) {
                        Some(intent) => intent,
                        None => {
                            self.error =
                                Some("Le format du média choisi n’est pas pris en charge.".into());
                            ctx.request_repaint();
                            return;
                        }
                    }
                } else {
                    intent
                };
                let mut replacement_source = None;
                if let Some(context) = dialog_context {
                    let context_matches = context.project_id == self.project_id
                        && self.active.as_ref().is_some_and(|active| {
                            active.composition_id == context.composition_id
                                && active.asset(&context.source.asset_id).is_some_and(|asset| {
                                    asset_matches_identity(asset, &context.source)
                                })
                        });
                    if !context_matches {
                        self.error = Some(
                            "Le projet ou le montage actif a changé; le remplacement est annulé."
                                .into(),
                        );
                        ctx.request_repaint();
                        return;
                    }
                    replacement_source = Some(context.source);
                }
                if self.active.is_none() {
                    let composition = Composition::blank(&self.project_id, "Montage sans titre");
                    self.set_active(composition, false);
                }
                self.pending_clip_replace_id = clip_replace_id;
                self.start_asset_import_at(
                    path,
                    intent,
                    None,
                    target_track_id,
                    false,
                    replacement_source,
                    true,
                    None,
                    ctx,
                );
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.file_dialog_rx = None;
                self.file_dialog_intent = None;
                self.file_dialog_track_id = None;
                self.file_dialog_context = None;
                self.pending_clip_replace_id = None;
                self.error = Some("Le sélecteur de médias s’est interrompu.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn start_asset_import_at(
        &mut self,
        path: PathBuf,
        intent: ImportIntent,
        insert_start_us: Option<i64>,
        target_track_id: Option<String>,
        delete_source_after_import: bool,
        replacement_source: Option<ReplacementSourceIdentity>,
        insert_on_timeline: bool,
        expected_source_sha256: Option<String>,
        ctx: &egui::Context,
    ) {
        let Some(composition) = self.active.as_ref() else {
            return;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let worker_project_id = project_id.clone();
        let worker_composition_id = composition_id.clone();
        let voiceover_generation = self.pending_voiceover_generation.take();
        let replace_candidate_clip_id = self.pending_voiceover_replace_clip_id.take();
        let voiceover_track_to_create = self.pending_voiceover_track_to_create.take();
        let replace_clip_id = self.pending_clip_replace_id.take();
        let kind = match intent {
            ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
            ImportIntent::Image => CompositionAssetKind::Image,
            ImportIntent::Video | ImportIntent::OpenToonzAnimation => CompositionAssetKind::Video,
            ImportIntent::Audio(_) => CompositionAssetKind::Audio,
        };
        let (tx, rx) = mpsc::channel();
        self.import_rx = Some(rx);
        let ctx = ctx.clone();
        let source_cleanup_path = delete_source_after_import.then(|| path.clone());
        let spawned = thread::Builder::new()
            .name("studio-composition-media-import".into())
            .spawn(move || {
                let result = import_composition_asset(
                    &worker_project_id,
                    &worker_composition_id,
                    &path,
                    kind,
                );
                let replacement_source_check = replacement_source
                    .as_ref()
                    .map(|source| inspect_media_asset(&source.path, &source.sha256, None));
                let imported_asset_fingerprint =
                    result.as_ref().ok().and_then(fingerprint_imported_asset);
                if let Err(mpsc::SendError(message)) = tx.send(AssetImportMessage {
                    project_id,
                    composition_id,
                    intent,
                    insert_on_timeline,
                    expected_source_sha256,
                    insert_start_us,
                    target_track_id,
                    source_cleanup_path,
                    replacement_source,
                    replacement_source_check,
                    imported_asset_fingerprint,
                    voiceover_generation,
                    replace_candidate_clip_id,
                    voiceover_track_to_create,
                    replace_clip_id,
                    result,
                }) {
                    if let Ok(asset) = message.result {
                        let _ = std::fs::remove_file(&asset.path);
                        if let Some(waveform_path) = asset.waveform_path {
                            let _ = std::fs::remove_file(waveform_path);
                        }
                    }
                }
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.import_rx = None;
            self.error = Some(format!("Impossible de lancer l’import du média : {error}"));
        }
    }

    fn poll_recording(&mut self, ctx: &egui::Context) {
        let Some(event) = self.timeline_tools.poll_recording(ctx) else {
            return;
        };
        match event {
            RecordingEvent::Started(device) => {
                self.notice = Some(format!("Enregistrement en cours · {device}"));
            }
            RecordingEvent::Finished {
                project_id,
                composition_id,
                track_id,
                start_us,
                result,
            } => match result {
                Ok(Some(path))
                    if project_id == self.project_id
                        && self
                            .active
                            .as_ref()
                            .is_some_and(|active| active.composition_id == composition_id) =>
                {
                    if self.import_rx.is_some() || self.file_dialog_rx.is_some() {
                        let _ = std::fs::remove_file(path);
                        self.error = Some(
                            "La voix off a été enregistrée, mais un autre import est en cours."
                                .into(),
                        );
                    } else {
                        self.start_asset_import_at(
                            path,
                            ImportIntent::Audio(AudioClipKind::Voiceover),
                            Some(start_us),
                            Some(track_id),
                            true,
                            None,
                            true,
                            None,
                            ctx,
                        );
                    }
                }
                Ok(Some(path)) => {
                    let _ = std::fs::remove_file(path);
                }
                Ok(None) => self.notice = None,
                Err(error) => {
                    self.notice = None;
                    self.error = Some(error);
                }
            },
        }
    }

    fn poll_asset_import(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.import_rx else { return };
        match rx.try_recv() {
            Ok(message) => {
                self.import_rx = None;
                let expected_gemini_sha256 = self.gemini_import_expected_sha256.take();
                let AssetImportMessage {
                    project_id,
                    composition_id,
                    intent,
                    insert_on_timeline,
                    expected_source_sha256,
                    insert_start_us,
                    target_track_id,
                    source_cleanup_path,
                    replacement_source,
                    replacement_source_check,
                    imported_asset_fingerprint,
                    voiceover_generation,
                    replace_candidate_clip_id,
                    voiceover_track_to_create,
                    replace_clip_id,
                    result,
                } = message;
                if let (Some(expected), Ok(asset)) = (&expected_gemini_sha256, &result) {
                    if !asset.sha256.eq_ignore_ascii_case(expected) {
                        if let Ok(asset) = result {
                            remove_imported_asset(asset);
                        }
                        self.error = Some(
                            "Le rendu importé diffère de la génération vocale attendue ; insertion annulée."
                                .into(),
                        );
                        ctx.request_repaint();
                        return;
                    }
                }
                if let (Some(expected), Ok(asset)) = (&expected_source_sha256, &result) {
                    if !asset.sha256.eq_ignore_ascii_case(expected) {
                        if let Ok(asset) = result {
                            remove_imported_asset(asset);
                        }
                        self.error = Some(
                            "L’artefact SVG a changé depuis son enregistrement; son import a été annulé."
                                .into(),
                        );
                        ctx.request_repaint();
                        return;
                    }
                }
                let context_matches = project_id == self.project_id
                    && self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.composition_id == composition_id);
                if !context_matches {
                    if let Ok(asset) = result {
                        remove_imported_asset(asset);
                    }
                    self.error = Some(if source_cleanup_path.is_some() {
                        "Le projet ou le montage actif a changé; le média importé a été écarté et l’enregistrement source a été conservé.".into()
                    } else {
                        "Le projet ou le montage actif a changé; le média importé a été écarté."
                            .into()
                    });
                    ctx.request_repaint();
                    return;
                }
                if let Some(source) = replacement_source.as_ref() {
                    match (result, replacement_source_check) {
                        (Ok(asset), Some(source_check)) => {
                            self.commit_missing_asset_replacement(
                                source,
                                asset,
                                source_check,
                                imported_asset_fingerprint,
                            );
                        }
                        (Ok(asset), None) => {
                            remove_imported_asset(asset);
                            self.error = Some(
                                "La disponibilité de la source n’a pas pu être vérifiée; le remplacement est annulé.".into(),
                            );
                        }
                        (Err(error), _) => self.error = Some(error),
                    }
                    ctx.request_repaint();
                    return;
                }
                if let Some(clip_id) = replace_clip_id {
                    match result {
                        Ok(asset) => self.commit_single_clip_replacement(asset, &clip_id),
                        Err(error) => self.error = Some(error),
                    }
                    ctx.request_repaint();
                    return;
                }
                if !insert_on_timeline {
                    match result {
                        Ok(asset) => {
                            let updated = self.active.as_ref().map(|active| {
                                let mut candidate = active.clone();
                                if candidate.asset(&asset.asset_id).is_some() {
                                    return Err(
                                        "Ce média existe déjà dans la bibliothèque du montage."
                                            .to_owned(),
                                    );
                                }
                                candidate.assets.push(asset.clone());
                                candidate.validate().map(|()| candidate)
                            });
                            match updated {
                                Some(Ok(candidate)) => {
                                    self.snapshot_undo();
                                    self.active = Some(candidate);
                                    self.asset_path_statuses
                                        .insert(asset.asset_id.clone(), (asset.path.clone(), None));
                                    if let Some(fingerprint) = imported_asset_fingerprint {
                                        self.asset_path_fingerprints
                                            .insert(asset.asset_id.clone(), fingerprint);
                                    }
                                    self.mark_changed();
                                    self.notice = Some(
                                        "Le média a été ajouté à la bibliothèque du montage; glisse-le ensuite sur la timeline.".into(),
                                    );
                                }
                                Some(Err(error)) => {
                                    self.error = Some(format!(
                                        "Le média ne peut pas être ajouté à la bibliothèque : {error}"
                                    ));
                                    remove_imported_asset(asset);
                                }
                                None => {
                                    self.error = Some(
                                        "Le montage actif a disparu avant l’ajout du média.".into(),
                                    );
                                    remove_imported_asset(asset);
                                }
                            }
                        }
                        Err(error) => self.error = Some(error),
                    }
                    ctx.request_repaint();
                    return;
                }
                match result {
                    Ok(asset) => {
                        let track_id =
                            target_track_id.unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
                        let requested_start_us = insert_start_us.unwrap_or(self.playhead_us);
                        let insertion = self.active.as_ref().map(|active| {
                            if let Some(generation) = voiceover_generation.as_ref() {
                                if let Some(clip_id) = replace_candidate_clip_id.as_deref() {
                                    build_replaced_voiceover_candidate(
                                        active,
                                        &asset,
                                        clip_id,
                                        generation,
                                    )
                                } else {
                                    let mut insertion_base = active.clone();
                                    let track_result =
                                        if let Some(track) = voiceover_track_to_create.as_ref() {
                                            if insertion_base.track_index(&track.track_id).is_some() {
                                                Err(
                                                    "La piste Voix préparée existe déjà; l’import est annulé."
                                                        .to_owned(),
                                                )
                                            } else {
                                                insertion_base.tracks.push(track.clone());
                                                insertion_base.validate()
                                            }
                                        } else {
                                            Ok(())
                                        };
                                    track_result.and_then(|()| {
                                        build_imported_asset_composition(
                                            &insertion_base,
                                            &asset,
                                            intent,
                                            &track_id,
                                            requested_start_us,
                                        )
                                    })
                                    .map(|(mut candidate, clip_id, start_us, shifted)| {
                                        if let Some(clip) = candidate
                                            .audio_clips
                                            .iter_mut()
                                            .find(|clip| clip.clip_id == clip_id)
                                        {
                                            clip.narration_text = generation.source_text.clone();
                                            clip.voiceover_generation = Some(generation.clone());
                                        }
                                        (candidate, clip_id, start_us, shifted)
                                    })
                                }
                            } else {
                                build_imported_asset_composition(
                                    active,
                                    &asset,
                                    intent,
                                    &track_id,
                                    requested_start_us,
                                )
                            }
                        });
                        match insertion {
                            Some(Ok((candidate, selected_clip_id, inserted_start_us, shifted))) => {
                                let inserted_track_id = candidate
                                    .clip_timing_on_track(&selected_clip_id)
                                    .map(|(_, _, track_id)| track_id.to_owned())
                                    .unwrap_or(track_id);
                                self.snapshot_undo();
                                self.active = Some(candidate);
                                self.asset_path_statuses
                                    .insert(asset.asset_id.clone(), (asset.path.clone(), None));
                                if let Some(fingerprint) = imported_asset_fingerprint {
                                    self.asset_path_fingerprints
                                        .insert(asset.asset_id.clone(), fingerprint);
                                }
                                self.selected_track_id = Some(inserted_track_id);
                                self.selected_clip_id = Some(selected_clip_id);
                                self.mark_changed();
                                self.notice = Some(if replace_candidate_clip_id.is_some() {
                                    if shifted {
                                        format!(
                                            "Prise régénérée et déplacée dans un intervalle libre à {:.3} s.",
                                            inserted_start_us as f64 / 1_000_000.0
                                        )
                                    } else {
                                        "Prise candidate remplacée par la nouvelle génération."
                                            .into()
                                    }
                                } else if voiceover_generation.is_some() && shifted {
                                    format!(
                                        "Prise candidate ajoutée dans un intervalle libre à {:.3} s.",
                                        inserted_start_us as f64 / 1_000_000.0
                                    )
                                } else if voiceover_generation.is_some() {
                                    "Prise candidate ajoutée à la timeline.".into()
                                } else if shifted {
                                    format!(
                                        "Le média a été placé dans un intervalle libre à {:.3} s sur cette piste.",
                                        inserted_start_us as f64 / 1_000_000.0
                                    )
                                } else {
                                    "Média ajouté au montage".into()
                                });
                                if let Some(source_path) = source_cleanup_path {
                                    let _ = std::fs::remove_file(source_path);
                                }
                            }
                            Some(Err(error)) => {
                                self.error = Some(if source_cleanup_path.is_some() {
                                    format!("{error} L’enregistrement source a été conservé.")
                                } else {
                                    error
                                });
                                remove_imported_asset(asset);
                            }
                            None => {
                                self.error = Some(
                                    "Le montage actif a disparu avant l’ajout du média.".into(),
                                );
                                remove_imported_asset(asset);
                            }
                        }
                    }
                    Err(error) => {
                        self.error = Some(if source_cleanup_path.is_some() {
                            format!("{error} L’enregistrement source a été conservé.")
                        } else {
                            error
                        });
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.import_rx = None;
                self.gemini_import_expected_sha256 = None;
                self.pending_voiceover_generation = None;
                self.pending_voiceover_replace_clip_id = None;
                self.error = Some("L’import du média s’est interrompu.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn set_active_after_load(&mut self, composition: Option<Composition>) {
        let preserve_previews =
            self.active
                .as_ref()
                .zip(composition.as_ref())
                .is_some_and(|(previous, next)| {
                    previous.composition_id == next.composition_id
                        && previous.revision == next.revision
                });
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_context_change();
            selection.take_notice()
        };
        self.timeline_drag = None;
        self.timeline_drag_history = None;
        self.pending_missing_asset_removal = None;
        self.pending_voiceover_generation = None;
        self.pending_voiceover_replace_clip_id = None;
        self.pending_voiceover_track_to_create = None;
        self.temporary_soloed_voiceover_clip_id = None;
        self.cancel_track_rename();
        self.cancel_chronology_rename();
        self.chronology_save_rx.clear();
        self.chronology_delete_rx.clear();
        self.active = composition;
        self.auto_blank_ephemeral = false;
        self.selected_clip_id = None;
        self.selected_track_id = self
            .active
            .as_ref()
            .and_then(|composition| composition.tracks.first())
            .map(|track| track.track_id.clone());
        self.playhead_us = 0;
        self.work_area = None;
        self.dirty = false;
        if share_notice.is_some() {
            self.notice = share_notice;
        }
        self.edit_revision = 0;
        self.load_failed = false;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        if !preserve_previews {
            self.video_preview_textures.clear();
            self.video_preview_attempted.clear();
            self.video_preview_errors.clear();
            self.asset_path_statuses.clear();
            self.asset_path_fingerprints.clear();
            self.asset_path_scan_at = None;
            self.waveform_textures.clear();
            self.waveform_attempted.clear();
            self.peak_profiles.clear();
            self.peak_attempted.clear();
        }
        self.video_preview_rx = None;
        self.asset_path_scan_rx = None;
        self.waveform_rx = None;
        self.peak_rx = None;
    }
}

fn limit_texture_cache<K: Eq + std::hash::Hash>(
    textures: &mut HashMap<K, egui::TextureHandle>,
    max_bytes: usize,
    preferred: Option<&K>,
) {
    let mut entries = std::mem::take(textures).into_iter().collect::<Vec<_>>();
    entries.sort_by_key(|(key, texture)| {
        let [width, height] = texture.size();
        let estimated_bytes = width.saturating_mul(height).saturating_mul(4);
        (
            !preferred.is_some_and(|preferred| preferred == key),
            estimated_bytes,
        )
    });

    let mut used_bytes = 0usize;
    for (key, texture) in entries {
        let [width, height] = texture.size();
        let estimated_bytes = width.saturating_mul(height).saturating_mul(4);
        if estimated_bytes <= max_bytes.saturating_sub(used_bytes) {
            used_bytes = used_bytes.saturating_add(estimated_bytes);
            textures.insert(key, texture);
        }
    }
}

fn timeline_clip_data(composition: &Composition, clip_id: &str) -> Option<TimelineClipData> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
        .map(TimelineClipData::Video)
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Image)
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Text)
        })
        .or_else(|| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Graphic)
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Quiz)
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Audio)
        })
        .or_else(|| {
            composition
                .image_sequencers
                .iter()
                .find(|instance| instance.instance_id == clip_id)
                .cloned()
                .map(TimelineClipData::Sequencer)
        })
}

fn timeline_clip_track_id(clip: &TimelineClipData) -> &str {
    match clip {
        TimelineClipData::Video(clip) => &clip.track_id,
        TimelineClipData::Image(clip) => &clip.track_id,
        TimelineClipData::Text(clip) => &clip.track_id,
        TimelineClipData::Graphic(clip) => &clip.track_id,
        TimelineClipData::Quiz(clip) => &clip.track_id,
        TimelineClipData::Audio(clip) => &clip.track_id,
        TimelineClipData::Sequencer(clip) => &clip.track_id,
    }
}

fn timeline_clip_id(clip: &TimelineClipData) -> &str {
    match clip {
        TimelineClipData::Video(clip) => &clip.clip_id,
        TimelineClipData::Image(clip) => &clip.clip_id,
        TimelineClipData::Text(clip) => &clip.clip_id,
        TimelineClipData::Graphic(clip) => &clip.clip_id,
        TimelineClipData::Quiz(clip) => &clip.clip_id,
        TimelineClipData::Audio(clip) => &clip.clip_id,
        TimelineClipData::Sequencer(clip) => &clip.instance_id,
    }
}

fn timeline_clip_bounds(clip: &TimelineClipData) -> (i64, i64) {
    match clip {
        TimelineClipData::Video(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Image(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Text(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Graphic(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Quiz(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Audio(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Sequencer(clip) => (clip.start_us, clip.duration_us),
    }
}

fn image_sequencer_drag_bounds(
    original_start_us: i64,
    original_duration_us: i64,
    mode: TimelineDragMode,
    delta_us: i64,
    minimum_duration_us: i64,
) -> (i64, i64) {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let minimum_duration_us = minimum_duration_us.max(1).min(original_duration_us.max(1));
    match mode {
        TimelineDragMode::Move => (
            original_start_us.saturating_add(delta_us).clamp(
                0,
                MAX_COMPOSITION_DURATION_US.saturating_sub(original_duration_us),
            ),
            original_duration_us,
        ),
        TimelineDragMode::TrimStart => {
            let actual_delta = delta_us.clamp(
                -original_start_us,
                original_duration_us.saturating_sub(minimum_duration_us),
            );
            (
                original_start_us.saturating_add(actual_delta),
                original_duration_us.saturating_sub(actual_delta),
            )
        }
        TimelineDragMode::TrimEnd => {
            let maximum_duration = MAX_COMPOSITION_DURATION_US.saturating_sub(original_start_us);
            let duration_us = if maximum_duration >= minimum_duration_us {
                original_duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original_duration_us
            };
            (original_start_us, duration_us)
        }
    }
}

fn sequence_range_conflict(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    composition.sequences.iter().any(|sequence| {
        sequence.clip_ids.iter().any(|clip_id| {
            composition.clip_timing_on_track(clip_id).is_some_and(
                |(member_start_us, member_duration_us, member_track_id)| {
                    member_track_id == track_id
                        && start_us < member_start_us.saturating_add(member_duration_us)
                        && end_us > member_start_us
                },
            )
        })
    })
}

fn timeline_drag_range_overlaps_sequence(
    composition: &Composition,
    drag: &TimelineDrag,
    delta_us: i64,
    target_track_id: Option<&str>,
    minimum_duration_us: i64,
) -> bool {
    let original_track_id = timeline_clip_track_id(&drag.original);
    let collision_track_id = if matches!(drag.mode, TimelineDragMode::Move) {
        target_track_id.unwrap_or(original_track_id)
    } else {
        original_track_id
    };
    let mut preview = drag.original.clone();
    match &mut preview {
        TimelineClipData::Video(clip) => {
            let original = clip.clone();
            let other_clips = composition
                .video_clips
                .iter()
                .filter(|candidate| {
                    candidate.clip_id != drag.clip_id && candidate.track_id == collision_track_id
                })
                .cloned()
                .collect::<Vec<_>>();
            let source_duration_us = composition
                .asset(&original.asset_id)
                .map(|asset| asset.duration_us);
            if !apply_video_timeline_change(
                clip,
                &original,
                &other_clips,
                drag.mode,
                delta_us,
                source_duration_us,
                minimum_duration_us,
            ) {
                return false;
            }
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Image(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Text(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Graphic(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Quiz(clip) => {
            let original = clip.clone();
            apply_timeline_change(
                clip,
                original.start_us,
                0,
                original.duration_us,
                drag.mode,
                delta_us,
                None,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Audio(clip) => {
            let original = clip.clone();
            let source_duration_us = composition
                .asset(&original.asset_id)
                .map(|asset| asset.duration_us);
            apply_timeline_change(
                clip,
                original.start_us,
                original.source_in_us,
                original.duration_us,
                drag.mode,
                delta_us,
                source_duration_us,
                minimum_duration_us,
            );
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
        TimelineClipData::Sequencer(clip) => {
            let (start_us, duration_us) = image_sequencer_drag_bounds(
                clip.start_us,
                clip.duration_us,
                drag.mode,
                delta_us,
                minimum_duration_us,
            );
            clip.start_us = start_us;
            clip.duration_us = duration_us;
            if matches!(drag.mode, TimelineDragMode::Move)
                && let Some(target_track_id) = target_track_id
            {
                clip.track_id = target_track_id.to_owned();
            }
        }
    }
    let (start_us, duration_us) = timeline_clip_bounds(&preview);
    if sequence_range_conflict(
        composition,
        timeline_clip_track_id(&preview),
        start_us,
        duration_us,
    ) {
        return true;
    }
    if matches!(drag.mode, TimelineDragMode::Move) {
        for linked in &drag.linked_originals {
            let (start_us, duration_us) = timeline_clip_bounds(linked);
            let start_us = start_us.saturating_add(delta_us).clamp(
                0,
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(duration_us),
            );
            if sequence_range_conflict(
                composition,
                timeline_clip_track_id(linked),
                start_us,
                duration_us,
            ) {
                return true;
            }
        }
    }
    false
}

fn snap_timeline_drag_delta(
    composition: &Composition,
    drag: &TimelineDrag,
    delta_us: i64,
    playhead_us: i64,
    tolerance_us: i64,
    additional_dragged_ids: &HashSet<String>,
) -> i64 {
    if tolerance_us <= 0 {
        return delta_us;
    }
    let (start_us, duration_us) = timeline_clip_bounds(&drag.original);
    let edges = match drag.mode {
        TimelineDragMode::Move => [Some(start_us), Some(start_us.saturating_add(duration_us))],
        TimelineDragMode::TrimStart => [Some(start_us), None],
        TimelineDragMode::TrimEnd => [Some(start_us.saturating_add(duration_us)), None],
    };
    let mut dragged_ids = additional_dragged_ids.clone();
    dragged_ids.extend(
        drag.linked_originals
            .iter()
            .map(|clip| timeline_clip_id(clip).to_owned()),
    );
    dragged_ids.insert(drag.clip_id.clone());
    let mut targets = vec![playhead_us.max(0)];
    for clip in composition
        .video_clips
        .iter()
        .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us))
        .chain(
            composition
                .image_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .text_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us)),
        )
        .chain(
            composition
                .audio_clips
                .iter()
                .map(|clip| (clip.clip_id.as_str(), clip.start_us, clip.duration_us)),
        )
    {
        if !dragged_ids.contains(clip.0) {
            targets.push(clip.1.max(0));
            targets.push(clip.1.saturating_add(clip.2).max(0));
        }
    }
    let best = edges
        .iter()
        .flatten()
        .flat_map(|source_edge| {
            targets.iter().map(move |target| {
                let edge = source_edge.saturating_add(delta_us);
                (edge.abs_diff(*target), *source_edge, *target)
            })
        })
        .filter(|(distance, _, _)| *distance <= tolerance_us as u64)
        .min_by_key(|(distance, _, target)| (*distance, *target));
    let Some((_, source_edge, target)) = best else {
        return delta_us;
    };
    let target = snap_to_frame(target, composition.fps_num, composition.fps_den);
    quantize_delta_to_frame(
        target.saturating_sub(source_edge),
        composition.fps_num,
        composition.fps_den,
    )
}

fn move_linked_group(
    composition: &mut Composition,
    drag: &TimelineDrag,
    requested_delta_us: i64,
    target_track_id: Option<&str>,
) -> bool {
    let Some(delta_us) =
        linked_group_move_delta(composition, drag, requested_delta_us, target_track_id)
    else {
        return false;
    };
    for original in std::iter::once(&drag.original).chain(drag.linked_originals.iter()) {
        let (start_us, _) = timeline_clip_bounds(original);
        let clip_id = timeline_clip_id(original);
        let new_start_us = start_us.saturating_add(delta_us);
        if let Some(clip) = composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .image_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .graphic_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .quiz_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        } else if let Some(clip) = composition
            .audio_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        }
    }
    composition.normalize_linked_clip_groups();
    true
}

fn linked_group_move_delta(
    composition: &Composition,
    drag: &TimelineDrag,
    requested_delta_us: i64,
    target_track_id: Option<&str>,
) -> Option<i64> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let members = std::iter::once(&drag.original)
        .chain(drag.linked_originals.iter())
        .collect::<Vec<_>>();
    let mut minimum_delta_us = i64::MIN;
    let mut maximum_delta_us = i64::MAX;
    for member in &members {
        let (start_us, duration_us) = timeline_clip_bounds(member);
        minimum_delta_us = minimum_delta_us.max(start_us.saturating_neg());
        maximum_delta_us = maximum_delta_us.min(
            MAX_COMPOSITION_DURATION_US
                .saturating_sub(start_us)
                .saturating_sub(duration_us),
        );
    }
    if minimum_delta_us > maximum_delta_us {
        return None;
    }
    let requested_delta_us = requested_delta_us.clamp(minimum_delta_us, maximum_delta_us);
    let frame_us = frame_duration_us(composition.fps_num, composition.fps_den);
    let linked_ids = members
        .iter()
        .map(|member| timeline_clip_id(member).to_owned())
        .collect::<HashSet<_>>();
    let mut candidates = vec![
        requested_delta_us,
        0_i64.clamp(minimum_delta_us, maximum_delta_us),
        minimum_delta_us,
        maximum_delta_us,
    ];
    for member in &members {
        let TimelineClipData::Video(video) = member else {
            continue;
        };
        let collision_track_id = if video.clip_id == drag.clip_id {
            target_track_id.unwrap_or(video.track_id.as_str())
        } else {
            video.track_id.as_str()
        };
        for obstacle in composition.video_clips.iter().filter(|obstacle| {
            obstacle.track_id == collision_track_id && !linked_ids.contains(&obstacle.clip_id)
        }) {
            let member_end_us = video.start_us.saturating_add(video.duration_us);
            let boundaries = [
                obstacle.start_us.saturating_sub(member_end_us),
                obstacle
                    .start_us
                    .saturating_add(obstacle.duration_us)
                    .saturating_sub(video.start_us),
            ];
            for boundary in boundaries {
                for frame_offset in [-frame_us, 0, frame_us] {
                    candidates.push(
                        quantize_delta_to_frame(
                            boundary.saturating_add(frame_offset),
                            composition.fps_num,
                            composition.fps_den,
                        )
                        .clamp(minimum_delta_us, maximum_delta_us),
                    );
                }
            }
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
        .into_iter()
        .filter(|delta| {
            let videos = members
                .iter()
                .filter_map(|member| match member {
                    TimelineClipData::Video(video) => Some((
                        video,
                        video.start_us.saturating_add(*delta),
                        video.duration_us,
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let group_video_ids = members
                .iter()
                .filter_map(|member| match member {
                    TimelineClipData::Video(video) => Some(video.clip_id.as_str()),
                    _ => None,
                })
                .collect::<HashSet<_>>();
            let group_videos_do_not_overlap =
                videos
                    .iter()
                    .enumerate()
                    .all(|(index, (video, start_us, duration_us))| {
                        let track_id = if video.clip_id == drag.clip_id {
                            target_track_id.unwrap_or(video.track_id.as_str())
                        } else {
                            video.track_id.as_str()
                        };
                        videos.iter().skip(index + 1).all(
                            |(other, other_start_us, other_duration_us)| {
                                let other_track_id = if other.clip_id == drag.clip_id {
                                    target_track_id.unwrap_or(other.track_id.as_str())
                                } else {
                                    other.track_id.as_str()
                                };
                                track_id != other_track_id
                                    || start_us.saturating_add(*duration_us) <= *other_start_us
                                    || other_start_us.saturating_add(*other_duration_us)
                                        <= *start_us
                            },
                        )
                    });
            group_videos_do_not_overlap
                && videos.iter().all(|(video, start_us, duration_us)| {
                    let collision_track_id = if video.clip_id == drag.clip_id {
                        target_track_id.unwrap_or(video.track_id.as_str())
                    } else {
                        video.track_id.as_str()
                    };
                    let end_us = (*start_us).saturating_add(*duration_us);
                    composition
                        .video_clips
                        .iter()
                        .filter(|obstacle| {
                            obstacle.track_id == collision_track_id
                                && !group_video_ids.contains(obstacle.clip_id.as_str())
                        })
                        .all(|obstacle| {
                            end_us <= obstacle.start_us
                                || *start_us
                                    >= obstacle.start_us.saturating_add(obstacle.duration_us)
                        })
                })
        })
        .min_by_key(|delta| (delta.abs_diff(requested_delta_us), delta.abs_diff(0)))
}

fn frame_duration_us(fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return 33_334;
    }
    (1_000_000_i64.saturating_mul(i64::from(fps_den)))
        .saturating_add(i64::from(fps_num) - 1)
        .checked_div(i64::from(fps_num))
        .unwrap_or(1)
        .max(1)
}

fn quantize_delta_to_frame(delta_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return delta_us;
    }
    let frame = (delta_us as f64 * fps_num as f64 / (1_000_000.0 * fps_den.max(1) as f64)).round();
    (frame * 1_000_000.0 * fps_den.max(1) as f64 / fps_num.max(1) as f64).round() as i64
}

trait TimelineMutableClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        mode: TimelineDragMode,
        original_start_us: i64,
        original_duration_us: i64,
    );
}

impl TimelineMutableClip for VideoClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.source_in_us = source_in_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for TextClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for GraphicClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for AudioClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.source_in_us = source_in_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for ImageClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        _mode: TimelineDragMode,
        _original_start_us: i64,
        _original_duration_us: i64,
    ) {
        self.start_us = start_us;
        self.duration_us = duration_us;
        self.auto_timing = false;
    }
}

impl TimelineMutableClip for QuizClip {
    fn set_timeline_values(
        &mut self,
        start_us: i64,
        _source_in_us: i64,
        duration_us: i64,
        mode: TimelineDragMode,
        original_start_us: i64,
        original_duration_us: i64,
    ) {
        let mut seconds = (duration_us.max(0) + 500_000) / 1_000_000;
        if matches!(mode, TimelineDragMode::TrimStart) {
            let original_end_us = original_start_us.saturating_add(original_duration_us);
            let maximum_seconds = original_end_us / 1_000_000;
            seconds = seconds.min(maximum_seconds.max(1));
            self.start_us = original_end_us.saturating_sub(seconds * 1_000_000);
        } else {
            self.start_us = start_us;
            if matches!(mode, TimelineDragMode::TrimEnd) {
                let maximum_seconds =
                    crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                        .saturating_sub(original_start_us)
                        / 1_000_000;
                seconds = seconds.min(maximum_seconds.max(1));
            }
        }
        let seconds = seconds.clamp(
            i64::from(crate::quiz_video::MIN_DURATION_SECONDS),
            i64::from(crate::quiz_video::MAX_DURATION_SECONDS),
        ) as u32;
        self.set_duration_seconds(seconds);
    }
}

fn snap_to_frame(time_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    if fps_num == 0 || fps_den == 0 {
        return time_us.max(0);
    }
    let frame = (time_us.max(0) as f64 * fps_num as f64 / (1_000_000.0 * fps_den as f64)).round();
    (frame * 1_000_000.0 * fps_den as f64 / fps_num as f64).round() as i64
}

fn apply_timeline_change<T: TimelineMutableClip>(
    clip: &mut T,
    original_start_us: i64,
    original_source_in_us: i64,
    original_duration_us: i64,
    mode: TimelineDragMode,
    delta_us: i64,
    source_duration_us: Option<i64>,
    minimum_duration_us: i64,
) {
    let minimum_duration_us = minimum_duration_us.max(1).min(original_duration_us.max(1));
    let (start_us, source_in_us, duration_us) = match mode {
        TimelineDragMode::Move => (
            original_start_us.saturating_add(delta_us).clamp(
                0,
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(original_duration_us),
            ),
            original_source_in_us,
            original_duration_us,
        ),
        TimelineDragMode::TrimStart => {
            let minimum_delta = source_duration_us.map_or(-original_start_us, |_| {
                -original_start_us.min(original_source_in_us)
            });
            let actual_delta = delta_us.clamp(
                minimum_delta,
                original_duration_us.saturating_sub(minimum_duration_us),
            );
            (
                original_start_us.saturating_add(actual_delta),
                if source_duration_us.is_some() {
                    original_source_in_us.saturating_add(actual_delta)
                } else {
                    0
                },
                original_duration_us.saturating_sub(actual_delta),
            )
        }
        TimelineDragMode::TrimEnd => {
            let mut maximum_duration =
                crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                    .saturating_sub(original_start_us);
            if let Some(source_duration_us) = source_duration_us {
                maximum_duration =
                    maximum_duration.min(source_duration_us.saturating_sub(original_source_in_us));
            }
            let duration_us = if maximum_duration >= minimum_duration_us {
                original_duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original_duration_us
            };
            (original_start_us, original_source_in_us, duration_us)
        }
    };
    clip.set_timeline_values(
        start_us,
        source_in_us,
        duration_us,
        mode,
        original_start_us,
        original_duration_us,
    );
}

fn apply_text_timeline_change(
    clip: &mut TextClip,
    original: &TextClip,
    other_clips: &[TextClip],
    mode: TimelineDragMode,
    delta_us: i64,
    minimum_duration_us: i64,
) {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let minimum_duration_us = minimum_duration_us.max(1).min(original.duration_us.max(1));
    let original_end_us = original.start_us.saturating_add(original.duration_us);
    match mode {
        TimelineDragMode::Move => {
            let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(original.duration_us);
            let start_us = original
                .start_us
                .saturating_add(delta_us)
                .clamp(0, maximum_start);
            clip.set_timeline_values(
                start_us,
                0,
                original.duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
        }
        TimelineDragMode::TrimStart => {
            let previous_end = other_clips
                .iter()
                .map(|other| other.start_us.saturating_add(other.duration_us))
                .filter(|end| *end <= original.start_us)
                .max()
                .unwrap_or(0);
            let maximum_start = original_end_us.saturating_sub(minimum_duration_us);
            let start_us = if previous_end <= maximum_start {
                original
                    .start_us
                    .saturating_add(delta_us)
                    .clamp(previous_end, maximum_start)
            } else {
                original.start_us
            };
            clip.set_timeline_values(
                start_us,
                0,
                original_end_us.saturating_sub(start_us),
                mode,
                original.start_us,
                original.duration_us,
            );
        }
        TimelineDragMode::TrimEnd => {
            let next_start = other_clips
                .iter()
                .filter(|other| other.start_us >= original.start_us)
                .map(|other| other.start_us)
                .min()
                .unwrap_or(MAX_COMPOSITION_DURATION_US);
            let maximum_duration = next_start
                .min(MAX_COMPOSITION_DURATION_US)
                .saturating_sub(original.start_us);
            let duration_us = if maximum_duration >= minimum_duration_us {
                original
                    .duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original.duration_us
            };
            clip.set_timeline_values(
                original.start_us,
                0,
                duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
        }
    }
}

fn apply_video_timeline_change(
    clip: &mut VideoClip,
    original: &VideoClip,
    other_clips: &[VideoClip],
    mode: TimelineDragMode,
    delta_us: i64,
    source_duration_us: Option<i64>,
    minimum_duration_us: i64,
) -> bool {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let minimum_duration_us = minimum_duration_us.max(1).min(original.duration_us.max(1));
    let original_end_us = original.start_us.saturating_add(original.duration_us);
    match mode {
        TimelineDragMode::Move => {
            let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(original.duration_us);
            let requested = original
                .start_us
                .saturating_add(delta_us)
                .clamp(0, maximum_start);
            let Some(start_us) = nearest_video_start(other_clips, requested, original.duration_us)
            else {
                return false;
            };
            clip.set_timeline_values(
                start_us,
                original.source_in_us,
                original.duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
            true
        }
        TimelineDragMode::TrimStart => {
            let previous_end = other_clips
                .iter()
                .map(|other| other.start_us.saturating_add(other.duration_us))
                .filter(|end| *end <= original.start_us)
                .max()
                .unwrap_or(0);
            let earliest_source_time = original.start_us.saturating_sub(original.source_in_us);
            let minimum_start = previous_end.max(earliest_source_time);
            let maximum_start = original_end_us.saturating_sub(minimum_duration_us);
            let start_us = if minimum_start <= maximum_start {
                original
                    .start_us
                    .saturating_add(delta_us)
                    .clamp(minimum_start, maximum_start)
            } else {
                original.start_us
            };
            let source_in_us = original
                .source_in_us
                .saturating_add(start_us.saturating_sub(original.start_us));
            clip.set_timeline_values(
                start_us,
                source_in_us,
                original_end_us.saturating_sub(start_us),
                mode,
                original.start_us,
                original.duration_us,
            );
            true
        }
        TimelineDragMode::TrimEnd => {
            let next_start = other_clips
                .iter()
                .filter(|other| other.start_us >= original.start_us)
                .map(|other| other.start_us)
                .min()
                .unwrap_or(MAX_COMPOSITION_DURATION_US);
            let mut maximum_end = next_start.min(MAX_COMPOSITION_DURATION_US);
            if let Some(source_duration_us) = source_duration_us {
                maximum_end = maximum_end.min(
                    original
                        .start_us
                        .saturating_add(source_duration_us.saturating_sub(original.source_in_us)),
                );
            }
            let maximum_duration = maximum_end.saturating_sub(original.start_us);
            let duration_us = if maximum_duration >= minimum_duration_us {
                original
                    .duration_us
                    .saturating_add(delta_us)
                    .clamp(minimum_duration_us, maximum_duration)
            } else {
                original.duration_us
            };
            clip.set_timeline_values(
                original.start_us,
                original.source_in_us,
                duration_us,
                mode,
                original.start_us,
                original.duration_us,
            );
            true
        }
    }
}

fn nearest_video_start(clips: &[VideoClip], requested_us: i64, duration_us: i64) -> Option<i64> {
    let blockers = clips
        .iter()
        .map(|clip| {
            (
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            )
        })
        .collect::<Vec<_>>();
    nearest_unblocked_start(&blockers, requested_us, duration_us)
}

fn nearest_unblocked_start(
    blockers: &[(i64, i64)],
    requested_us: i64,
    duration_us: i64,
) -> Option<i64> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us);
    let requested_us = requested_us.clamp(0, maximum_start);
    let mut candidates = vec![requested_us, 0, maximum_start];
    for (blocker_start_us, blocker_end_us) in blockers {
        candidates.push(
            blocker_start_us
                .saturating_sub(duration_us)
                .clamp(0, maximum_start),
        );
        candidates.push((*blocker_end_us).clamp(0, maximum_start));
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
        .into_iter()
        .filter(|start_us| {
            blockers.iter().all(|(blocker_start_us, blocker_end_us)| {
                *start_us >= *blocker_end_us
                    || start_us.saturating_add(duration_us) <= *blocker_start_us
            })
        })
        .min_by_key(|start_us| (start_us.abs_diff(requested_us), *start_us))
}

fn nearest_track_insert_start(
    composition: &Composition,
    track_id: &str,
    requested_us: i64,
    duration_us: i64,
    _avoid_video_overlaps: bool,
) -> Option<i64> {
    if composition.track_index(track_id).is_none() {
        return None;
    }
    nearest_unblocked_start(
        &track_all_clip_blockers(composition, track_id),
        requested_us,
        duration_us,
    )
}

pub fn track_content_role(composition: &Composition, track_id: &str) -> TrackContentRole {
    let has_visual = composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .quiz_clips
            .iter()
            .any(|clip| clip.track_id == track_id)
        || composition
            .image_sequencers
            .iter()
            .any(|instance| instance.track_id == track_id);
    let has_text = composition
        .text_clips
        .iter()
        .any(|clip| clip.track_id == track_id);
    let has_audio = composition
        .audio_clips
        .iter()
        .any(|clip| clip.track_id == track_id);
    match (has_visual, has_text, has_audio) {
        (false, false, false) => TrackContentRole::Empty,
        (true, false, false) => TrackContentRole::Visual,
        (false, true, false) => TrackContentRole::Text,
        (false, false, true) => TrackContentRole::Audio,
        _ => TrackContentRole::Mixed,
    }
}

fn track_all_clip_blockers(composition: &Composition, track_id: &str) -> Vec<(i64, i64)> {
    let mut blockers = Vec::new();
    for clip in &composition.video_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for clip in &composition.image_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for clip in &composition.text_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for clip in &composition.audio_clips {
        if clip.track_id == track_id {
            let start_us = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            blockers.push((start_us, start_us.saturating_add(clip.duration_us)));
        }
    }
    for clip in &composition.quiz_clips {
        if clip.track_id == track_id {
            blockers.push((
                clip.start_us,
                clip.start_us.saturating_add(clip.duration_us),
            ));
        }
    }
    for instance in &composition.image_sequencers {
        if instance.track_id == track_id {
            blockers.push((
                instance.start_us,
                instance.start_us.saturating_add(instance.duration_us),
            ));
        }
    }
    for sequence in &composition.sequences {
        for clip_id in &sequence.clip_ids {
            if let Some((start_us, duration_us, member_track_id)) =
                composition.clip_timing_on_track(clip_id)
                && member_track_id == track_id
                && !blockers.iter().any(|(start, end)| {
                    *start == start_us && *end == start_us.saturating_add(duration_us)
                })
            {
                blockers.push((start_us, start_us.saturating_add(duration_us)));
            }
        }
    }
    blockers
}

fn track_range_is_free(
    composition: &Composition,
    track_id: &str,
    start_us: i64,
    duration_us: i64,
) -> bool {
    let end_us = start_us.saturating_add(duration_us);
    !track_all_clip_blockers(composition, track_id)
        .into_iter()
        .any(|(blocker_start, blocker_end)| start_us < blocker_end && end_us > blocker_start)
}

fn track_accepts_role(actual: TrackContentRole, wanted: TrackContentRole) -> bool {
    matches!(actual, TrackContentRole::Empty) || actual == wanted
}

fn track_is_compatible(
    composition: &Composition,
    track_id: &str,
    wanted_role: TrackContentRole,
) -> bool {
    !composition.track_is_locked(track_id)
        && track_accepts_role(track_content_role(composition, track_id), wanted_role)
}

fn resolve_or_create_capcut_track(
    composition: &mut Composition,
    preferred_track_id: Option<&str>,
    wanted_role: TrackContentRole,
    requested_us: i64,
    duration_us: i64,
) -> Option<(String, i64)> {
    use crate::editing_studio::composition::{MAX_COMPOSITION_DURATION_US, MAX_COMPOSITION_TRACKS};
    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let requested_us = requested_us.clamp(0, MAX_COMPOSITION_DURATION_US - duration_us);
    let tracks = composition
        .tracks
        .iter()
        .map(|track| track.track_id.clone())
        .collect::<Vec<_>>();
    let mut ordered = Vec::with_capacity(tracks.len());
    if let Some(preferred) = preferred_track_id
        && tracks.iter().any(|track_id| track_id == preferred)
    {
        ordered.push(preferred.to_owned());
    }
    ordered.extend(
        tracks
            .into_iter()
            .filter(|track_id| Some(track_id.as_str()) != preferred_track_id),
    );

    if let Some(track_id) = ordered.iter().find(|track_id| {
        track_is_compatible(composition, track_id, wanted_role)
            && track_range_is_free(composition, track_id, requested_us, duration_us)
    }) {
        return Some((track_id.clone(), requested_us));
    }

    if wanted_role == TrackContentRole::Visual
        && let Some(preferred) = preferred_track_id
            .filter(|track_id| track_is_compatible(composition, track_id, wanted_role))
        && let Some(start_us) =
            nearest_track_insert_start(composition, preferred, requested_us, duration_us, true)
    {
        return Some((preferred.to_owned(), start_us));
    }

    if composition.tracks.len() < MAX_COMPOSITION_TRACKS {
        let track_id = composition.add_track()?;
        if wanted_role != TrackContentRole::Audio {
            let index = composition.track_index(&track_id)?;
            let new_track = composition.tracks.remove(index);
            composition.tracks.insert(0, new_track);
        }
        return Some((track_id, requested_us));
    }

    ordered
        .into_iter()
        .filter(|track_id| track_is_compatible(composition, track_id, wanted_role))
        .filter_map(|track_id| {
            nearest_track_insert_start(composition, &track_id, requested_us, duration_us, true)
                .map(|start_us| (track_id.to_owned(), start_us))
        })
        .min_by_key(|(_, start_us)| (start_us.abs_diff(requested_us), *start_us))
}

struct MediaMetadataWorkerPermit;

impl Drop for MediaMetadataWorkerPermit {
    fn drop(&mut self) {
        ACTIVE_MEDIA_METADATA_WORKERS.fetch_sub(1, Ordering::AcqRel);
    }
}

enum MediaMetadataResult {
    Found(std::fs::Metadata),
    Missing,
    Unavailable(String),
    Failed(String),
    TimedOut,
    Saturated,
}

fn acquire_media_metadata_worker() -> Option<MediaMetadataWorkerPermit> {
    let mut active = ACTIVE_MEDIA_METADATA_WORKERS.load(Ordering::Acquire);
    loop {
        if active >= MAX_ACTIVE_MEDIA_METADATA_WORKERS {
            return None;
        }
        match ACTIVE_MEDIA_METADATA_WORKERS.compare_exchange_weak(
            active,
            active + 1,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => return Some(MediaMetadataWorkerPermit),
            Err(current) => active = current,
        }
    }
}

fn read_media_metadata(path: &str, timeout: Duration) -> MediaMetadataResult {
    let Some(permit) = acquire_media_metadata_worker() else {
        return MediaMetadataResult::Saturated;
    };
    let path = crate::project_media_paths::resolve_existing_media_path(path);
    let (tx, rx) = mpsc::channel();
    if let Err(error) = thread::Builder::new()
        .name("studio-media-metadata-check".into())
        .spawn(move || {
            let _permit = permit;
            let result = std::fs::metadata(path).map_err(|error| (error.kind(), error.to_string()));
            let _ = tx.send(result);
        })
    {
        return MediaMetadataResult::Failed(format!(
            "Impossible de lancer la vérification du fichier : {error}"
        ));
    }
    match rx.recv_timeout(timeout) {
        Ok(Ok(metadata)) => MediaMetadataResult::Found(metadata),
        Ok(Err((std::io::ErrorKind::NotFound, _))) => MediaMetadataResult::Missing,
        Ok(Err((_, error))) => MediaMetadataResult::Unavailable(error),
        Err(mpsc::RecvTimeoutError::Timeout) => MediaMetadataResult::TimedOut,
        Err(mpsc::RecvTimeoutError::Disconnected) => MediaMetadataResult::Failed(
            "Le contrôle des métadonnées du média s’est interrompu.".into(),
        ),
    }
}

fn inspect_media_asset(
    path: &str,
    expected_sha256: &str,
    previous: Option<&AssetPathFingerprint>,
) -> AssetPathCheck {
    let metadata = match read_media_metadata(path, MEDIA_PATH_CHECK_TIMEOUT) {
        MediaMetadataResult::Found(metadata) => metadata,
        MediaMetadataResult::Missing => {
            return AssetPathCheck {
                unavailable: Some((true, "Le fichier a été déplacé ou supprimé.".to_owned())),
                fingerprint: None,
                verified: true,
                retry_after_timeout: false,
            };
        }
        MediaMetadataResult::Unavailable(error) => {
            return AssetPathCheck {
                unavailable: Some((false, format!("Le fichier est inaccessible : {error}"))),
                fingerprint: None,
                verified: true,
                retry_after_timeout: false,
            };
        }
        MediaMetadataResult::Failed(error) => {
            return AssetPathCheck {
                unavailable: Some((false, error)),
                fingerprint: None,
                verified: false,
                retry_after_timeout: false,
            };
        }
        MediaMetadataResult::TimedOut => {
            return AssetPathCheck {
                unavailable: Some((
                    false,
                    "La vérification du chemin a dépassé huit secondes.".into(),
                )),
                fingerprint: None,
                verified: false,
                retry_after_timeout: true,
            };
        }
        MediaMetadataResult::Saturated => {
            return AssetPathCheck {
                unavailable: Some((
                    false,
                    "La vérification du chemin est différée; trop de contrôles réseau sont bloqués.".into(),
                )),
                fingerprint: None,
                verified: false,
                retry_after_timeout: false,
            };
        }
    };
    if !metadata.is_file() {
        return AssetPathCheck {
            unavailable: Some((
                false,
                "Le chemin enregistré ne désigne pas un fichier.".to_owned(),
            )),
            fingerprint: None,
            verified: true,
            retry_after_timeout: false,
        };
    }

    let size = metadata.len();
    let modified = metadata.modified().ok();
    if let Some(previous) = previous
        && previous.path == path
        && previous
            .expected_sha256
            .eq_ignore_ascii_case(expected_sha256)
        && previous.size == size
        && previous.modified == modified
    {
        return AssetPathCheck {
            unavailable: previous.unavailable.clone(),
            fingerprint: Some(previous.clone()),
            verified: true,
            retry_after_timeout: false,
        };
    }

    // Keep the UI status scan responsive for multi-gigabyte media and network
    // paths. Content integrity remains the responsibility of the existing
    // media reader when it opens the source.
    let unavailable = None;
    AssetPathCheck {
        fingerprint: Some(AssetPathFingerprint {
            path: path.to_owned(),
            expected_sha256: expected_sha256.to_owned(),
            size,
            modified,
            unavailable: unavailable.clone(),
        }),
        unavailable,
        verified: true,
        retry_after_timeout: false,
    }
}

fn fingerprint_imported_asset(asset: &CompositionAsset) -> Option<AssetPathFingerprint> {
    let metadata = std::fs::metadata(&asset.path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    Some(AssetPathFingerprint {
        path: asset.path.clone(),
        expected_sha256: asset.sha256.clone(),
        size: metadata.len(),
        modified: metadata.modified().ok(),
        unavailable: None,
    })
}

fn replacement_source_identity(asset: &CompositionAsset) -> ReplacementSourceIdentity {
    ReplacementSourceIdentity {
        asset_id: asset.asset_id.clone(),
        path: asset.path.clone(),
        sha256: asset.sha256.clone(),
        kind: asset.kind,
    }
}

fn asset_matches_identity(asset: &CompositionAsset, source: &ReplacementSourceIdentity) -> bool {
    asset.asset_id == source.asset_id
        && asset.path == source.path
        && asset.sha256.eq_ignore_ascii_case(&source.sha256)
        && asset.kind == source.kind
}

#[cfg(test)]
fn video_insert_start(clips: &[VideoClip], requested_us: i64, duration_us: i64) -> Option<i64> {
    nearest_video_start(clips, requested_us, duration_us)
}

fn video_insert_start_for_track(
    composition: &Composition,
    track_id: &str,
    requested_us: i64,
    duration_us: i64,
) -> Option<i64> {
    nearest_track_insert_start(composition, track_id, requested_us, duration_us, true)
}

fn build_imported_asset_composition(
    composition: &Composition,
    asset: &CompositionAsset,
    intent: ImportIntent,
    track_id: &str,
    requested_start_us: i64,
) -> Result<(Composition, String, i64, bool), String> {
    let is_opentoonz = matches!(intent, ImportIntent::OpenToonzAnimation);
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;
    let duration_us = match intent {
        ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
        ImportIntent::Image => {
            let fps_num = i64::from(composition.fps_num.max(1));
            let fps_den = i64::from(composition.fps_den.max(1));
            let frame_duration_us = (1_000_000_i64
                .saturating_mul(fps_den)
                .saturating_add(fps_num - 1)
                / fps_num)
                .clamp(1, MAX_COMPOSITION_DURATION_US);
            DEFAULT_IMAGE_DURATION_US
                .max(frame_duration_us)
                .min(MAX_COMPOSITION_DURATION_US)
        }
        ImportIntent::Video | ImportIntent::OpenToonzAnimation | ImportIntent::Audio(_) => {
            asset.duration_us
        }
    };
    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return Err("La durée du média dépasse les six heures autorisées.".into());
    }

    let bounded_request =
        requested_start_us.clamp(0, MAX_COMPOSITION_DURATION_US.saturating_sub(1));
    let mut candidate = composition.clone();
    let normalized_request = if intent.is_video() {
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, asset);
        snap_to_frame(bounded_request, fps_num, fps_den)
    } else {
        bounded_request
    };
    let (insertion_track_id, resolved_start_us) = if is_opentoonz {
        let Some(track_id) = candidate.add_track() else {
            return Err(
                "Le montage a atteint sa limite de pistes; l’animation n’a pas été ajoutée.".into(),
            );
        };
        if let Some(track) = candidate
            .tracks
            .iter_mut()
            .find(|track| track.track_id == track_id)
        {
            track.name = "Personnage".into();
        }
        let index = candidate
            .track_index(&track_id)
            .ok_or_else(|| "La piste d’animation n’a pas pu être créée.".to_owned())?;
        let character_track = candidate.tracks.remove(index);
        candidate.tracks.insert(0, character_track);
        (track_id, normalized_request)
    } else {
        let role = match intent {
            ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
            ImportIntent::Image | ImportIntent::Video => TrackContentRole::Visual,
            ImportIntent::Audio(_) => TrackContentRole::Audio,
            ImportIntent::OpenToonzAnimation => unreachable!(),
        };
        resolve_or_create_capcut_track(
            &mut candidate,
            Some(track_id),
            role,
            normalized_request,
            duration_us,
        )
        .ok_or_else(|| {
            "Aucune piste compatible disponible; le nombre maximal de pistes est atteint."
                .to_owned()
        })?
    };
    let start_us = if matches!(intent, ImportIntent::Audio(AudioClipKind::Voiceover)) {
        nearest_voiceover_candidate_start(
            &candidate,
            &insertion_track_id,
            resolved_start_us,
            duration_us,
            None,
        )
    } else {
        nearest_track_insert_start(
            &candidate,
            &insertion_track_id,
            resolved_start_us,
            duration_us,
            true,
        )
    };
    let Some(start_us) = start_us else {
        return Err(
            "Aucun intervalle libre sur cette piste ne peut accueillir le média dans les six heures autorisées.".into(),
        );
    };

    let clip_id = uuid::Uuid::new_v4().to_string();
    if !candidate
        .assets
        .iter()
        .any(|existing| existing.asset_id == asset.asset_id)
    {
        candidate.assets.push(asset.clone());
    }
    match intent {
        ImportIntent::AnyMedia => unreachable!("AnyMedia must be resolved before import"),
        ImportIntent::Image => {
            if candidate.should_adopt_first_visual_media_canvas() {
                (candidate.width, candidate.height) =
                    crate::editing_studio::composition_canvas_size(asset.width, asset.height);
            }
            candidate.image_clips.push(ImageClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id.clone(),
                track_id: insertion_track_id.clone(),
                start_us,
                duration_us,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        ImportIntent::Video | ImportIntent::OpenToonzAnimation => {
            if candidate.should_adopt_first_visual_media_canvas() {
                (candidate.width, candidate.height) =
                    crate::editing_studio::composition_canvas_size(asset.width, asset.height);
            }
            if candidate.video_clips.is_empty() {
                (candidate.fps_num, candidate.fps_den) =
                    crate::editing_studio::composition_frame_rate(asset.fps_num, asset.fps_den);
            }
            candidate
                .video_clips
                .push(crate::editing_studio::VideoClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id.clone(),
                    track_id: insertion_track_id.clone(),
                    start_us,
                    source_in_us: 0,
                    duration_us,
                });
        }
        ImportIntent::Audio(kind) => candidate.audio_clips.push(AudioClip {
            clip_id: clip_id.clone(),
            asset_id: asset.asset_id.clone(),
            track_id: insertion_track_id,
            kind,
            start_us,
            source_in_us: 0,
            duration_us,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        }),
    }
    candidate.validate()?;

    Ok((candidate, clip_id, start_us, start_us != normalized_request))
}

fn build_replaced_voiceover_candidate(
    composition: &Composition,
    asset: &CompositionAsset,
    clip_id: &str,
    generation: &VoiceoverGenerationMetadata,
) -> Result<(Composition, String, i64, bool), String> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    if asset.duration_us <= 0 || asset.duration_us > MAX_COMPOSITION_DURATION_US {
        return Err("La durée de la nouvelle voix dépasse les six heures autorisées.".into());
    }
    let Some(original) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return Err("La prise candidate à régénérer n’existe plus.".into());
    };
    if original.kind != AudioClipKind::Voiceover
        || original
            .voiceover_generation
            .as_ref()
            .is_none_or(|metadata| metadata.status != VoiceoverCandidateStatus::Candidate)
    {
        return Err("La prise a été validée ou n’est plus une voix off candidate.".into());
    }
    if composition.track_index(&original.track_id).is_none() {
        return Err("La piste Voix n’existe plus; la régénération est annulée.".into());
    }
    if composition.track_is_locked(&original.track_id) {
        return Err("La piste Voix est verrouillée; la régénération est annulée.".into());
    }

    let requested_start_us =
        composition.effective_audio_clip_start_us(&original.clip_id, original.start_us);
    let duration_us = asset.duration_us;
    let Some(start_us) = nearest_voiceover_candidate_start(
        composition,
        &original.track_id,
        requested_start_us,
        duration_us,
        Some(clip_id),
    ) else {
        return Err(
            "Aucun intervalle libre sur la piste Voix ne peut accueillir la nouvelle prise.".into(),
        );
    };
    let mut candidate = composition.clone();
    candidate.assets.push(asset.clone());
    if start_us != requested_start_us {
        let shift_us = start_us.saturating_sub(requested_start_us);
        if let Some(anchor) = candidate
            .text_audio
            .audio
            .iter_mut()
            .find(|treatment| treatment.clip_id == clip_id)
            .and_then(|treatment| treatment.anchor.as_mut())
        {
            anchor.offset_us = anchor.offset_us.saturating_add(shift_us);
        }
    }
    let Some(replaced) = candidate
        .audio_clips
        .iter_mut()
        .find(|clip| clip.clip_id == clip_id)
    else {
        return Err("La prise candidate a disparu pendant la régénération.".into());
    };
    replaced.asset_id = asset.asset_id.clone();
    replaced.start_us = start_us;
    replaced.source_in_us = 0;
    replaced.duration_us = duration_us;
    replaced.fade_in_us = replaced.fade_in_us.min(duration_us);
    replaced.fade_out_us = replaced.fade_out_us.min(duration_us);
    replaced.narration_text = generation.source_text.clone();
    replaced.voiceover_generation = Some(generation.clone());
    candidate.validate()?;
    Ok((
        candidate,
        clip_id.to_owned(),
        start_us,
        start_us != requested_start_us,
    ))
}

fn nearest_voiceover_candidate_start(
    composition: &Composition,
    track_id: &str,
    requested_us: i64,
    duration_us: i64,
    excluded_clip_id: Option<&str>,
) -> Option<i64> {
    let mut blockers = Vec::new();
    blockers.extend(
        composition
            .audio_clips
            .iter()
            .filter(|clip| {
                Some(clip.clip_id.as_str()) != excluded_clip_id
                    && (clip.track_id == track_id || clip.kind == AudioClipKind::Voiceover)
            })
            .map(|clip| {
                let start_us =
                    composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                (start_us, start_us.saturating_add(clip.duration_us))
            }),
    );
    blockers.extend(
        composition
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            }),
    );
    blockers.extend(
        composition
            .image_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            }),
    );
    blockers.extend(
        composition
            .text_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .map(|clip| {
                (
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            }),
    );
    nearest_unblocked_start(&blockers, requested_us, duration_us)
}

fn remove_imported_asset(asset: CompositionAsset) {
    let path = PathBuf::from(asset.path);
    let peaks = peak_profile::cache_path(&path);
    let waveform = asset.waveform_path.map(PathBuf::from);
    thread::spawn(move || {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(peaks);
        if let Some(waveform) = waveform {
            let _ = std::fs::remove_file(waveform);
        }
    });
}

fn read_waveform_preview(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    const MAX_WAVEFORM_BYTES: u64 = 8 * 1024 * 1024;
    let resolved =
        crate::project_media_paths::resolve_existing_media_path(path.to_string_lossy().as_ref());
    if !resolved.is_file() {
        return Err("La forme d’onde est introuvable.".into());
    }
    if !crate::project_media_paths::is_allowed_media_path(&resolved) {
        return Err("La forme d’onde se trouve hors d'un emplacement autorisé.".into());
    }
    let metadata = std::fs::metadata(&resolved)
        .map_err(|error| format!("Impossible de vérifier la forme d’onde : {error}"))?;
    if metadata.len() > MAX_WAVEFORM_BYTES {
        return Err("La forme d’onde dépasse la limite de 8 Mio.".into());
    }
    let bytes = std::fs::read(&resolved)
        .map_err(|error| format!("Impossible de lire la forme d’onde : {error}"))?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("La forme d’onde est illisible : {error}"))?
        .thumbnail(1400, 96)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

fn read_video_preview(
    path: &std::path::Path,
    frame_index: u64,
) -> Result<egui::ColorImage, String> {
    let resolved =
        crate::project_media_paths::resolve_existing_media_path(path.to_string_lossy().as_ref());
    if !resolved.is_file() {
        return Err("Le média vidéo est introuvable.".into());
    }
    if !crate::project_media_paths::is_allowed_media_path(&resolved) {
        return Err("Le média vidéo se trouve hors d'un emplacement autorisé.".into());
    }
    let bytes = crate::editing_studio::extract_frame_png(&resolved, frame_index)?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("La vignette vidéo est illisible : {error}"))?
        .thumbnail(320, 180)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

pub(crate) fn read_image_preview_scaled(
    path: &std::path::Path,
    max_dimension: u32,
) -> Result<egui::ColorImage, String> {
    let resolved =
        crate::project_media_paths::resolve_existing_media_path(path.to_string_lossy().as_ref());
    if !resolved.is_file() {
        return Err("Le média image est introuvable.".into());
    }
    if !crate::project_media_paths::is_allowed_media_path(&resolved) {
        return Err("Le média image se trouve hors d'un emplacement autorisé.".into());
    }
    let is_svg = resolved
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if is_svg {
        const MAX_SVG_PREVIEW_BYTES: u64 = 20 * 1024 * 1024;
        let metadata = std::fs::metadata(&resolved)
            .map_err(|error| format!("Impossible de lire la taille du SVG : {error}"))?;
        if metadata.len() > MAX_SVG_PREVIEW_BYTES {
            return Err("Le SVG dépasse la limite d’aperçu de 20 Mio.".into());
        }
        let bytes = std::fs::read(&resolved)
            .map_err(|error| format!("La vignette SVG est illisible : {error}"))?;
        return crate::artifact_access::decode_svg_bytes(&bytes);
    }
    let image = image::open(&resolved)
        .map_err(|error| format!("La vignette image est illisible : {error}"))?
        .thumbnail(max_dimension, max_dimension)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

fn read_image_preview(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    read_image_preview_scaled(path, 320)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn composition_payload_matches(left: &Composition, right: &Composition) -> bool {
    let mut left = left.clone();
    let mut right = right.clone();
    left.revision = 0;
    right.revision = 0;
    left.updated_at_ms = 0;
    right.updated_at_ms = 0;
    left == right
}

fn asset_drop_frame_rate(composition: &Composition, asset: &CompositionAsset) -> (u32, u32) {
    if asset.kind == CompositionAssetKind::Video
        && composition.video_clips.is_empty()
        && composition.image_clips.is_empty()
    {
        crate::editing_studio::composition_frame_rate(asset.fps_num, asset.fps_den)
    } else {
        (composition.fps_num, composition.fps_den)
    }
}

#[cfg(test)]
#[path = "composition_editor/capcut_chronologies.rs"]
mod capcut_chronology_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn test_image_asset(asset_id: &str) -> CompositionAsset {
        CompositionAsset {
            asset_id: asset_id.into(),
            kind: CompositionAssetKind::Image,
            name: format!("{asset_id}.png"),
            path: format!("C:/fixture/{asset_id}.png"),
            sha256: "a".repeat(64),
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }
    }

    #[test]
    fn selected_images_create_one_undoable_sequencer_in_selection_order() {
        let mut composition = Composition::blank("project", "Images sélectionnées");
        composition.assets = vec![test_image_asset("image-a"), test_image_asset("image-b")];
        let before = composition.clone();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.playhead_us = 2_000_000;
        let selected = vec!["image-b".to_owned(), "image-a".to_owned()];

        assert!(editor.create_image_sequencer(&selected));
        let sequence = &editor.active.as_ref().unwrap().image_sequencers[0];
        assert_eq!(sequence.start_us, 2_000_000);
        assert_eq!(
            sequence
                .slots
                .iter()
                .map(|slot| slot.asset_id.as_deref())
                .collect::<Vec<_>>(),
            [Some("image-b"), Some("image-a")]
        );
        assert!(editor.can_undo());

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert!(restored.image_sequencers.is_empty());
        assert_eq!(restored.assets, before.assets);
    }

    #[test]
    fn dropping_an_image_replaces_one_sequencer_slot_and_is_undoable() {
        let mut composition = Composition::blank("project", "Remplacement de slot");
        composition.assets.push(test_image_asset("image-a"));
        composition
            .image_sequencers
            .push(ImageSequencerInstance::new(
                "sequence-a",
                "track-1",
                0,
                1_000_000,
                vec![crate::editing_studio::image_sequencer::SequencerSlot::new(
                    "slot-a", 0, None, 1_000_000,
                )],
            ));
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        assert!(editor.assign_image_sequencer_slot_asset("sequence-a", "slot-a", "image-a"));
        let assigned = &editor.active.as_ref().unwrap().image_sequencers[0].slots[0];
        assert_eq!(assigned.asset_id.as_deref(), Some("image-a"));
        assert_eq!(assigned.custom_label, "image-a.png");
        assert!(editor.can_undo());

        editor.undo();
        assert_eq!(
            editor.active.as_ref().unwrap().image_sequencers[0].slots[0].asset_id,
            None
        );
    }

    #[test]
    fn sequencer_timeline_drag_moves_trims_both_edges_and_undoes_atomically() {
        let mut composition = Composition::blank("project", "Timeline séquenceur");
        let second_track_id = composition.add_track().unwrap();
        let slots = (0..2)
            .map(|index| {
                crate::editing_studio::image_sequencer::SequencerSlot::new(
                    format!("slot-{index}"),
                    index,
                    None,
                    500_000,
                )
            })
            .collect();
        composition
            .add_image_sequencer(ImageSequencerInstance::new(
                "sequence-a",
                "track-1",
                2_000_000,
                1_000_000,
                slots,
            ))
            .unwrap();
        let original = composition.clone();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        editor.begin_timeline_drag("sequence-a", TimelineDragMode::Move);
        editor.update_timeline_drag(1_500_000, Some(&second_track_id));
        editor.finish_timeline_drag();
        let moved = &editor.active.as_ref().unwrap().image_sequencers[0];
        assert_eq!(moved.start_us, 3_500_000);
        assert_eq!(moved.track_id, second_track_id);

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.image_sequencers, original.image_sequencers);

        editor.begin_timeline_drag("sequence-a", TimelineDragMode::TrimStart);
        editor.update_timeline_drag(200_000, None);
        editor.finish_timeline_drag();
        let left_trimmed = &editor.active.as_ref().unwrap().image_sequencers[0];
        assert_eq!(left_trimmed.start_us, 2_200_000);
        assert_eq!(left_trimmed.duration_us, 800_000);
        assert_eq!(left_trimmed.slots[0].duration_us, 300_000);
        assert_eq!(left_trimmed.slots[1].duration_us, 500_000);

        editor.begin_timeline_drag("sequence-a", TimelineDragMode::TrimEnd);
        editor.update_timeline_drag(300_000, None);
        editor.finish_timeline_drag();
        let right_trimmed = &editor.active.as_ref().unwrap().image_sequencers[0];
        assert_eq!(right_trimmed.duration_us, 1_100_000);
        assert_eq!(
            right_trimmed
                .slots
                .iter()
                .map(|slot| slot.duration_us)
                .sum::<i64>(),
            1_100_000
        );
    }

    #[test]
    fn broll_assembly_commits_once_and_undo_restores_the_original_composition() {
        let mut composition = Composition::blank("broll-transaction-project", "B-roll transaction");
        let target_track_id = composition.add_track().unwrap();
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == target_track_id)
            .unwrap()
            .name = "Habillage".into();
        let asset = CompositionAsset {
            asset_id: "broll-transaction-asset".into(),
            kind: CompositionAssetKind::Video,
            name: "forest.mp4".into(),
            path: "C:/fixture/forest.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 10_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        let source = crate::editing_studio::BrollSource {
            asset: asset.clone(),
            scene_change_times_us: Vec::new(),
            warning: None,
        };
        let plan = crate::editing_studio::build_broll_plan(
            &composition,
            &[source],
            &crate::editing_studio::BrollPlanOptions {
                target_track_id: target_track_id.clone(),
                start_us: 0,
                duration_us: 2_000_000,
                strategy: crate::editing_studio::BrollPacingStrategy::CadenceUs {
                    cadence_us: 1_500_000,
                },
                under_supply: crate::editing_studio::BrollUnderSupply::Loop,
                fill_selection: None,
            },
            &[],
            &[],
        )
        .unwrap();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition.clone());
        let prepared = PreparedBrollAssembly {
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            edit_revision: editor.edit_revision(),
            assets: vec![asset],
            plan,
            copied_paths: Vec::new(),
        };

        let receipt = editor
            .apply_broll_assembly(prepared, VideoScalingMode::FitBlurBackdrop)
            .unwrap();

        assert_eq!(receipt.status, "applied");
        assert!(receipt.undo_available);
        let committed = editor.active.as_ref().unwrap();
        assert_eq!(committed.video_clips.len(), receipt.inserted_clip_count);
        assert!(committed.video_clips.iter().all(|clip| {
            clip.track_id == target_track_id
                && committed
                    .source_audio_muted_clip_ids
                    .contains(&clip.clip_id)
                && committed.media_fit_mode(&clip.clip_id) == MediaFitMode::Contain
                && committed.canvas_background_mode(&clip.clip_id) == CanvasBackgroundMode::Blur
        }));

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert!(restored.video_clips.is_empty());
        assert!(restored.assets.is_empty());
        assert_eq!(restored.tracks, composition.tracks);
        assert!(!editor.can_undo());
    }

    #[test]
    fn broll_assembly_is_rejected_while_a_media_import_is_pending() {
        let composition = Composition::blank("broll-pending-project", "B-roll import en cours");
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition.clone());
        let (_sender, receiver) = mpsc::channel();
        editor.import_rx = Some(receiver);
        let prepared = PreparedBrollAssembly {
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            edit_revision: editor.edit_revision(),
            assets: Vec::new(),
            plan: crate::editing_studio::BrollPlan {
                project_id: composition.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                target_track_id: "track-1".into(),
                start_us: 0,
                requested_end_us: 1_000_000,
                coverage_end_us: 1_000_000,
                requested_duration_us: 1_000_000,
                coverage_us: 1_000_000,
                clips: Vec::new(),
                warnings: Vec::new(),
            },
            copied_paths: Vec::new(),
        };

        let error = editor
            .apply_broll_assembly(prepared, VideoScalingMode::CenterCrop)
            .unwrap_err();

        assert!(error.contains("import"), "{error}");
        assert_eq!(editor.active.as_ref(), Some(&composition));
        assert!(!editor.can_undo());
    }

    #[test]
    fn multi_clip_selection_and_batch_deletion_in_single_undo_step() {
        let mut composition = Composition::blank("multi-select-proj", "Test");
        composition.text_clips = vec![
            TextClip {
                clip_id: "text-1".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Premier".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
            TextClip {
                clip_id: "text-2".into(),
                track_id: "track-1".into(),
                start_us: 2_500_000,
                duration_us: 2_000_000,
                text: "Deuxième".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
            TextClip {
                clip_id: "text-3".into(),
                track_id: "track-1".into(),
                start_us: 5_000_000,
                duration_us: 2_000_000,
                text: "Troisième".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
        ];
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        // Select first clip
        editor.select_clip(Some("text-1".into()));
        assert!(editor.is_clip_selected("text-1"));
        assert_eq!(editor.selected_clip_ids.len(), 1);

        // Multi-select second clip with toggle
        editor.toggle_clip_selection("text-2");
        assert!(editor.is_clip_selected("text-1"));
        assert!(editor.is_clip_selected("text-2"));
        assert_eq!(editor.selected_clip_ids.len(), 2);

        // Remove both selected in one batch
        assert!(editor.remove_selected());
        assert_eq!(editor.active.as_ref().unwrap().text_clips.len(), 1);
        assert_eq!(
            editor.active.as_ref().unwrap().text_clips[0].clip_id,
            "text-3"
        );
        assert!(editor.selected_clip_ids.is_empty());
        assert!(editor.selected_clip_id.is_none());

        // Undo restores both clips
        editor.undo();
        assert_eq!(editor.active.as_ref().unwrap().text_clips.len(), 3);
    }

    #[test]
    fn design_frame_ripple_trim_persists_the_clip_duration_and_shifts_following_v1_frames() {
        let mut composition = Composition::blank("frame-ripple-proj", "Timeline");
        composition
            .tracks
            .push(crate::editing_studio::CompositionTrack {
                track_id: "track-v1".into(),
                name: "V1 · Frames".into(),
                locked: false,
                visible: true,
                muted: false,
            });
        composition.assets.push(CompositionAsset {
            asset_id: "frame-image".into(),
            kind: CompositionAssetKind::Image,
            name: "frame.png".into(),
            path: std::env::current_exe()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            sha256: "a".repeat(64),
            duration_us: 8_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
        composition.image_clips = (0..4)
            .map(|index| ImageClip {
                clip_id: format!("frame-clip-{index}"),
                asset_id: "frame-image".into(),
                track_id: "track-v1".into(),
                start_us: index * 2_000_000,
                duration_us: 2_000_000,
                design_frame_id: Some(format!("design-frame-{index}")),
                scene_id: Some(if index < 3 { "scene-1" } else { "scene-2" }.into()),
                auto_timing: true,
            })
            .collect();

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        assert!(editor.trim_design_clip_with_ripple("frame-clip-1", 2_500_000));
        let updated = editor.active.as_ref().unwrap();
        assert_eq!(updated.image_clips[1].duration_us, 2_500_000);
        assert_eq!(updated.image_clips[2].start_us, 4_500_000);
        assert_eq!(updated.image_clips[3].start_us, 6_500_000);
        assert!(!updated.image_clips[0].auto_timing);
        assert!(!updated.image_clips[1].auto_timing);
        assert!(!updated.image_clips[2].auto_timing);
        assert!(updated.image_clips[3].auto_timing);

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.image_clips[1].duration_us, 2_000_000);
        assert_eq!(restored.image_clips[2].start_us, 4_000_000);
        assert_eq!(restored.image_clips[3].start_us, 6_000_000);

        assert!(editor.can_redo());
        let before_noop = editor.active.clone();
        assert!(!editor.trim_design_clip_with_ripple("frame-clip-1", 2_000_000));
        assert_eq!(editor.active, before_noop);
        assert!(editor.can_redo());
        assert!(!editor.trim_design_clip_start_with_roll("frame-clip-1", 2_000_000));
        assert_eq!(editor.active, before_noop);
        assert!(editor.can_redo());

        assert!(editor.trim_design_clip_start_with_roll("frame-clip-1", 2_300_000));
        let updated = editor.active.as_ref().unwrap();
        assert_eq!(updated.image_clips[0].duration_us, 2_300_000);
        assert_eq!(updated.image_clips[1].start_us, 2_300_000);
        assert_eq!(updated.image_clips[1].duration_us, 1_700_000);
        assert!(!updated.image_clips[2].auto_timing);
        assert!(updated.image_clips[3].auto_timing);
    }

    #[test]
    fn timeline_toolbar_capabilities_match_the_full_selection_and_edit_state() {
        let mut composition = Composition::blank("timeline-toolbar", "Test");
        let second_track_id = composition.add_track().unwrap();
        composition.text_clips = vec![
            TextClip {
                clip_id: "primary".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Premier".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
            TextClip {
                clip_id: "secondary".into(),
                track_id: second_track_id.clone(),
                start_us: 4_000_000,
                duration_us: 2_000_000,
                text: "Second".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
        ];

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.playhead_us = 1_000_000;
        editor.select_clip(Some("primary".into()));
        assert!(editor.can_split_selected());
        assert!(editor.can_delete_selected());
        assert!(editor.can_toggle_link_selected());
        assert!(editor.can_toggle_voiceover_recording());
        assert!(editor.can_add_track());

        editor.toggle_clip_selection("secondary");
        assert!(!editor.can_split_selected());
        assert!(editor.can_delete_selected());

        let composition = editor.active.as_mut().unwrap();
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == second_track_id)
            .unwrap()
            .locked = true;
        editor.playhead_us = 1_000_000;
        editor.active.as_mut().unwrap().text_clips[1].start_us = 500_000;
        assert!(!editor.can_split_selected());
        assert!(editor.can_delete_selected());

        editor.active.as_mut().unwrap().tracks[1].locked = false;
        assert!(editor.can_split_selected());
        editor.proposal_preview_read_only = true;
        assert!(!editor.can_split_selected());
        assert!(!editor.can_delete_selected());
        assert!(!editor.can_add_timeline_marker());
        assert!(!editor.can_add_track());
        assert!(!editor.can_toggle_link_selected());
        assert!(!editor.can_toggle_voiceover_recording());

        let before = editor.active.clone();
        editor.toggle_link_selected();
        assert_eq!(editor.active, before);
        assert!(!editor.link_pending());
    }

    #[test]
    fn quiz_clip_is_atomic_until_it_is_unpacked() {
        let mut composition = Composition::blank("quiz-split", "Test Quiz");
        composition.set_aspect_ratio(crate::editing_studio::CompositionAspectRatio::Portrait9x16);
        composition.quiz_clips.push(QuizClip::from_draft(
            "quiz-clip".into(),
            "track-1".into(),
            0,
            crate::quiz_video::Draft::default(),
        ));
        let original = composition.clone();

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.select_clip(Some("quiz-clip".into()));
        editor.playhead_us = 4_000_000;

        assert!(!editor.can_split_selected());
        assert!(!editor.can_delete_selected_side());
        assert!(!editor.split_selected());
        assert!(editor.error.as_deref().unwrap().contains("éclate-le"));
        assert!(!editor.delete_left_of_playhead());
        assert!(!editor.delete_right_of_playhead());
        assert_eq!(editor.active.as_ref(), Some(&original));

        assert!(!editor.apply_edit(TimelineEdit::Split {
            clip_id: "quiz-clip".into(),
            at_us: 4_000_000,
        }));
        assert_eq!(editor.active.as_ref(), Some(&original));
        assert!(editor.error.as_deref().unwrap().contains("éclate-le"));
    }

    #[test]
    fn selected_clip_on_locked_track_can_be_deleted_and_undone() {
        let mut composition = Composition::blank("locked-delete-proj", "Test");
        let second_track_id = composition.add_track().unwrap();
        composition.text_clips = vec![
            TextClip {
                clip_id: "main-text".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Piste principale".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
            TextClip {
                clip_id: "locked-text".into(),
                track_id: second_track_id,
                start_us: 4_000_000,
                duration_us: 2_000_000,
                text: "Clip verrouillé".into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            },
        ];
        for track in &mut composition.tracks {
            track.locked = true;
        }

        for (clip_id, remaining_clip_id) in
            [("locked-text", "main-text"), ("main-text", "locked-text")]
        {
            let mut editor = CompositionEditorState::default();
            editor.active = Some(composition.clone());
            editor.select_clip(Some(clip_id.into()));

            assert!(editor.selected_clip_track_is_locked());
            assert!(editor.can_delete_selected());
            assert!(editor.remove_selected());
            let after_delete = editor.active.as_ref().unwrap();
            assert_eq!(after_delete.text_clips.len(), 1);
            assert_eq!(after_delete.text_clips[0].clip_id, remaining_clip_id);

            editor.undo();
            let restored = editor.active.as_ref().unwrap();
            assert_eq!(restored.text_clips.len(), 2);
            assert!(restored.tracks.iter().all(|track| track.locked));
        }
    }

    #[test]
    fn deleting_locked_non_sequence_clip_is_not_blocked_by_existing_text_overlap() {
        fn text_clip(clip_id: &str, track_id: &str, start_us: i64) -> TextClip {
            TextClip {
                clip_id: clip_id.into(),
                track_id: track_id.into(),
                start_us,
                duration_us: 2_000_000,
                text: clip_id.into(),
                font_size_px: 36.0,
                color_hex: "#FFFFFF".into(),
                alignment: TextAlignment::Center,
                x_percent: 50.0,
                y_percent: 50.0,
                bold: false,
                box_style: None,
            }
        }

        let mut composition = Composition::blank("locked-delete-overlap-proj", "Test");
        let second_track_id = composition.add_track().unwrap();
        composition.text_clips = vec![
            text_clip("overlap-a", "track-1", 0),
            text_clip("overlap-b", &second_track_id, 1_000_000),
            text_clip("selected", &second_track_id, 5_000_000),
        ];
        for track in &mut composition.tracks {
            track.locked = true;
        }

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.select_clip(Some("selected".into()));

        assert!(editor.selected_clip_track_is_locked());
        assert!(editor.can_delete_selected());
        assert!(editor.remove_selected());
        let after_delete = &editor.active.as_ref().unwrap().text_clips;
        assert_eq!(after_delete.len(), 2);
        assert!(after_delete.iter().all(|clip| clip.clip_id != "selected"));
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .tracks
                .iter()
                .all(|track| track.locked)
        );

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.text_clips.len(), 3);
        assert!(
            restored
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "selected")
        );
        assert!(restored.tracks.iter().all(|track| track.locked));
    }

    #[test]
    fn video_ab_assembly_is_one_undoable_and_redoable_composition_edit() {
        let mut composition = Composition::blank("synthetic-ab-project", "A/B test");
        composition.assets = vec![
            CompositionAsset {
                asset_id: "asset-a".into(),
                kind: crate::editing_studio::CompositionAssetKind::Video,
                name: "a.mp4".into(),
                path: std::env::current_exe()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                sha256: "a".repeat(64),
                duration_us: 12_000_000,
                width: 1280,
                height: 720,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
            CompositionAsset {
                asset_id: "asset-b".into(),
                kind: crate::editing_studio::CompositionAssetKind::Video,
                name: "b.mp4".into(),
                path: std::env::current_exe()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                sha256: "b".repeat(64),
                duration_us: 12_000_000,
                width: 1280,
                height: 720,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
        ];
        composition.video_clips = vec![
            VideoClip {
                clip_id: "video-a".into(),
                asset_id: "asset-a".into(),
                track_id: "track-1".into(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 6_000_000,
            },
            VideoClip {
                clip_id: "video-b".into(),
                asset_id: "asset-b".into(),
                track_id: "track-1".into(),
                start_us: 6_000_000,
                source_in_us: 0,
                duration_us: 6_000_000,
            },
        ];
        composition
            .sequences
            .push(crate::editing_studio::CompositionSequence {
                sequence_id: "sequence-ab".into(),
                name: "Séquence A/B".into(),
                clip_ids: vec!["video-a".into(), "video-b".into()],
            });
        composition.validate().unwrap();
        let before = composition.clone();

        // An empty editor project ID keeps this synthetic fixture in memory;
        // mark_changed() cannot open the canonical project store for it.
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        assert!(editor.assemble_video_ab("video-a", "video-b"));
        let after = editor.active.as_ref().unwrap().clone();
        assert_eq!(editor.undo.len(), 1);
        assert_eq!(editor.selected_clip_id.as_deref(), Some("video-a"));
        assert_eq!(editor.playhead_us, 0);
        assert!(editor.dirty);
        assert!(editor.can_undo());

        editor.undo();
        let undone = editor.active.as_ref().unwrap();
        let mut restored_before = undone.clone();
        restored_before.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored_before, before);
        assert_eq!(undone.video_clips, before.video_clips);
        assert_eq!(undone.sequences, before.sequences);
        assert!(undone.source_audio_muted_clip_ids.is_empty());
        assert!(!editor.can_undo());
        assert!(editor.can_redo());

        editor.redo();
        let redone = editor.active.as_ref().unwrap();
        let mut restored_after = redone.clone();
        restored_after.updated_at_ms = after.updated_at_ms;
        assert_eq!(restored_after, after);
        assert_eq!(redone.video_clips, after.video_clips);
        assert_eq!(redone.sequences, after.sequences);
        assert_eq!(
            redone.source_audio_muted_clip_ids,
            after.source_audio_muted_clip_ids
        );
        assert!(!editor.can_redo());
    }

    #[test]
    fn video_variation_batch_is_one_undoable_edit_and_rejects_locked_tracks() {
        let mut composition = Composition::blank("variation-test-project", "Variations");
        let track_id = composition.tracks[0].track_id.clone();
        composition.assets = vec![
            CompositionAsset {
                asset_id: "asset-a".into(),
                kind: crate::editing_studio::CompositionAssetKind::Video,
                name: "a.mp4".into(),
                path: "C:/fixture/a.mp4".into(),
                sha256: "a".repeat(64),
                duration_us: 2_000_000,
                width: 1280,
                height: 720,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
            CompositionAsset {
                asset_id: "asset-b".into(),
                kind: crate::editing_studio::CompositionAssetKind::Video,
                name: "b.mp4".into(),
                path: "C:/fixture/b.mp4".into(),
                sha256: "b".repeat(64),
                duration_us: 2_000_000,
                width: 1280,
                height: 720,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
            },
        ];
        composition.video_clips = vec![
            VideoClip {
                clip_id: "video-a".into(),
                asset_id: "asset-a".into(),
                track_id: track_id.clone(),
                start_us: 0,
                source_in_us: 0,
                duration_us: 1_000_000,
            },
            VideoClip {
                clip_id: "video-b".into(),
                asset_id: "asset-b".into(),
                track_id: track_id.clone(),
                start_us: 1_000_000,
                source_in_us: 0,
                duration_us: 1_000_000,
            },
        ];
        composition.validate().unwrap();

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.selected_clip_id = Some("video-b".into());
        editor
            .selected_clip_ids
            .extend(["video-a".into(), "video-b".into()]);
        let clip_ids = vec!["video-a".into(), "video-b".into()];
        assert!(editor.apply_edits(&[
            TimelineEdit::SetClipVariation {
                clip_ids: clip_ids.clone(),
                variation: crate::editing_studio::ClipVisualVariation::FlipHorizontal,
                enabled: true,
            },
            TimelineEdit::SetClipVariation {
                clip_ids: clip_ids.clone(),
                variation: crate::editing_studio::ClipVisualVariation::SubtleLook,
                enabled: true,
            },
            TimelineEdit::SetClipVariation {
                clip_ids: clip_ids.clone(),
                variation: crate::editing_studio::ClipVisualVariation::MuteSourceAudio,
                enabled: true,
            },
        ]));
        assert_eq!(editor.undo.len(), 1);
        assert_eq!(editor.selected_clip_id.as_deref(), Some("video-b"));
        assert_eq!(editor.selected_clip_ids.len(), 2);
        assert!(editor.selected_clip_ids.contains("video-a"));
        assert!(editor.selected_clip_ids.contains("video-b"));
        let after = editor.active.as_ref().unwrap().clone();
        assert!(after.clip_visual_variations("video-a").flip_horizontal);
        assert!(after.clip_visual_variations("video-b").subtle_look);
        assert!(after.source_audio_is_muted("video-a"));
        assert!(after.source_audio_is_muted("video-b"));

        editor.undo();
        let undone = editor.active.as_ref().unwrap();
        assert_eq!(
            undone.clip_visual_variations("video-a"),
            crate::editing_studio::ClipVisualVariations::default()
        );
        assert!(!undone.source_audio_is_muted("video-a"));
        assert!(editor.can_redo());
        editor.redo();
        let redone = editor.active.as_ref().unwrap();
        assert_eq!(redone.clip_visual_variations, after.clip_visual_variations);
        assert_eq!(
            redone.source_audio_muted_clip_ids,
            after.source_audio_muted_clip_ids
        );

        editor.active.as_mut().unwrap().tracks[0].locked = true;
        let locked_before = editor.active.as_ref().unwrap().clone();
        assert!(!editor.apply_edits(&[TimelineEdit::SetClipVariation {
            clip_ids,
            variation: crate::editing_studio::ClipVisualVariation::ReframeCrop,
            enabled: true,
        }]));
        assert_eq!(editor.active.as_ref().unwrap(), &locked_before);
    }

    #[test]
    fn proposal_preview_locks_edits_and_project_switching() {
        let composition = Composition::blank("project-one", "Preview");
        let composition_id = composition.composition_id.clone();
        let mut editor = CompositionEditorState::default();
        editor.set_active(composition.clone(), false);
        editor.undo.push(composition.clone());
        editor.proposal_preview_read_only = true;

        let edit = TimelineEdit::AddTrack {
            track_id: "blocked-track".into(),
            name: "Modifiée pendant le preview".into(),
        };
        assert!(!editor.apply_edits(&[edit]));
        assert_eq!(editor.active.as_ref().unwrap(), &composition);
        assert!(!editor.dirty);
        assert!(!editor.can_undo());
        assert!(editor.prepare_project_change().is_err());
        assert!(!editor.select_composition(&composition_id));
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("preview"))
        );
    }

    #[test]
    fn invalidating_preview_manifest_refreshes_the_player_without_marking_dirty() {
        let composition = Composition::blank("project", "Aperçu temporaire");
        let mut editor = CompositionEditorState::default();
        editor.set_active(composition.clone(), false);
        let revision_before = editor.edit_revision();

        editor.invalidate_preview_manifest();

        assert_eq!(editor.edit_revision(), revision_before.wrapping_add(1));
        assert_eq!(editor.active.as_ref(), Some(&composition));
        assert!(!editor.dirty);
        assert!(!editor.saving);
    }

    #[test]
    fn empty_tracks_survive_activation_and_reload_for_explicit_management() {
        let mut composition = Composition::blank("project", "Timeline");
        let empty_track_id = composition.add_track().unwrap();
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == empty_track_id)
            .unwrap()
            .name = "Générique".into();

        let mut editor = CompositionEditorState::default();
        editor.set_active(composition.clone(), false);
        assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 2);
        assert_eq!(editor.active.as_ref().unwrap().tracks[1].name, "Générique");

        editor.set_active_after_load(Some(composition));

        assert_eq!(editor.active.as_ref().unwrap().tracks.len(), 2);
        assert_eq!(editor.active.as_ref().unwrap().tracks[1].name, "Générique");
        assert!(!editor.dirty);
    }

    #[test]
    fn link_tool_pairs_selected_clips_and_undo_restores_the_group() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.assets.push(CompositionAsset {
            asset_id: "audio-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "voice.wav".into(),
            path: "C:/fixture/voice.wav".into(),
            sha256: "a".repeat(64),
            duration_us: 1_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 0,
            waveform_path: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "voice".into(),
            asset_id: "audio-asset".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 1_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.selected_clip_id = Some("title".into());

        editor.toggle_link_selected();
        assert!(editor.link_pending());
        editor.select_timeline_clip("voice");
        assert!(!editor.link_pending());
        assert!(editor.selected_clip_is_linked());
        assert_eq!(
            editor
                .active
                .as_ref()
                .unwrap()
                .linked_clip_group("voice")
                .unwrap()
                .len(),
            2
        );

        editor.undo();
        assert!(!editor.selected_clip_is_linked());
        editor.redo();
        assert!(editor.selected_clip_is_linked());
        editor.toggle_link_selected();
        assert!(!editor.selected_clip_is_linked());
    }

    #[test]
    fn selection_tool_cancels_an_unfinished_link_pairing() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.selected_clip_id = Some("title".into());
        editor.toggle_link_selected();
        assert!(editor.link_pending());

        editor.cancel_pending_link();

        assert!(!editor.link_pending());
        assert_eq!(
            editor.notice.as_deref(),
            Some("Liaison de clips en attente annulée.")
        );
    }

    #[test]
    fn cancelling_no_pending_link_does_not_show_an_edit_selection_notice() {
        let mut editor = CompositionEditorState::default();

        editor.cancel_pending_link();

        assert!(editor.notice.is_none());
    }

    #[test]
    fn dropping_video_on_another_track_preserves_cross_track_overlap() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        let second_track_id = composition.add_track().unwrap();
        let video_asset = |asset_id: &str| CompositionAsset {
            asset_id: asset_id.into(),
            kind: CompositionAssetKind::Video,
            name: format!("{asset_id}.mp4"),
            path: format!("C:/fixture/{asset_id}.mp4"),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        composition.assets.push(video_asset("existing"));
        composition.assets.push(video_asset("incoming"));
        composition.video_clips.push(VideoClip {
            clip_id: "existing-clip".into(),
            asset_id: "existing".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 5_000_000,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        assert!(editor.drop_asset_on_track("incoming", &second_track_id, 0));

        let composition = editor.active.as_ref().unwrap();
        let incoming = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id != "existing-clip")
            .unwrap();
        assert_eq!(incoming.track_id, second_track_id);
        assert_eq!(incoming.start_us, 0);
        assert!(composition.validate().is_ok());
    }

    #[test]
    fn dropping_asset_on_new_track_preserves_other_empty_tracks_and_undo_restores_state() {
        let mut composition = Composition::blank("project", "Timeline vide");
        composition.add_track().unwrap();
        composition.add_track().unwrap();
        let original_track_ids = composition
            .tracks
            .iter()
            .map(|track| track.track_id.clone())
            .collect::<Vec<_>>();
        composition.assets.push(CompositionAsset {
            asset_id: "incoming".into(),
            kind: CompositionAssetKind::Video,
            name: "incoming.mp4".into(),
            path: "C:/fixture/incoming.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        assert!(editor.drop_asset_on_new_track("incoming", 1_000_000));

        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.tracks.len(), original_track_ids.len() + 1);
        let inserted_clip = composition.video_clips.first().unwrap();
        assert!(
            composition
                .tracks
                .iter()
                .any(|track| track.track_id == inserted_clip.track_id)
        );
        assert!(original_track_ids.iter().all(|track_id| {
            composition
                .tracks
                .iter()
                .any(|track| &track.track_id == track_id)
        }));
        assert!(composition.validate().is_ok());

        editor.undo();

        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.tracks.len(), original_track_ids.len());
        assert_eq!(
            restored
                .tracks
                .iter()
                .map(|track| track.track_id.clone())
                .collect::<Vec<_>>(),
            original_track_ids
        );
        assert!(restored.video_clips.is_empty());
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn timeline_external_refresh_preserves_selection_and_playhead() {
        let mut editor = CompositionEditorState::default();
        let mut original = Composition::blank("project", "Before");
        original.revision = 1;
        original.text_clips.push(TextClip {
            clip_id: "text".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 5_000_000,
            text: "Before".into(),
            font_size_px: 32.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        editor.project_id = "project".into();
        editor.set_active_after_load(Some(original.clone()));
        editor.selected_clip_id = Some("text".into());
        let selected_track = original.tracks.first().unwrap().track_id.clone();
        editor.selected_track_id = Some(selected_track.clone());
        editor.work_area = Some(WorkAreaRange {
            in_us: Some(1_000_000),
            out_us: Some(4_000_000),
            track_ids: Some(vec![selected_track.clone()]),
        });
        editor.playhead_us = 2_000_000;
        let mut updated = original;
        updated.revision = 2;
        updated.name = "From agent".into();
        let (tx, rx) = mpsc::channel();
        tx.send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Ok(vec![updated]),
        })
        .unwrap();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));
        editor.poll_external_compositions(&egui::Context::default());
        assert_eq!(editor.active.as_ref().unwrap().revision, 2);
        assert_eq!(editor.playhead_us, 2_000_000);
        assert_eq!(editor.selected_clip_id.as_deref(), Some("text"));
        assert_eq!(
            editor.selected_track_id.as_deref(),
            Some(selected_track.as_str())
        );
        assert_eq!(
            editor.work_area,
            Some(WorkAreaRange {
                in_us: Some(1_000_000),
                out_us: Some(4_000_000),
                track_ids: Some(vec![selected_track]),
            })
        );
    }

    #[test]
    fn timeline_external_refresh_reports_failure_without_replacing_composition() {
        let mut editor = CompositionEditorState::default();
        let original = Composition::blank("project", "Current");
        editor.project_id = "project".into();
        editor.set_active_after_load(Some(original.clone()));
        let (tx, rx) = mpsc::channel();
        tx.send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Err("sqlite unavailable".into()),
        })
        .unwrap();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

        editor.poll_external_compositions(&egui::Context::default());

        assert_eq!(editor.active.as_ref().unwrap().name, "Current");
        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("sqlite unavailable")
        );
        assert!(
            editor
                .error
                .as_deref()
                .unwrap()
                .contains("sqlite unavailable")
        );
        assert!(editor.sync_rx.is_none());
    }

    #[test]
    fn timeline_external_refresh_preserves_existing_error_when_reporting_failure() {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project".into();
        editor.error = Some("Une erreur prioritaire existe déjà.".into());
        let (tx, rx) = mpsc::channel();
        tx.send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Err("sqlite unavailable".into()),
        })
        .unwrap();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

        editor.poll_external_compositions(&egui::Context::default());

        assert_eq!(
            editor.error.as_deref(),
            Some("Une erreur prioritaire existe déjà.")
        );
        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("sqlite unavailable")
        );
    }

    #[test]
    fn timeline_external_refresh_reports_disconnected_worker() {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project".into();
        let (_tx, rx) = mpsc::channel::<CompositionLoadMessage>();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));
        drop(_tx);

        editor.poll_external_compositions(&egui::Context::default());

        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("worker s’est interrompu")
        );
        assert!(editor.sync_rx.is_none());
    }

    #[test]
    fn timeline_external_refresh_ignores_disconnected_stale_worker() {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "current-project".into();
        editor.notice = Some("Notice du projet actif".into());
        let (tx, rx) = mpsc::channel::<CompositionLoadMessage>();
        editor.sync_rx = Some(("previous-project".into(), editor.edit_revision, rx));
        drop(tx);

        editor.poll_external_compositions(&egui::Context::default());

        assert_eq!(editor.notice.as_deref(), Some("Notice du projet actif"));
        assert!(editor.error.is_none());
        assert!(editor.sync_rx.is_none());
    }

    #[test]
    fn timeline_external_refresh_clears_its_error_after_success() {
        let mut editor = CompositionEditorState::default();
        let composition = Composition::blank("project", "Current");
        editor.project_id = "project".into();
        editor.set_active_after_load(Some(composition.clone()));
        let sync_error = format!("{EXTERNAL_SYNC_ERROR_PREFIX} sqlite unavailable");
        editor.error = Some(sync_error.clone());
        editor.notice = Some(sync_error);
        let (tx, rx) = mpsc::channel();
        tx.send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Ok(vec![composition]),
        })
        .unwrap();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

        editor.poll_external_compositions(&egui::Context::default());

        assert!(editor.error.is_none());
        assert!(editor.notice.is_none());
    }

    #[test]
    fn timeline_external_refresh_clears_active_composition_removed_remotely() {
        let mut editor = CompositionEditorState::default();
        let composition = Composition::blank("project", "Removed remotely");
        editor.project_id = "project".into();
        editor.compositions = vec![composition.clone()];
        editor.set_active_after_load(Some(composition));
        let (tx, rx) = mpsc::channel();
        tx.send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Ok(Vec::new()),
        })
        .unwrap();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));

        editor.poll_external_compositions(&egui::Context::default());

        assert!(editor.active.is_none());
        assert!(editor.compositions.is_empty());
        assert!(
            editor
                .notice
                .as_deref()
                .unwrap()
                .contains("supprimé depuis une autre session")
        );
    }

    #[test]
    fn timeline_external_refresh_does_not_overwrite_unsaved_local_edits() {
        let mut editor = CompositionEditorState::default();
        let original = Composition::blank("project", "Local edit");
        editor.project_id = "project".into();
        editor.set_active_after_load(Some(original.clone()));
        editor.dirty = true;
        let mut remote = original;
        remote.name = "External".into();
        remote.revision = 2;
        let (tx, rx) = mpsc::channel();
        tx.send(CompositionLoadMessage {
            project_id: "project".into(),
            result: Ok(vec![remote]),
        })
        .unwrap();
        editor.sync_rx = Some(("project".into(), editor.edit_revision, rx));
        editor.poll_external_compositions(&egui::Context::default());
        assert_eq!(editor.active.as_ref().unwrap().name, "Local edit");
        assert!(editor.dirty);
    }

    #[test]
    fn rapid_inspector_edits_are_one_undo_step() {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(Composition::blank("project", "Before"));

        editor.snapshot_undo_coalesced("text:test");
        editor.active.as_mut().unwrap().name = "During drag 1".into();
        editor.snapshot_undo_coalesced("text:test");
        editor.active.as_mut().unwrap().name = "During drag 2".into();
        editor.snapshot_undo_coalesced("text:test");
        editor.active.as_mut().unwrap().name = "After drag".into();

        editor.undo();

        assert_eq!(
            editor.active.as_ref().map(|item| item.name.as_str()),
            Some("Before")
        );
        assert!(editor.can_redo());
        editor.redo();
        assert_eq!(
            editor.active.as_ref().map(|item| item.name.as_str()),
            Some("After drag")
        );
    }

    #[test]
    fn text_audio_content_is_restored_by_composition_undo_and_redo() {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(Composition::blank("project", "Texte"));
        editor.snapshot_undo_coalesced("text-audio-passage");
        let active = editor.active.as_mut().unwrap();
        active.text_audio.script = "Écoutez… ça change !".into();
        active
            .text_audio
            .passages
            .push(crate::editing_studio::TextPassage {
                passage_id: "passage-1".into(),
                text: "ça change !".into(),
                script_start_char: Some(9),
                script_end_char: Some(20),
                start_us: 1_000_000,
                end_us: 2_000_000,
                timing_source: crate::editing_studio::TimingSource::Estimated,
                intent: "Révéler le changement".into(),
                accents: vec![],
                placement_notes: "Haut gauche".into(),
                review_state: crate::editing_studio::PassageReviewState::InProgress,
                linked_clip_ids: vec!["title-1".into()],
                source_clip_ids: Vec::new(),
                tokens: vec![],
                source_outdated: false,
                timeline_outdated: false,
                timeline_changed_clip_ids: vec![],
            });

        editor.undo();
        assert!(editor.active.as_ref().unwrap().text_audio.script.is_empty());
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .text_audio
                .passages
                .is_empty()
        );
        assert!(editor.can_redo());

        editor.redo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.text_audio.script, "Écoutez… ça change !");
        assert_eq!(restored.text_audio.passages[0].passage_id, "passage-1");
        assert_eq!(
            restored.text_audio.passages[0].review_state.label(),
            "En travail"
        );
    }

    #[test]
    fn undo_and_redo_keep_the_latest_persisted_revision() {
        let mut editor = CompositionEditorState::default();
        let mut previous = Composition::blank("project", "Before");
        previous.revision = 4;
        editor.undo.push(previous.clone());
        let mut current = previous;
        current.revision = 5;
        current.name = "Edited".into();
        editor.active = Some(current);

        editor.undo();

        let after_undo = editor.active.as_ref().unwrap();
        assert_eq!(after_undo.name, "Before");
        assert_eq!(after_undo.revision, 5);

        editor.redo();

        let after_redo = editor.active.as_ref().unwrap();
        assert_eq!(after_redo.name, "Edited");
        assert_eq!(after_redo.revision, 5);
    }

    #[test]
    fn undo_clears_a_clip_selection_removed_by_history() {
        let mut editor = CompositionEditorState::default();
        let before = Composition::blank("project", "Montage");
        let mut edited = before.clone();
        edited.text_clips.push(TextClip {
            clip_id: "new-clip".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: crate::editing_studio::TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        editor.undo.push(before);
        editor.active = Some(edited);
        editor.selected_clip_id = Some("new-clip".into());

        editor.undo();

        assert!(editor.selected_clip_id.is_none());
    }

    #[test]
    fn an_open_file_dialog_or_media_import_blocks_rendering() {
        let mut editor = CompositionEditorState::default();
        assert!(!editor.media_import_pending());

        let (_sender, receiver) = mpsc::channel();
        editor.file_dialog_rx = Some(receiver);
        assert!(editor.media_import_pending());
        editor.file_dialog_rx = None;

        let (_sender, receiver) = mpsc::channel();
        editor.import_rx = Some(receiver);
        assert!(editor.media_import_pending());
    }

    fn gemini_voiceover_editor_fixture() -> (CompositionEditorState, String) {
        let mut composition = Composition::blank("gemini-project", "Voix générée");
        composition.tracks[0].name = "Voix".into();
        let composition_id = composition.composition_id.clone();
        let mut editor = CompositionEditorState::default();
        editor.project_id = composition.project_id.clone();
        editor.active = Some(composition);
        (editor, composition_id)
    }

    #[test]
    fn generated_gemini_voiceover_rejects_replaced_wav_before_commit() {
        let (mut editor, composition_id) = gemini_voiceover_editor_fixture();
        let before = editor.active.clone();
        let path =
            std::env::temp_dir().join(format!("track-gemini-import-{}.wav", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"synthetic audio").unwrap();
        let asset = CompositionAsset {
            asset_id: "changed-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "changed.wav".into(),
            path: path.to_string_lossy().into_owned(),
            sha256: "b".repeat(64),
            duration_us: 1_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };
        let (sender, receiver) = mpsc::channel();
        editor.import_rx = Some(receiver);
        editor.gemini_import_expected_sha256 = Some("a".repeat(64));
        assert!(
            sender
                .send(AssetImportMessage {
                    project_id: "gemini-project".into(),
                    composition_id,
                    intent: ImportIntent::Audio(AudioClipKind::Voiceover),
                    insert_on_timeline: true,
                    expected_source_sha256: None,
                    insert_start_us: Some(0),
                    target_track_id: None,
                    source_cleanup_path: None,
                    replacement_source: None,
                    replacement_source_check: None,
                    imported_asset_fingerprint: None,
                    voiceover_generation: None,
                    replace_candidate_clip_id: None,
                    voiceover_track_to_create: None,
                    replace_clip_id: None,
                    result: Ok(asset),
                })
                .is_ok()
        );
        editor.poll_asset_import(&egui::Context::default());
        assert_eq!(editor.active, before);
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("diffère"))
        );
        let cleanup_deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while path.exists() && std::time::Instant::now() < cleanup_deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!path.exists());
    }

    #[test]
    fn generated_gemini_voiceover_rejects_changed_project_or_composition() {
        let (mut changed_project, composition_id) = gemini_voiceover_editor_fixture();
        changed_project.project_id = "another-project".into();
        let error = changed_project
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("projet attendu"));
        assert!(changed_project.import_rx.is_none());

        let (mut changed_composition_project, composition_id) = gemini_voiceover_editor_fixture();
        changed_composition_project
            .active
            .as_mut()
            .unwrap()
            .project_id = "another-project".into();
        let error = changed_composition_project
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("projet ou la composition a changé"));
        assert!(changed_composition_project.import_rx.is_none());

        let (mut changed_composition, _) = gemini_voiceover_editor_fixture();
        let error = changed_composition
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                "composition-from-an-older-request",
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("composition a changé"));
        assert!(changed_composition.import_rx.is_none());
    }

    #[test]
    fn generated_gemini_voiceover_requires_one_unlocked_voice_track() {
        let (mut missing_track, composition_id) = gemini_voiceover_editor_fixture();
        missing_track.active.as_mut().unwrap().tracks[0].name = "Piste principale".into();
        let error = missing_track
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("aucune piste Voix"));
        assert!(missing_track.import_rx.is_none());

        let (mut ambiguous_tracks, composition_id) = gemini_voiceover_editor_fixture();
        let composition = ambiguous_tracks.active.as_mut().unwrap();
        let second_track_id = composition.add_track().unwrap();
        composition
            .tracks
            .iter_mut()
            .find(|track| track.track_id == second_track_id)
            .unwrap()
            .name = "Voiceover".into();
        let error = ambiguous_tracks
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("Plusieurs pistes Voix"));
        assert!(ambiguous_tracks.import_rx.is_none());

        let (mut locked_track, composition_id) = gemini_voiceover_editor_fixture();
        locked_track.active.as_mut().unwrap().tracks[0].locked = true;
        let error = locked_track
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("piste Voix est verrouillée"));
        assert!(locked_track.import_rx.is_none());
    }

    #[test]
    fn generated_gemini_voiceover_rejects_busy_editor_states() {
        let (mut loading, composition_id) = gemini_voiceover_editor_fixture();
        loading.loading = true;
        let error = loading
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("Attends la fin"));
        assert!(loading.import_rx.is_none());

        let (mut saving, composition_id) = gemini_voiceover_editor_fixture();
        saving.saving = true;
        let error = saving
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("Attends la fin"));
        assert!(saving.import_rx.is_none());

        let (mut importing, composition_id) = gemini_voiceover_editor_fixture();
        let (_sender, receiver) = mpsc::channel::<AssetImportMessage>();
        importing.import_rx = Some(receiver);
        let error = importing
            .import_generated_gemini_voiceover(
                std::path::PathBuf::from("generated.wav"),
                "gemini-project",
                &composition_id,
                &egui::Context::default(),
            )
            .unwrap_err();
        assert!(error.contains("Attends la fin"));
        assert!(importing.import_rx.is_some());
    }

    #[test]
    fn failed_composition_load_is_visible_and_does_not_mark_the_project_loaded() {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project".into();
        editor.loading = true;
        let (sender, receiver) = mpsc::channel();
        editor.load_rx = Some(receiver);
        assert!(
            sender
                .send(CompositionLoadMessage {
                    project_id: "project".into(),
                    result: Err("temporary database error".into()),
                })
                .is_ok()
        );

        editor.poll_workers(&egui::Context::default());

        assert!(editor.load_failed);
        assert!(!editor.loading);
        assert!(editor.loaded_project_id.is_empty());
        assert!(
            editor
                .error
                .as_deref()
                .is_some_and(|error| error.contains("temporary database error"))
        );
    }

    #[test]
    fn trimming_audio_start_cannot_move_before_source_zero() {
        let mut clip = AudioClip {
            clip_id: "audio".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 2_000_000,
            source_in_us: 500_000,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        };
        let (start_us, source_in_us, duration_us) =
            (clip.start_us, clip.source_in_us, clip.duration_us);

        apply_timeline_change(
            &mut clip,
            start_us,
            source_in_us,
            duration_us,
            TimelineDragMode::TrimStart,
            -1_000_000,
            Some(5_000_000),
            33_334,
        );

        assert_eq!(clip.start_us, 1_500_000);
        assert_eq!(clip.source_in_us, 0);
        assert_eq!(clip.duration_us, 2_500_000);
    }

    #[test]
    fn trimming_audio_end_cannot_exceed_source_duration() {
        let mut clip = AudioClip {
            clip_id: "audio".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 2_000_000,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        };
        let (start_us, source_in_us, duration_us) =
            (clip.start_us, clip.source_in_us, clip.duration_us);

        apply_timeline_change(
            &mut clip,
            start_us,
            source_in_us,
            duration_us,
            TimelineDragMode::TrimEnd,
            5_000_000,
            Some(5_000_000),
            33_334,
        );

        assert_eq!(clip.duration_us, 3_000_000);
    }

    #[test]
    fn moving_video_clip_snaps_to_the_nearest_non_overlapping_slot() {
        let original = VideoClip {
            clip_id: "video".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 4_000_000,
        };
        let other = VideoClip {
            clip_id: "other".into(),
            asset_id: "asset-b".into(),
            track_id: "track-1".into(),
            start_us: 6_000_000,
            source_in_us: 0,
            duration_us: 3_000_000,
        };
        let mut moved = original.clone();

        assert!(apply_video_timeline_change(
            &mut moved,
            &original,
            &[other],
            TimelineDragMode::Move,
            4_000_000,
            Some(4_000_000),
            33_334,
        ));

        assert_eq!(moved.start_us, 2_000_000);
        assert!(moved.start_us + moved.duration_us <= 6_000_000);
    }

    #[test]
    fn moving_video_clip_to_another_track_uses_that_tracks_free_slots() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        let target_track_id = composition.add_track().unwrap();
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "target-obstacle".into(),
            asset_id: "asset-b".into(),
            track_id: target_track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(0, Some(&target_track_id));

        let composition = editor.active.as_ref().unwrap();
        let moving = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap();
        assert_eq!(moving.track_id, target_track_id);
        assert_eq!(moving.start_us, 2_000_000);
    }

    #[test]
    fn dragging_last_clip_off_track_keeps_empty_track_and_undo_restores_clip() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        let target_track_id = composition.add_track().unwrap();
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "target-obstacle".into(),
            asset_id: "asset-b".into(),
            track_id: target_track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(0, Some(&target_track_id));
        editor.finish_timeline_drag();

        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.tracks.len(), 2);
        assert!(
            composition
                .tracks
                .iter()
                .any(|track| track.track_id == "track-1")
        );
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "moving")
                .unwrap()
                .track_id,
            target_track_id
        );

        editor.undo();

        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.tracks.len(), 2);
        assert!(
            composition
                .tracks
                .iter()
                .any(|track| track.track_id == "track-1")
        );
        assert_eq!(
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "moving")
                .unwrap()
                .track_id,
            "track-1"
        );
    }

    #[test]
    fn creating_a_track_from_a_timeline_drag_is_one_undoable_move() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.text_clips.push(TextClip {
            clip_id: "linked-title".into(),
            track_id: "track-1".into(),
            start_us: 200_000,
            duration_us: 500_000,
            text: "Titre lié".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.link_clips("moving", "linked-title").unwrap();
        let before = composition.clone();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        assert!(editor.finish_timeline_drag_on_new_track(1_000_000, false, 0, 0));

        let moved = editor.active.as_ref().unwrap();
        assert_eq!(moved.tracks.len(), before.tracks.len() + 1);
        let new_track_id = moved.tracks.last().unwrap().track_id.clone();
        let moving = moved
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap();
        let linked_title = moved
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "linked-title")
            .unwrap();
        assert_eq!(moving.track_id, new_track_id);
        assert_eq!(moving.start_us, 1_000_000);
        assert_eq!(linked_title.track_id, "track-1");
        assert_eq!(linked_title.start_us, 1_200_000);
        assert!(editor.can_undo());

        editor.undo();
        let restored = editor.active.as_ref().unwrap();
        assert_eq!(restored.tracks, before.tracks);
        assert_eq!(
            restored.clip_timing_on_track("moving"),
            before.clip_timing_on_track("moving")
        );
        assert_eq!(
            restored.clip_timing_on_track("linked-title"),
            before.clip_timing_on_track("linked-title")
        );
        editor.redo();
        let redone = editor.active.as_ref().unwrap();
        assert_eq!(redone.tracks.len(), before.tracks.len() + 1);
        assert_eq!(
            redone.clip_timing_on_track("moving").unwrap().2,
            new_track_id.as_str()
        );
    }

    #[test]
    fn trim_gesture_cannot_create_a_track() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let before = composition.clone();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::TrimStart);

        assert!(!editor.timeline_drag_can_create_track());
        assert!(!editor.finish_timeline_drag_on_new_track(500_000, false, 0, 0));
        assert_eq!(editor.active.as_ref().unwrap(), &before);
        editor.cancel_timeline_drag();
        assert_eq!(editor.active.as_ref().unwrap(), &before);
    }

    #[test]
    fn timeline_drop_does_not_exceed_the_track_limit() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        while composition.tracks.len() < crate::editing_studio::MAX_COMPOSITION_TRACKS {
            assert!(composition.add_track().is_some());
        }
        let before = composition.clone();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        assert!(!editor.finish_timeline_drag_on_new_track(1_000_000, false, 0, 0));

        assert_eq!(editor.active.as_ref().unwrap(), &before);
        assert!(!editor.timeline_drag_active());
        assert!(editor.error.as_deref().is_some_and(|error| {
            error.contains(&crate::editing_studio::MAX_COMPOSITION_TRACKS.to_string())
        }));
        assert!(!editor.can_undo());
    }

    #[test]
    fn moving_video_to_a_full_track_keeps_its_original_track_and_position() {
        use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

        let mut composition = Composition::blank("project", "Timeline mixte");
        let target_track_id = composition.add_track().unwrap();
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "target-obstacle".into(),
            asset_id: "asset-b".into(),
            track_id: target_track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: MAX_COMPOSITION_DURATION_US,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(4_000_000, Some(&target_track_id));

        let composition = editor.active.as_ref().unwrap();
        let moving = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap();
        assert_eq!(moving.track_id, "track-1");
        assert_eq!(moving.start_us, 1_000_000);
    }

    #[test]
    fn stale_target_track_uses_source_track_collision_checks() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "obstacle".into(),
            asset_id: "asset-b".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(3_000_000, Some("deleted-track"));

        let composition = editor.active.as_ref().unwrap();
        let moving = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap();
        let obstacle = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "obstacle")
            .unwrap();
        assert_eq!(moving.track_id, "track-1");
        assert_eq!(moving.start_us, 1_000_000);
        assert!(moving.start_us + moving.duration_us <= obstacle.start_us);
    }

    #[test]
    fn moving_linked_video_to_a_full_track_keeps_the_group_unchanged() {
        use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

        let mut composition = Composition::blank("project", "Timeline mixte");
        let target_track_id = composition.add_track().unwrap();
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "target-obstacle".into(),
            asset_id: "asset-b".into(),
            track_id: target_track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: MAX_COMPOSITION_DURATION_US,
        });
        composition.text_clips.push(TextClip {
            clip_id: "linked-title".into(),
            track_id: "track-1".into(),
            start_us: 5_000_000,
            duration_us: 1_000_000,
            text: "Titre lié".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.link_clips("moving", "linked-title").unwrap();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(4_000_000, Some(&target_track_id));

        let composition = editor.active.as_ref().unwrap();
        let moving = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap();
        let title = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "linked-title")
            .unwrap();
        assert_eq!(moving.track_id, "track-1");
        assert_eq!(moving.start_us, 1_000_000);
        assert_eq!(title.start_us, 5_000_000);
    }

    #[test]
    fn moving_linked_video_onto_an_overlapping_linked_video_is_rejected() {
        let mut composition = Composition::blank("project", "Timeline mixte");
        let target_track_id = composition.add_track().unwrap();
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "asset-a".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "target-linked".into(),
            asset_id: "asset-b".into(),
            track_id: target_track_id.clone(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.link_clips("moving", "target-linked").unwrap();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(0, Some(&target_track_id));

        let composition = editor.active.as_ref().unwrap();
        let moving = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "moving")
            .unwrap();
        let linked = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "target-linked")
            .unwrap();
        assert_eq!(moving.track_id, "track-1");
        assert_eq!(moving.start_us, 0);
        assert_eq!(linked.track_id, target_track_id);
        assert_eq!(linked.start_us, 1_000_000);
    }

    #[test]
    fn audio_trims_keep_at_least_one_frame_of_the_clip() {
        let mut clip = AudioClip {
            clip_id: "audio".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        };

        apply_timeline_change(
            &mut clip,
            0,
            0,
            2_000_000,
            TimelineDragMode::TrimEnd,
            -1_999_999,
            Some(5_000_000),
            33_334,
        );

        assert_eq!(clip.duration_us, 33_334);
    }

    #[test]
    fn video_trims_keep_at_least_one_frame_of_the_clip() {
        let original = VideoClip {
            clip_id: "video".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            start_us: 1_000_000,
            source_in_us: 0,
            duration_us: 2_000_000,
        };
        let mut trimmed = original.clone();

        assert!(apply_video_timeline_change(
            &mut trimmed,
            &original,
            &[],
            TimelineDragMode::TrimStart,
            1_999_999,
            Some(5_000_000),
            33_334,
        ));

        assert_eq!(trimmed.duration_us, 33_334);
        assert_eq!(trimmed.start_us, 2_966_666);
    }

    #[test]
    fn imported_video_is_placed_after_an_overlapping_clip() {
        let existing = VideoClip {
            clip_id: "video".into(),
            asset_id: "asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 5_000_000,
        };

        assert_eq!(
            video_insert_start(&[existing], 2_000_000, 2_000_000),
            Some(5_000_000)
        );
    }

    #[test]
    fn narrative_sequence_blocks_only_its_own_clip_ranges_and_track() {
        let mut composition = Composition::blank("project", "Timeline");
        let other_track_id = composition.add_track().unwrap();
        let empty_track_id = composition.add_track().unwrap();
        composition.text_clips.push(TextClip {
            clip_id: "sequence-title".into(),
            track_id: "track-1".into(),
            start_us: 10_000_000,
            duration_us: 10_000_000,
            text: "Séquence".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
            .sequences
            .push(crate::editing_studio::CompositionSequence {
                sequence_id: "narrative".into(),
                name: "Narration".into(),
                clip_ids: vec!["sequence-title".into()],
            });
        composition.video_clips.push(VideoClip {
            clip_id: "other-track-video".into(),
            asset_id: "unused-fixture-asset".into(),
            track_id: other_track_id.clone(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 100_000_000,
        });

        assert_eq!(
            nearest_track_insert_start(&composition, "track-1", 0, 10_000_000, true),
            Some(0),
            "the empty interval before the sequence remains usable even when another track has video"
        );
        assert_eq!(
            nearest_track_insert_start(&composition, "track-1", 10_000_000, 5_000_000, false),
            Some(5_000_000),
            "a new clip is moved to the nearest free interval around a sequence member"
        );
        assert_eq!(
            nearest_track_insert_start(&composition, &empty_track_id, 0, 5_000_000, false),
            Some(0),
            "a sequence on one track does not reserve the same time on a different track"
        );
        assert_eq!(
            nearest_track_insert_start(&composition, &other_track_id, 0, 5_000_000, true),
            Some(100_000_000),
            "video placement still avoids overlapping video on its own destination track"
        );
    }

    #[test]
    fn timeline_drag_rejection_tracks_narrative_sequence_collisions() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.text_clips.push(TextClip {
            clip_id: "sequence-title".into(),
            track_id: "track-1".into(),
            start_us: 10_000_000,
            duration_us: 10_000_000,
            text: "Séquence".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
            .sequences
            .push(crate::editing_studio::CompositionSequence {
                sequence_id: "narrative".into(),
                name: "Narration".into(),
                clip_ids: vec!["sequence-title".into()],
            });
        composition.video_clips.push(VideoClip {
            clip_id: "moving".into(),
            asset_id: "unused-fixture-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 5_000_000,
        });

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("moving", TimelineDragMode::Move);

        editor.update_timeline_drag(10_000_000, None);

        assert!(editor.timeline_drag_rejected());
        assert_eq!(
            editor
                .active
                .as_ref()
                .unwrap()
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == "moving")
                .unwrap()
                .start_us,
            0
        );

        editor.update_timeline_drag(0, None);
        assert!(!editor.timeline_drag_rejected());
    }

    #[test]
    fn media_and_text_insertions_can_reuse_gaps_beside_a_narrative_sequence() {
        let fixture_asset =
            |asset_id: &str, duration_us: i64, kind: CompositionAssetKind| -> CompositionAsset {
                CompositionAsset {
                    asset_id: asset_id.into(),
                    kind,
                    name: format!("{asset_id}.mp4"),
                    path: std::env::current_exe()
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    sha256: "a".repeat(64),
                    duration_us,
                    width: 1280,
                    height: 720,
                    fps_num: 30,
                    fps_den: 1,
                    waveform_path: None,
                }
            };
        let sequence_asset =
            fixture_asset("sequence-asset", 30_000_000, CompositionAssetKind::Video);
        let free_asset = fixture_asset("free-asset", 10_000_000, CompositionAssetKind::Video);
        let mut composition = Composition::blank("project", "Sequence gap");
        composition.assets.push(sequence_asset);
        composition.video_clips.push(VideoClip {
            clip_id: "sequence-video".into(),
            asset_id: "sequence-asset".into(),
            track_id: "track-1".into(),
            start_us: 10_000_000,
            source_in_us: 0,
            duration_us: 10_000_000,
        });
        composition
            .sequences
            .push(crate::editing_studio::CompositionSequence {
                sequence_id: "narrative".into(),
                name: "Narration".into(),
                clip_ids: vec!["sequence-video".into()],
            });
        composition.validate().unwrap();

        let (imported, imported_clip_id, imported_start_us, shifted) =
            build_imported_asset_composition(
                &composition,
                &free_asset,
                ImportIntent::Video,
                "track-1",
                0,
            )
            .unwrap();
        assert_eq!(imported_start_us, 0);
        assert!(!shifted);
        assert_eq!(
            imported
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == imported_clip_id)
                .unwrap()
                .start_us,
            0
        );
        imported.validate().unwrap();

        let image_asset = fixture_asset("free-image", 1, CompositionAssetKind::Image);
        let (with_image, image_clip_id, image_start_us, image_shifted) =
            build_imported_asset_composition(
                &composition,
                &image_asset,
                ImportIntent::Image,
                "track-1",
                10_000_000,
            )
            .unwrap();
        assert_eq!(image_start_us, 5_000_000);
        assert!(image_shifted);
        assert!(
            with_image
                .image_clips
                .iter()
                .any(|clip| clip.clip_id == image_clip_id)
        );
        with_image.validate().unwrap();

        let audio_asset = fixture_asset("free-audio", 10_000_000, CompositionAssetKind::Audio);
        let (with_audio, audio_clip_id, audio_start_us, audio_shifted) =
            build_imported_asset_composition(
                &composition,
                &audio_asset,
                ImportIntent::Audio(AudioClipKind::Voiceover),
                "track-1",
                0,
            )
            .unwrap();
        assert_eq!(audio_start_us, 0);
        assert!(!audio_shifted);
        assert!(
            with_audio
                .audio_clips
                .iter()
                .any(|clip| clip.clip_id == audio_clip_id)
        );
        with_audio.validate().unwrap();

        let mut locked = composition.clone();
        locked.tracks[0].locked = true;
        let (locked_import, locked_clip_id, locked_start_us, _) = build_imported_asset_composition(
            &locked,
            &free_asset,
            ImportIntent::Video,
            "track-1",
            0,
        )
        .unwrap();
        let locked_destination = locked_import
            .clip_timing_on_track(&locked_clip_id)
            .map(|(_, _, track_id)| track_id.to_owned())
            .unwrap();
        assert_ne!(locked_destination, "track-1");
        assert_eq!(locked_start_us, 0);
        assert!(
            !locked_import
                .tracks
                .iter()
                .find(|track| track.track_id == locked_destination)
                .unwrap()
                .locked
        );
        locked_import.validate().unwrap();

        let mut shelf_composition = composition;
        shelf_composition.assets.push(free_asset);
        let mut editor = CompositionEditorState::default();
        editor.active = Some(shelf_composition);
        assert!(editor.drop_asset_on_track("free-asset", "track-1", 0));
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .video_clips
                .iter()
                .any(|clip| {
                    clip.asset_id == "free-asset"
                        && clip.track_id == "track-1"
                        && clip.start_us == 0
                })
        );

        editor.set_playhead_us(10_000_000);
        let text_clip_id = editor
            .add_text_preset_clip(TextPresetKind::Default)
            .unwrap();
        let text_clip = editor
            .active
            .as_ref()
            .unwrap()
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == text_clip_id)
            .unwrap();
        assert_ne!(text_clip.track_id, "track-1");
        assert_eq!(text_clip.start_us, 10_000_000);
        editor.active.as_ref().unwrap().validate().unwrap();
    }

    #[test]
    fn snapping_moves_a_clip_edge_to_the_playhead_within_pixel_tolerance() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("title", TimelineDragMode::Move);

        editor.update_timeline_drag_with_snap(1_966_667, None, true, 50_000, 2_000_000);

        assert_eq!(
            editor.active.as_ref().unwrap().text_clips[0].start_us,
            2_000_000
        );
    }

    #[test]
    fn moving_a_linked_mixed_group_preserves_offsets_and_avoids_video_overlap() {
        let mut composition = Composition::blank("project", "Timeline");
        composition.video_clips.push(VideoClip {
            clip_id: "video".into(),
            asset_id: "video-asset".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
        });
        composition.video_clips.push(VideoClip {
            clip_id: "obstacle".into(),
            asset_id: "obstacle-asset".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            source_in_us: 0,
            duration_us: 1_000_000,
        });
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 5_000_000,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.link_clips("video", "title").unwrap();
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.begin_timeline_drag("video", TimelineDragMode::Move);

        editor.update_timeline_drag(2_000_000, None);

        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.video_clips[0].start_us, 1_000_000);
        assert_eq!(composition.text_clips[0].start_us, 6_000_000);
        assert!(
            composition.video_clips[0].start_us + composition.video_clips[0].duration_us
                <= 3_000_000
        );
    }

    #[test]
    fn known_unavailable_asset_cannot_be_dropped_into_timeline() {
        let mut composition = Composition::blank("project", "Média manquant");
        let asset = CompositionAsset {
            asset_id: "missing-video".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "C:/fixture/missing.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        composition.assets.push(asset.clone());
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);
        editor.asset_path_statuses.insert(
            asset.asset_id.clone(),
            (asset.path.clone(), Some((true, "fichier absent".into()))),
        );

        assert!(
            editor
                .preview_asset_drop(&asset.asset_id, Some("track-1"), 0)
                .is_none()
        );
        assert!(!editor.drop_asset_on_track(&asset.asset_id, "track-1", 0));
        assert!(editor.active.as_ref().unwrap().video_clips.is_empty());
    }

    #[test]
    fn media_path_status_tracks_same_path_metadata_changes_without_hashing() {
        let path = std::env::temp_dir().join(format!(
            "track-content-media-status-{}.bin",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&path, b"original bytes").unwrap();
        let expected_sha256 = crate::editing_studio::hash_file(&path).unwrap();
        let original = inspect_media_asset(path.to_string_lossy().as_ref(), &expected_sha256, None);
        assert!(original.unavailable.is_none());

        std::fs::write(&path, b"replacement bytes with a different length").unwrap();
        let replacement = inspect_media_asset(
            path.to_string_lossy().as_ref(),
            &expected_sha256,
            original.fingerprint.as_ref(),
        );
        assert!(replacement.unavailable.is_none());
        assert_ne!(replacement.fingerprint, original.fingerprint);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn media_operations_lock_undo_and_redo() {
        let composition = Composition::blank("project", "Undo");
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition.clone());
        editor.undo.push(composition.clone());
        editor.redo.push(composition.clone());
        assert!(editor.can_undo());
        assert!(editor.can_redo());

        let (_sender, receiver) = mpsc::channel();
        editor.import_rx = Some(receiver);
        assert!(!editor.can_undo());
        assert!(!editor.can_redo());
        editor.undo();
        editor.redo();
        assert_eq!(editor.active.as_ref(), Some(&composition));
    }

    #[test]
    fn replacement_source_identity_includes_path_hash_and_kind() {
        let asset = CompositionAsset {
            asset_id: "asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "C:/fixture/source.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        let identity = replacement_source_identity(&asset);
        assert!(asset_matches_identity(&asset, &identity));

        let mut changed = asset.clone();
        changed.path = "C:/fixture/other.mp4".into();
        assert!(!asset_matches_identity(&changed, &identity));
        changed = asset.clone();
        changed.sha256 = "b".repeat(64);
        assert!(!asset_matches_identity(&changed, &identity));
        changed = asset;
        changed.kind = CompositionAssetKind::Audio;
        assert!(!asset_matches_identity(&changed, &identity));
    }

    #[test]
    fn replacement_commit_is_rejected_if_source_is_available_again() {
        let original = CompositionAsset {
            asset_id: "asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source.mp4".into(),
            path: "C:/fixture/source.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1280,
            height: 720,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        };
        let mut composition = Composition::blank("project", "Replacement");
        composition.assets.push(original.clone());
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition.clone());
        let replacement_path = std::env::temp_dir().join(format!(
            "track-content-rejected-replacement-{}.mp4",
            uuid::Uuid::new_v4()
        ));
        let replacement = CompositionAsset {
            asset_id: "temporary-import".into(),
            path: replacement_path.to_string_lossy().into_owned(),
            name: "replacement.mp4".into(),
            ..original.clone()
        };

        assert!(!editor.commit_missing_asset_replacement(
            &replacement_source_identity(&original),
            replacement,
            AssetPathCheck {
                unavailable: None,
                fingerprint: None,
                verified: true,
                retry_after_timeout: false,
            },
            None,
        ));
        assert_eq!(editor.active.as_ref(), Some(&composition));
    }

    #[test]
    fn tts_asset_insertion_is_undoable_and_redoable() {
        let tts_asset = CompositionAsset {
            asset_id: "tts-undo-audition".into(),
            kind: crate::editing_studio::CompositionAssetKind::Audio,
            name: "audition.mp3".into(),
            path: "agent-output/tts-undo-audition.mp3".into(),
            sha256: "4".repeat(64),
            duration_us: 3_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };
        let mut editor = CompositionEditorState::default();
        editor.active = Some(Composition::blank("project", "TTS undo"));

        editor.snapshot_undo_coalesced("tts-insert");
        let clip_id = editor
            .active
            .as_mut()
            .unwrap()
            .insert_asset_clip(
                tts_asset.clone(),
                DEFAULT_TRACK_ID,
                5_000_000,
                0,
                3_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .expect("insertion initiale doit réussir");
        assert_eq!(editor.active.as_ref().unwrap().audio_clips.len(), 1);

        editor.undo();
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .audio_clips
                .iter()
                .all(|c| c.clip_id != clip_id),
            "l'undo doit retirer le clip inséré"
        );
        assert!(
            editor
                .active
                .as_ref()
                .unwrap()
                .assets
                .iter()
                .all(|a| a.asset_id != "tts-undo-audition")
        );

        editor.redo();
        let after_redo = editor.active.as_ref().unwrap();
        assert!(
            after_redo
                .audio_clips
                .iter()
                .any(|clip| clip.clip_id == clip_id)
        );
        assert!(
            after_redo
                .assets
                .iter()
                .any(|asset| asset.asset_id == "tts-undo-audition")
        );
    }

    #[test]
    fn tts_asset_insertion_failure_leaves_the_audio_asset_and_existing_clips_untouched() {
        let mut composition = Composition::blank("project", "TTS failure");
        composition
            .insert_asset_clip(
                CompositionAsset {
                    asset_id: "tts-original".into(),
                    kind: crate::editing_studio::CompositionAssetKind::Audio,
                    name: "first.mp3".into(),
                    path: "agent-output/first.mp3".into(),
                    sha256: "5".repeat(64),
                    duration_us: 4_000_000,
                    width: 0,
                    height: 0,
                    fps_num: 0,
                    fps_den: 1,
                    waveform_path: None,
                },
                DEFAULT_TRACK_ID,
                0,
                0,
                4_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .unwrap();
        let before = composition.clone();

        let error = composition
            .insert_asset_clip(
                CompositionAsset {
                    asset_id: "tts-original".into(),
                    kind: crate::editing_studio::CompositionAssetKind::Audio,
                    name: "duplicate.mp3".into(),
                    path: "agent-output/duplicate.mp3".into(),
                    sha256: "5".repeat(64),
                    duration_us: 4_000_000,
                    width: 0,
                    height: 0,
                    fps_num: 0,
                    fps_den: 1,
                    waveform_path: None,
                },
                DEFAULT_TRACK_ID,
                6_000_000,
                0,
                4_000_000,
                1.0,
                AudioClipKind::Voiceover,
                1.0,
            )
            .expect_err("duplicate media id must be rejected");
        assert!(error.contains("déjà importé"));
        assert_eq!(
            composition, before,
            "l'échec ne doit ni supprimer ni régénérer l'audio"
        );
    }

    #[test]
    fn voiceover_candidate_validation_is_undoable_and_clears_its_solo() {
        let mut composition = Composition::blank("candidate-project", "Voix off");
        composition.assets.push(CompositionAsset {
            asset_id: "candidate-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "candidate.wav".into(),
            path: "C:/fixture/candidate.wav".into(),
            sha256: "a".repeat(64),
            duration_us: 2_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        });
        composition.audio_clips.push(AudioClip {
            clip_id: "candidate-clip".into(),
            asset_id: "candidate-asset".into(),
            track_id: DEFAULT_TRACK_ID.into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 2_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Texte de la prise".into(),
            voiceover_generation: Some(VoiceoverGenerationMetadata {
                status: VoiceoverCandidateStatus::Candidate,
                provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
                source_text: "Texte de la prise".into(),
                voice: "fr-FR-DeniseNeural".into(),
                language: "fr".into(),
                take: 1,
                generation_id: "edge-take-1".into(),
                settings: serde_json::json!({}),
            }),
        });
        let mut other_candidate = composition.audio_clips[0].clone();
        other_candidate.clip_id = "candidate-clip-2".into();
        other_candidate.start_us = 2_000_000;
        composition.audio_clips.push(other_candidate);
        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        assert!(editor.toggle_temporary_voiceover_solo("candidate-clip"));
        assert_eq!(editor.temporary_solo_track_id(), Some(DEFAULT_TRACK_ID));
        assert!(editor.toggle_temporary_voiceover_solo("candidate-clip-2"));
        assert_eq!(editor.temporary_solo_track_id(), None);
        assert!(editor.toggle_temporary_voiceover_solo("candidate-clip"));
        assert!(editor.validate_voiceover_candidate("candidate-clip"));
        assert_eq!(editor.temporary_solo_track_id(), None);
        assert_eq!(
            editor.active.as_ref().unwrap().audio_clips[0]
                .voiceover_generation
                .as_ref()
                .unwrap()
                .status,
            VoiceoverCandidateStatus::Validated
        );

        editor.undo();
        assert_eq!(
            editor.active.as_ref().unwrap().audio_clips[0]
                .voiceover_generation
                .as_ref()
                .unwrap()
                .status,
            VoiceoverCandidateStatus::Candidate
        );

        assert!(editor.toggle_temporary_voiceover_solo("candidate-clip"));
        editor.select_clip(Some("candidate-clip".into()));
        assert!(editor.remove_selected());
        assert_eq!(editor.temporary_solo_track_id(), None);
        editor.undo();
        assert_eq!(editor.temporary_solo_track_id(), None);
        assert_eq!(
            editor.active.as_ref().unwrap().audio_clips[0]
                .voiceover_generation
                .as_ref()
                .unwrap()
                .status,
            VoiceoverCandidateStatus::Candidate
        );
    }

    #[test]
    fn candidate_collision_search_uses_effective_anchored_audio_position() {
        let mut composition = Composition::blank("anchor-project", "Voix ancrée");
        composition.audio_clips.push(AudioClip {
            clip_id: "anchored-voice".into(),
            asset_id: "anchored-asset".into(),
            track_id: "voice-track".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 4_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Voix déjà ancrée".into(),
            voiceover_generation: None,
        });
        composition
            .text_audio
            .audio
            .push(crate::editing_studio::AudioTreatment {
                clip_id: "anchored-voice".into(),
                envelope: Vec::new(),
                anchor: Some(crate::editing_studio::AudioAnchor {
                    kind: crate::editing_studio::AudioAnchorKind::Time,
                    passage_id: None,
                    token_id: None,
                    event: None,
                    time_us: Some(5_000_000),
                    offset_us: 0,
                }),
                ducking: None,
                muted: false,
                solo: false,
                locked: false,
            });

        let start_us = nearest_voiceover_candidate_start(
            &composition,
            "new-voice-track",
            6_000_000,
            2_000_000,
            None,
        )
        .expect("un intervalle doit rester disponible");

        assert!(start_us + 2_000_000 <= 5_000_000 || start_us >= 9_000_000);
    }

    #[test]
    fn generated_candidate_moves_after_existing_voiceover_on_another_track() {
        let mut composition = Composition::blank("collision-project", "Marché");
        composition.audio_clips.push(AudioClip {
            clip_id: "existing-voice".into(),
            asset_id: "existing-voice-asset".into(),
            track_id: "existing-voice-track".into(),
            kind: AudioClipKind::Voiceover,
            start_us: 0,
            source_in_us: 0,
            duration_us: 6_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: "Voix déjà présente".into(),
            voiceover_generation: None,
        });

        let start_us = nearest_voiceover_candidate_start(
            &composition,
            "new-voice-track",
            1_275_000,
            8_280_000,
            None,
        )
        .expect("la prise doit se décaler après la voix existante");

        assert_eq!(start_us, 6_000_000);
    }

    #[test]
    fn regeneration_shifts_an_anchored_candidate_when_the_new_take_would_overlap() {
        let mut composition = Composition::blank("anchor-project", "Voix ancrée");
        for (asset_id, name, duration_us, checksum) in [
            ("candidate-audio", "candidate.wav", 2_000_000, 'b'),
            ("blocking-audio", "blocking.wav", 4_000_000, 'c'),
        ] {
            composition.assets.push(CompositionAsset {
                asset_id: asset_id.into(),
                kind: CompositionAssetKind::Audio,
                name: name.into(),
                path: format!("C:/fixture/{name}"),
                sha256: checksum.to_string().repeat(64),
                duration_us,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
            });
        }
        let candidate_metadata = VoiceoverGenerationMetadata {
            status: VoiceoverCandidateStatus::Candidate,
            provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
            source_text: "Prise actuelle".into(),
            voice: "fr-FR-DeniseNeural".into(),
            language: "fr".into(),
            take: 1,
            generation_id: "edge-take-1".into(),
            settings: serde_json::json!({}),
        };
        composition.audio_clips.extend([
            AudioClip {
                clip_id: "candidate".into(),
                asset_id: "candidate-audio".into(),
                track_id: DEFAULT_TRACK_ID.into(),
                kind: AudioClipKind::Voiceover,
                start_us: 0,
                source_in_us: 0,
                duration_us: 2_000_000,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: "Prise actuelle".into(),
                voiceover_generation: Some(candidate_metadata),
            },
            AudioClip {
                clip_id: "blocker".into(),
                asset_id: "blocking-audio".into(),
                track_id: DEFAULT_TRACK_ID.into(),
                kind: AudioClipKind::Voiceover,
                start_us: 0,
                source_in_us: 0,
                duration_us: 4_000_000,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: "Voix voisine".into(),
                voiceover_generation: None,
            },
        ]);
        for (clip_id, time_us) in [("candidate", 5_000_000), ("blocker", 8_000_000)] {
            composition
                .text_audio
                .audio
                .push(crate::editing_studio::AudioTreatment {
                    clip_id: clip_id.into(),
                    envelope: Vec::new(),
                    anchor: Some(crate::editing_studio::AudioAnchor {
                        kind: crate::editing_studio::AudioAnchorKind::Time,
                        passage_id: None,
                        token_id: None,
                        event: None,
                        time_us: Some(time_us),
                        offset_us: 0,
                    }),
                    ducking: None,
                    muted: false,
                    solo: false,
                    locked: false,
                });
        }
        let regenerated_asset = CompositionAsset {
            asset_id: "regenerated-audio".into(),
            kind: CompositionAssetKind::Audio,
            name: "regenerated.wav".into(),
            path: "C:/fixture/regenerated.wav".into(),
            sha256: "d".repeat(64),
            duration_us: 4_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };
        let regenerated_metadata = VoiceoverGenerationMetadata {
            status: VoiceoverCandidateStatus::Candidate,
            provider: crate::editing_studio::VoiceoverProvider::EdgeTts,
            source_text: "Prise régénérée".into(),
            voice: "fr-FR-DeniseNeural".into(),
            language: "fr".into(),
            take: 2,
            generation_id: "edge-take-2".into(),
            settings: serde_json::json!({}),
        };

        let (regenerated, candidate_id, start_us, shifted) = build_replaced_voiceover_candidate(
            &composition,
            &regenerated_asset,
            "candidate",
            &regenerated_metadata,
        )
        .expect("la régénération doit trouver un placement libre");
        assert!(shifted);
        assert_eq!(start_us, 4_000_000);
        let regenerated_clip = regenerated
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == candidate_id)
            .unwrap();
        let effective_start_us = regenerated
            .effective_audio_clip_start_us(&regenerated_clip.clip_id, regenerated_clip.start_us);
        assert_eq!(effective_start_us, start_us);
        assert!(effective_start_us + regenerated_clip.duration_us <= 8_000_000);
    }

    #[test]
    fn locked_selected_track_does_not_block_imported_asset_placement() {
        let mut composition = Composition::blank("project", "Locked track test");
        let locked_track_id = composition.tracks[0].track_id.clone();
        composition.tracks[0].locked = true;

        let image_asset = CompositionAsset {
            asset_id: "img-1".into(),
            kind: CompositionAssetKind::Image,
            name: "img.png".into(),
            path: "C:/fixture/img.png".into(),
            sha256: "a".repeat(64),
            duration_us: 1_000_000,
            width: 1280,
            height: 720,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };
        let (after_image, image_clip_id, _, _) = build_imported_asset_composition(
            &composition,
            &image_asset,
            ImportIntent::Image,
            &locked_track_id,
            0,
        )
        .expect("une piste verrouillée ne doit pas bloquer l’ajout d’une image");
        let image_clip = after_image
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == image_clip_id)
            .unwrap();
        assert_ne!(image_clip.track_id, locked_track_id);
        assert!(!after_image.track_is_locked(&image_clip.track_id));

        let audio_asset = CompositionAsset {
            asset_id: "aud-1".into(),
            kind: CompositionAssetKind::Audio,
            name: "aud.mp3".into(),
            path: "C:/fixture/aud.mp3".into(),
            sha256: "b".repeat(64),
            duration_us: 3_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        };
        let (after_audio, audio_clip_id, _, _) = build_imported_asset_composition(
            &composition,
            &audio_asset,
            ImportIntent::Audio(AudioClipKind::Music),
            &locked_track_id,
            0,
        )
        .expect("une piste verrouillée ne doit pas bloquer l’ajout d’un audio");
        let audio_clip = after_audio
            .audio_clips
            .iter()
            .find(|clip| clip.clip_id == audio_clip_id)
            .unwrap();
        assert_ne!(audio_clip.track_id, locked_track_id);
        assert!(!after_audio.track_is_locked(&audio_clip.track_id));
    }

    #[test]
    fn poll_file_dialog_queues_multiple_selected_media_paths() {
        let ctx = egui::Context::default();
        let composition = Composition::blank("project-multi", "Multi import");
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project-multi".into();
        editor.active = Some(composition);

        let (tx, rx) = mpsc::channel();
        tx.send(vec![
            PathBuf::from("C:/fixture/photo.png"),
            PathBuf::from("C:/fixture/music.mp3"),
        ])
        .unwrap();
        editor.file_dialog_rx = Some(rx);
        editor.file_dialog_intent = Some(ImportIntent::AnyMedia);

        editor.poll_file_dialog(&ctx);

        assert!(editor.file_dialog_rx.is_none());
        assert!(editor.import_rx.is_some());
        assert_eq!(editor.pending_library_media_imports.len(), 1);
        assert_eq!(
            editor.pending_library_media_imports[0].path,
            PathBuf::from("C:/fixture/music.mp3")
        );
    }

    fn editor_with_composition(name: &str) -> CompositionEditorState {
        let mut editor = CompositionEditorState::default();
        editor.active = Some(Composition::blank("project", name));
        editor
    }

    #[test]
    fn every_text_preset_builds_a_validation_ready_clip() {
        for preset in [
            TextPresetKind::Default,
            TextPresetKind::MainTitle,
            TextPresetKind::Subtitle,
            TextPresetKind::AccentBadge,
            TextPresetKind::FramedCallout,
            TextPresetKind::HighlightYellow,
        ] {
            let (clip, treatment) = build_preset_clip_and_treatment(
                format!("clip-{preset:?}"),
                "track-1".into(),
                1_000_000,
                3_000_000,
                preset,
            );
            let mut composition = Composition::blank("project", "Presets");
            composition.text_clips.push(clip.clone());
            if let Some(treatment) = treatment {
                composition.text_audio.treatments.push(treatment);
            }
            composition
                .validate()
                .unwrap_or_else(|error| panic!("{preset:?} refusé par la validation : {error}"));
            assert_eq!(clip.track_id, "track-1");
            assert_eq!(clip.start_us, 1_000_000);
            assert_eq!(clip.duration_us, 3_000_000);
            let styled = composition
                .text_audio
                .treatments
                .iter()
                .any(|entry| entry.clip_id == clip.clip_id);
            assert_eq!(
                styled,
                preset != TextPresetKind::Default,
                "seul le texte par défaut doit rester sans traitement"
            );
        }
    }

    #[test]
    fn a_preset_clip_and_its_treatment_undo_as_one_step() {
        let mut editor = editor_with_composition("Undo");
        editor.set_playhead_us(2_000_000);

        let clip_id = editor
            .add_text_preset_clip(TextPresetKind::MainTitle)
            .expect("le style doit être posable");
        {
            let composition = editor.active.as_ref().unwrap();
            assert!(
                composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == clip_id)
            );
            assert!(
                composition
                    .text_audio
                    .treatments
                    .iter()
                    .any(|treatment| treatment.clip_id == clip_id)
            );
        }

        editor.undo();

        let composition = editor.active.as_ref().unwrap();
        assert!(composition.text_clips.is_empty());
        assert!(composition.text_audio.treatments.is_empty());
    }

    #[test]
    fn dropping_a_preset_on_a_new_track_selects_the_inserted_clip() {
        let mut editor = editor_with_composition("New track");

        let clip_id = editor
            .drop_text_preset_on_new_track(4_000_000, TextPresetKind::AccentBadge)
            .expect("une piste texte doit pouvoir être créée");
        let composition = editor.active.as_ref().unwrap();
        assert_eq!(composition.tracks.len(), 2);
        assert_eq!(
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .unwrap()
                .track_id,
            composition.tracks[0].track_id
        );
        assert_eq!(editor.selected_clip_id.as_deref(), Some(clip_id.as_str()));
        composition.validate().unwrap();
    }

    #[test]
    fn text_cannot_be_added_beyond_the_maximum_composition_duration() {
        let mut editor = editor_with_composition("Max duration");

        let added = editor.add_text_preset_clip_at(
            None,
            crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US,
            TextPresetKind::MainTitle,
        );

        assert!(added.is_none());
        assert_eq!(
            editor.error.as_deref(),
            Some("La tête de lecture a atteint la durée maximale du montage.")
        );
        assert!(editor.active.as_ref().unwrap().text_clips.is_empty());
        assert!(
            editor.undo.is_empty(),
            "un rejet ne doit pas polluer l'historique"
        );
    }

    #[test]
    fn read_only_compositions_refuse_text_presets() {
        let mut editor = editor_with_composition("Read only");
        editor.proposal_preview_read_only = true;

        assert!(
            editor
                .add_text_preset_clip(TextPresetKind::Subtitle)
                .is_none()
        );
        assert!(editor.error.is_some());
        assert!(editor.active.as_ref().unwrap().text_clips.is_empty());
    }

    #[test]
    fn dropping_a_preset_on_a_free_text_track_reuses_that_track() {
        let mut editor = editor_with_composition("Existing track");
        let first_id = editor
            .drop_text_preset_on_new_track(1_000_000, TextPresetKind::Subtitle)
            .expect("une piste texte doit pouvoir être créée");
        let composition = editor.active.as_ref().unwrap();
        let track_id = composition
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == first_id)
            .expect("le clip posé existe")
            .track_id
            .clone();
        let tracks_before = composition.tracks.len();

        let second_id = editor
            .drop_text_preset_on_track(&track_id, 20_000_000, TextPresetKind::HighlightYellow)
            .expect("un créneau libre doit rester sur la piste existante");

        let composition = editor.active.as_ref().unwrap();
        assert_eq!(
            composition.tracks.len(),
            tracks_before,
            "pas de piste parasite"
        );
        assert_eq!(
            composition
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == track_id)
                .count(),
            2,
            "les deux calques doivent partager la piste visée"
        );
        assert_eq!(editor.selected_clip_id.as_deref(), Some(second_id.as_str()));
        composition.validate().unwrap();
    }

    #[test]
    fn a_locked_track_never_receives_a_dropped_text_preset() {
        let mut editor = editor_with_composition("Locked track");
        let clip_id = editor
            .drop_text_preset_on_new_track(1_000_000, TextPresetKind::Subtitle)
            .expect("une piste texte doit pouvoir être créée");
        let locked_track_id = editor
            .active
            .as_ref()
            .unwrap()
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .expect("le clip posé existe")
            .track_id
            .clone();
        {
            let composition = editor.active.as_mut().unwrap();
            let track = composition
                .tracks
                .iter_mut()
                .find(|track| track.track_id == locked_track_id)
                .expect("la piste existe");
            track.locked = true;
        }

        let dropped = editor.drop_text_preset_on_track(
            &locked_track_id,
            2_000_000,
            TextPresetKind::AccentBadge,
        );

        let composition = editor.active.as_ref().unwrap();
        if let Some(clip_id) = dropped {
            let clip = composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .expect("le clip rejeté existe");
            assert_ne!(
                clip.track_id, locked_track_id,
                "une piste verrouillée ne doit accepter aucun calque"
            );
        } else {
            assert!(
                editor.error.is_some(),
                "un refus doit être expliqué à l'utilisateur"
            );
        }
        assert_eq!(
            composition
                .text_clips
                .iter()
                .filter(|clip| clip.track_id == locked_track_id)
                .count(),
            1,
            "la piste verrouillée garde son seul calque d'origine"
        );
    }

    #[test]
    fn rename_chronology_preserves_unsaved_active_edits() {
        let mut editor = CompositionEditorState::default();
        let initial = Composition::blank("project-a", "Montage 1");
        let composition_id = initial.composition_id.clone();
        editor.compositions = vec![initial.clone()];
        editor.active = Some(initial);

        let mut modified = editor.active.clone().unwrap();
        modified.text_clips.push(TextClip {
            clip_id: "unsaved-text".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_500_000,
            text: "Brouillon".into(),
            font_size_px: 32.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        });
        editor.active = Some(modified);

        let renamed = editor
            .rename_chronology(&composition_id, "Montage renommé")
            .unwrap();
        assert_eq!(renamed, "Montage renommé");
        let active = editor.active.as_ref().unwrap();
        assert_eq!(active.name, "Montage renommé");
        assert_eq!(active.text_clips.len(), 1);
        assert_eq!(active.text_clips[0].clip_id, "unsaved-text");
        assert_eq!(editor.compositions[0].name, "Montage renommé");
    }

    #[test]
    fn dragging_text_clip_over_same_track_auto_stacks_on_drop_and_trim_clamps_to_neighbor() {
        let mut composition = Composition::blank("project-a", "Auto-stack texte");
        let text_track = composition.add_track().unwrap();
        composition.text_clips.push(TextClip {
            clip_id: "text-1".into(),
            track_id: text_track.clone(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Premier".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: text_track.clone(),
            start_us: 4_000_000,
            duration_us: 2_000_000,
            text: "Second".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        });

        let mut editor = CompositionEditorState::default();
        editor.active = Some(composition);

        // TrimStart leftward toward text-1 clamps at text-1's end (2_000_000) without overlapping.
        editor.begin_timeline_drag("text-2", TimelineDragMode::TrimStart);
        editor.update_timeline_drag(-3_500_000, None);
        editor.finish_timeline_drag();
        assert!(editor.error.is_none());
        let trimmed = editor
            .active
            .as_ref()
            .unwrap()
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "text-2")
            .unwrap();
        assert_eq!(trimmed.start_us, 2_000_000);
        assert_eq!(trimmed.duration_us, 4_000_000);
        assert_eq!(trimmed.track_id, text_track);

        // Moving text-2 right onto text-1's interval automatically promotes text-2 to a free lane.
        editor.begin_timeline_drag("text-2", TimelineDragMode::Move);
        editor.update_timeline_drag(-1_500_000, Some(&text_track));
        editor.finish_timeline_drag();
        assert!(editor.error.is_none());
        let moved = editor
            .active
            .as_ref()
            .unwrap()
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "text-2")
            .unwrap();
        assert_eq!(moved.start_us, 500_000);
        assert_ne!(moved.track_id, text_track);
    }
}
