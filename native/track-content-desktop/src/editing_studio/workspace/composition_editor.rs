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
        })
            && let Some(metadata) = clip.voiceover_generation.as_mut() {
                metadata.status = VoiceoverCandidateStatus::Validated;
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
                        if self.auto_blank_ephemeral && self.compositions.is_empty()
                            && let Some(active) = self.active.as_ref() {
                                self.compositions.push(active.clone());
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

}

include!("composition_editor/editor_ops_part2.rs");
