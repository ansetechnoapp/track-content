use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use super::timeline_tools::{RecordingEvent, TimelineToolsState};
use eframe::egui;

use crate::editing_studio::composition::DEFAULT_TRACK_ID;
use crate::editing_studio::{
    AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, ImageClip,
    StudioStore, TextAlignment, TextClip, TimelineEdit, Version, VideoClip,
    import_composition_asset,
};

const MAX_UNDO_STEPS: usize = 100;
const DEFAULT_TEXT_DURATION_US: i64 = 3_000_000;
const DEFAULT_IMAGE_DURATION_US: i64 = 5_000_000;

pub struct CompositionEditorState {
    pub project_id: String,
    pub compositions: Vec<Composition>,
    pub active: Option<Composition>,
    pub selected_clip_id: Option<String>,
    pub selected_track_id: Option<String>,
    pub track_rename_target: Option<String>,
    pub track_rename_draft: String,
    pub playhead_us: i64,
    pub dirty: bool,
    pub saving: bool,
    pub loading: bool,
    pub load_failed: bool,
    /// A cached composition is visible while the project is revalidated.
    pub cached_state_stale: bool,
    /// Verrou temporaire pendant le rendu d'une variante proposée.
    pub proposal_preview_read_only: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    edit_revision: u64,
    loaded_project_id: String,
    load_rx: Option<Receiver<CompositionLoadMessage>>,
    save_rx: Option<Receiver<CompositionSaveMessage>>,
    file_dialog_rx: Option<Receiver<Option<PathBuf>>>,
    file_dialog_intent: Option<ImportIntent>,
    file_dialog_track_id: Option<String>,
    import_rx: Option<Receiver<AssetImportMessage>>,
    saving_revision: Option<u64>,
    undo: Vec<Composition>,
    redo: Vec<Composition>,
    undo_edit_deadline: Option<Instant>,
    undo_edit_key: Option<String>,
    timeline_drag: Option<TimelineDrag>,
    timeline_tools: TimelineToolsState,
    timeline_drag_history: Option<TimelineDragHistory>,
    inactive_project_cache: Option<CompositionProjectCache>,
    video_preview_textures: HashMap<String, egui::TextureHandle>,
    video_preview_attempted: HashSet<String>,
    video_preview_errors: HashMap<String, String>,
    video_preview_rx: Option<Receiver<VideoPreviewMessage>>,
    waveform_textures: HashMap<String, egui::TextureHandle>,
    waveform_attempted: HashSet<String>,
    waveform_rx: Option<Receiver<WaveformPreviewMessage>>,
    sync_rx: Option<(u64, Receiver<CompositionLoadMessage>)>,
    sync_at: Instant,
}

struct CompositionProjectCache {
    project_id: String,
    compositions: Vec<Composition>,
    active: Option<Composition>,
    video_preview_textures: HashMap<String, egui::TextureHandle>,
    video_preview_attempted: HashSet<String>,
    video_preview_errors: HashMap<String, String>,
    waveform_textures: HashMap<String, egui::TextureHandle>,
    waveform_attempted: HashSet<String>,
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
    Audio(AudioClip),
}

struct WaveformPreviewMessage {
    asset_id: String,
    result: Result<egui::ColorImage, String>,
}

struct VideoPreviewMessage {
    asset_id: String,
    result: Result<egui::ColorImage, String>,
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
    Image,
    Video,
    Audio(AudioClipKind),
}

struct AssetImportMessage {
    project_id: String,
    composition_id: String,
    intent: ImportIntent,
    insert_start_us: Option<i64>,
    target_track_id: Option<String>,
    result: Result<CompositionAsset, String>,
}

impl Default for CompositionEditorState {
    fn default() -> Self {
        Self {
            project_id: String::new(),
            compositions: Vec::new(),
            active: None,
            selected_clip_id: None,
            selected_track_id: None,
            track_rename_target: None,
            track_rename_draft: String::new(),
            playhead_us: 0,
            dirty: false,
            saving: false,
            loading: false,
            load_failed: false,
            cached_state_stale: false,
            proposal_preview_read_only: false,
            error: None,
            notice: None,
            edit_revision: 0,
            loaded_project_id: String::new(),
            load_rx: None,
            save_rx: None,
            file_dialog_rx: None,
            file_dialog_intent: None,
            file_dialog_track_id: None,
            import_rx: None,
            saving_revision: None,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_edit_deadline: None,
            undo_edit_key: None,
            timeline_drag: None,
            timeline_tools: TimelineToolsState::default(),
            timeline_drag_history: None,
            inactive_project_cache: None,
            video_preview_textures: HashMap::new(),
            video_preview_attempted: HashSet::new(),
            video_preview_errors: HashMap::new(),
            video_preview_rx: None,
            waveform_textures: HashMap::new(),
            waveform_attempted: HashSet::new(),
            waveform_rx: None,
            sync_rx: None,
            sync_at: Instant::now(),
        }
    }
}

impl CompositionEditorState {
    pub fn loaded_for(&self, project_id: &str) -> bool {
        !project_id.trim().is_empty() && self.loaded_project_id == project_id
    }

    pub fn read_only(&self) -> bool {
        self.proposal_preview_read_only || self.cached_state_stale
    }

    pub fn cached_state_stale(&self) -> bool {
        self.cached_state_stale
    }

    fn reject_read_only_edit(&mut self) {
        if self.proposal_preview_read_only {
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
            || self.timeline_tools.recording_active()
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
        self.compositions.clear();
        self.active = None;
        self.selected_clip_id = None;
        self.selected_track_id = None;
        self.playhead_us = 0;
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
        self.import_rx = None;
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
        self.waveform_textures.clear();
        self.waveform_attempted.clear();
        self.waveform_rx = None;
        self.sync_rx = None;
        self.sync_at = Instant::now();

        if let Some(cache) = restored_cache {
            self.compositions = cache.compositions;
            self.active = cache.active;
            self.video_preview_textures = cache.video_preview_textures;
            self.video_preview_attempted = cache.video_preview_attempted;
            self.video_preview_errors = cache.video_preview_errors;
            self.waveform_textures = cache.waveform_textures;
            self.waveform_attempted = cache.waveform_attempted;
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
                && self.waveform_textures.is_empty())
        {
            return None;
        }

        let mut video_preview_textures = std::mem::take(&mut self.video_preview_textures);
        let mut waveform_textures = std::mem::take(&mut self.waveform_textures);
        limit_texture_cache(&mut video_preview_textures, 24 * 1024 * 1024, None);
        limit_texture_cache(&mut waveform_textures, 24 * 1024 * 1024, None);
        let video_preview_errors = std::mem::take(&mut self.video_preview_errors);
        let mut video_preview_attempted = std::mem::take(&mut self.video_preview_attempted);
        video_preview_attempted.retain(|key| {
            video_preview_textures.contains_key(key) || video_preview_errors.contains_key(key)
        });
        let mut waveform_attempted = std::mem::take(&mut self.waveform_attempted);
        waveform_attempted.retain(|key| waveform_textures.contains_key(key));

        Some(CompositionProjectCache {
            project_id: self.project_id.clone(),
            compositions: std::mem::take(&mut self.compositions),
            active: self.active.take(),
            video_preview_textures,
            video_preview_attempted,
            video_preview_errors,
            waveform_textures,
            waveform_attempted,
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
        if self.file_dialog_rx.is_some() || self.import_rx.is_some() {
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

    pub fn poll_workers(&mut self, ctx: &egui::Context) {
        self.poll_external_compositions(ctx);
        self.poll_video_preview(ctx);
        self.poll_waveform(ctx);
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
                                self.loaded_project_id = message.project_id;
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
                                self.compositions = compositions;
                                self.set_active_after_load(next);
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

        if let Some(rx) = &self.save_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if message.project_id == self.project_id {
                        self.saving = false;
                        self.saving_revision = None;
                        match message.result {
                            Ok(saved) => {
                                if let Some(active) = &mut self.active
                                    && active.composition_id == message.composition_id
                                {
                                    active.revision = saved.revision;
                                    active.updated_at_ms = saved.updated_at_ms;
                                }
                                if let Some(item) = self
                                    .compositions
                                    .iter_mut()
                                    .find(|item| item.composition_id == message.composition_id)
                                {
                                    *item = saved.clone();
                                }
                                if self.edit_revision == message.edit_revision {
                                    self.dirty = false;
                                    self.error = None;
                                    self.notice = Some("Montage enregistré".into());
                                } else {
                                    self.dirty = true;
                                    self.start_save();
                                }
                            }
                            Err(error) => {
                                self.dirty = true;
                                self.error = Some(error);
                            }
                        }
                    }
                    self.save_rx = None;
                    ctx.request_repaint();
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
    }

    fn poll_external_compositions(&mut self, ctx: &egui::Context) {
        if let Some((revision, rx)) = &self.sync_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if message.project_id == self.project_id
                        && *revision == self.edit_revision
                        && !self.dirty
                        && !self.saving
                        && !self.proposal_preview_read_only
                        && self.timeline_drag.is_none()
                        && let Ok(compositions) = message.result
                    {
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
                                if self.active.is_none() {
                                    compositions.first().cloned()
                                } else {
                                    None
                                }
                            });
                        let changed = match (&self.active, &next) {
                            (Some(a), Some(b)) => a.revision != b.revision,
                            (None, Some(_)) => true,
                            _ => false,
                        };
                        self.compositions = compositions;
                        if changed {
                            let playhead = self.playhead_us;
                            let selection = self.selected_clip_id.clone();
                            self.set_active_after_load(next);
                            self.selected_clip_id = selection;
                            self.clear_stale_selection();
                            self.set_playhead_us(playhead);
                            self.notice =
                                Some("Montage actualisé depuis les modifications externes.".into());
                        }
                    }
                    self.sync_rx = None;
                    self.sync_at = Instant::now();
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.sync_rx = None;
                    self.sync_at = Instant::now();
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
            && !self.project_id.is_empty()
            && self.loaded_project_id == self.project_id
            && self.sync_at.elapsed() >= Duration::from_secs(2)
        {
            let project_id = self.project_id.clone();
            let (tx, rx) = mpsc::channel();
            if thread::Builder::new()
                .name("studio-timeline-sync".into())
                .spawn(move || {
                    let result =
                        StudioStore::open().and_then(|store| store.list_compositions(&project_id));
                    let _ = tx.send(CompositionLoadMessage { project_id, result });
                })
                .is_ok()
            {
                self.sync_rx = Some((self.edit_revision, rx));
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

    pub fn request_image_import(&mut self, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.request_file_import(ImportIntent::Image, ctx);
    }

    pub fn request_audio_import(&mut self, kind: AudioClipKind, ctx: &egui::Context) {
        if self.read_only() {
            self.reject_read_only_edit();
            return;
        }
        self.request_file_import(ImportIntent::Audio(kind), ctx);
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
        if self.file_dialog_rx.is_some() || self.import_rx.is_some() {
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

    pub fn create_from_version(&mut self, project_id: &str, version: &Version) {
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
        if self.file_dialog_rx.is_some() || self.import_rx.is_some() {
            self.error =
                Some("Attends la fin de l’import du média avant de créer un autre montage.".into());
            return;
        }
        if project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant de créer un montage.".into());
            return;
        }
        let composition = Composition::from_version(project_id, version);
        self.set_active(composition, true);
    }

    pub fn select_composition(&mut self, composition_id: &str) -> bool {
        if self.read_only()
            || self.dirty
            || self.saving
            || self.file_dialog_rx.is_some()
            || self.import_rx.is_some()
        {
            return false;
        }
        let Some(composition) = self
            .compositions
            .iter()
            .find(|composition| composition.composition_id == composition_id)
            .cloned()
        else {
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
        let share_notice = {
            let selection = self.timeline_tools.share_selection_mut();
            selection.invalidate_for_context_change();
            selection.take_notice()
        };
        composition.normalize_linked_clip_groups();
        self.timeline_tools.cancel_link();
        self.selected_clip_id = None;
        self.selected_track_id = composition
            .tracks
            .first()
            .map(|track| track.track_id.clone());
        self.playhead_us = 0;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        self.video_preview_textures.clear();
        self.video_preview_attempted.clear();
        self.video_preview_errors.clear();
        self.video_preview_rx = None;
        self.active = Some(composition.clone());
        if let Some(item) = self
            .compositions
            .iter_mut()
            .find(|item| item.composition_id == composition.composition_id)
        {
            *item = composition;
        } else {
            self.compositions.insert(0, composition);
        }
        self.dirty = persist;
        self.error = None;
        self.notice = share_notice;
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
        self.mark_changed();
    }

    pub fn redo(&mut self) {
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
        let Some(selected_id) = self.selected_clip_id.as_deref() else {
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
            self.selected_clip_id = None;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.read_only() && !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.read_only() && !self.redo.is_empty()
    }

    pub fn edit_revision(&self) -> u64 {
        self.edit_revision
    }

    /// Force le lecteur à transmettre un manifeste temporaire ou restauré,
    /// sans marquer la composition modifiée ni déclencher une sauvegarde.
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
        let Some(active) = &mut self.active else {
            return;
        };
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
        self.start_save();
    }

    pub fn add_text_clip(&mut self) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        let track_id = self.active_track_id()?;
        if self
            .active
            .as_ref()
            .is_some_and(|composition| track_has_narrative_sequence(composition, &track_id))
        {
            self.error = Some(
                "Ce calque porte une séquence narrative; sélectionne ou crée un calque libre pour un overlay.".into(),
            );
            return None;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|composition| composition.track_is_locked(&track_id))
        {
            self.error = Some("La piste sélectionnée est verrouillée.".into());
            return None;
        }
        let active = self.active.as_ref()?;
        let start_us = self.playhead_us.min(active.duration_us()).max(0);
        let remaining = active.duration_us().saturating_sub(start_us);
        let duration_us = if remaining > 0 {
            DEFAULT_TEXT_DURATION_US.min(remaining)
        } else {
            DEFAULT_TEXT_DURATION_US
        };
        self.snapshot_undo();
        let clip_id = uuid::Uuid::new_v4().to_string();
        self.active.as_mut()?.text_clips.push(TextClip {
            clip_id: clip_id.clone(),
            track_id,
            start_us,
            duration_us,
            text: "Votre texte".into(),
            font_size_px: 72.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
        });
        self.selected_clip_id = Some(clip_id.clone());
        self.mark_changed();
        Some(clip_id)
    }

    pub fn add_audio_clip(
        &mut self,
        asset: &CompositionAsset,
        kind: AudioClipKind,
    ) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if asset.kind != CompositionAssetKind::Audio {
            return None;
        }
        let track_id = self.active_track_id()?;
        if self
            .active
            .as_ref()
            .is_some_and(|composition| track_has_narrative_sequence(composition, &track_id))
        {
            self.error = Some(
                "Ce calque porte une séquence narrative; sélectionne ou crée un calque libre pour l’audio.".into(),
            );
            return None;
        }
        if self
            .active
            .as_ref()
            .is_some_and(|composition| composition.track_is_locked(&track_id))
        {
            self.error = Some("La piste sélectionnée est verrouillée.".into());
            return None;
        }
        self.snapshot_undo();
        let clip_id = uuid::Uuid::new_v4().to_string();
        let audio = AudioClip {
            clip_id: clip_id.clone(),
            asset_id: asset.asset_id.clone(),
            track_id,
            kind,
            start_us: self.playhead_us.max(0),
            source_in_us: 0,
            duration_us: asset.duration_us,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
        };
        self.active.as_mut()?.audio_clips.push(audio);
        self.selected_clip_id = Some(clip_id.clone());
        self.mark_changed();
        Some(clip_id)
    }

    pub fn can_split_selected(&self) -> bool {
        let Some(id) = self.selected_clip_id.as_deref() else {
            return false;
        };
        if self.selected_clip_track_is_locked() {
            return false;
        }
        self.active.as_ref().is_some_and(|c| {
            c.video_clips
                .iter()
                .map(|v| (&v.clip_id, v.start_us, v.duration_us))
                .chain(
                    c.image_clips
                        .iter()
                        .map(|v| (&v.clip_id, v.start_us, v.duration_us)),
                )
                .chain(
                    c.text_clips
                        .iter()
                        .map(|v| (&v.clip_id, v.start_us, v.duration_us)),
                )
                .chain(
                    c.audio_clips
                        .iter()
                        .map(|v| (&v.clip_id, v.start_us, v.duration_us)),
                )
                .any(|(clip_id, start, duration)| {
                    clip_id == id && self.playhead_us > start && self.playhead_us < start + duration
                })
        })
    }

    pub fn apply_edit(&mut self, edit: TimelineEdit) -> bool {
        self.apply_edits(&[edit])
    }

    /// Commits the A/B timeline transformation as one undoable composition edit.
    pub fn assemble_video_ab(&mut self, clip_a_id: &str, clip_b_id: &str) -> bool {
        if self.read_only() {
            self.reject_read_only_edit();
            return false;
        }
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let result = match updated.assemble_video_ab(clip_a_id, clip_b_id) {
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
        let Some(clip_id) = self.selected_clip_id.clone() else {
            return false;
        };
        self.apply_edit(TimelineEdit::Split {
            clip_id,
            at_us: self.playhead_us,
        })
    }

    pub fn remove_selected(&mut self) -> bool {
        self.remove_selected_with_ripple(false)
    }

    pub fn remove_selected_with_ripple(&mut self, ripple: bool) -> bool {
        let Some(clip_id) = self.selected_clip_id.clone() else {
            return false;
        };
        self.apply_edit(TimelineEdit::Delete { clip_id, ripple })
    }

    pub fn select_clip(&mut self, clip_id: Option<String>) {
        self.selected_clip_id = clip_id;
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
        self.timeline_tools.cancel_link();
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
        if self.file_dialog_rx.is_some() || self.import_rx.is_some() {
            self.error = Some("Attends la fin de l’import en cours avant d’enregistrer.".into());
            return;
        }
        let Some(composition) = &self.active else {
            self.error = Some("Ouvre un montage avant d’enregistrer une voix off.".into());
            return;
        };
        let track_id = self
            .active_track_id()
            .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
        if track_has_narrative_sequence(composition, &track_id) {
            self.error = Some(
                "Ce calque porte une séquence narrative; crée un calque libre pour enregistrer la voix off.".into(),
            );
            return;
        }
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

    pub fn add_track(&mut self) -> Option<String> {
        if self.read_only() {
            self.reject_read_only_edit();
            return None;
        }
        if self.active.as_ref().is_none_or(|composition| {
            composition.tracks.len() >= crate::editing_studio::composition::MAX_COMPOSITION_TRACKS
        }) {
            return None;
        }
        self.snapshot_undo();
        let track_id = self.active.as_mut()?.add_track()?;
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

    pub fn preview_asset_drop(
        &self,
        asset_id: &str,
        target_track_id: Option<&str>,
        requested_start_us: i64,
    ) -> Option<(i64, i64)> {
        let composition = self.active.as_ref()?;
        let asset = composition.asset(asset_id)?;
        if target_track_id.is_some_and(|track_id| composition.track_is_locked(track_id)) {
            return None;
        }
        if target_track_id
            .is_some_and(|track_id| track_has_narrative_sequence(composition, track_id))
        {
            return None;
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
        let start_us = if asset.kind == CompositionAssetKind::Video {
            if let Some(track_id) = target_track_id {
                let same_track_clips = composition
                    .video_clips
                    .iter()
                    .filter(|clip| clip.track_id == track_id)
                    .cloned()
                    .collect::<Vec<_>>();
                nearest_video_start(&same_track_clips, start_us, duration_us)?
            } else {
                start_us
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
        let creates_track = target_track_id.is_none();
        if let Some(track_id) = target_track_id
            && composition.track_index(track_id).is_none()
        {
            return false;
        }
        if target_track_id
            .is_some_and(|track_id| track_has_narrative_sequence(composition, track_id))
        {
            self.error = Some(
                "Ce calque est réservé à sa séquence narrative; dépose le média sur un calque libre.".into(),
            );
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
            self.error = Some("La composition a atteint sa limite de 32 pistes.".into());
            return false;
        }
        let (fps_num, fps_den) = asset_drop_frame_rate(composition, &asset);
        let snapped_start_us = snap_to_frame(requested_start_us.max(0), fps_num, fps_den);
        let Some((start_us, clip_duration_us)) =
            self.preview_asset_drop(asset_id, target_track_id, requested_start_us)
        else {
            if asset.kind == CompositionAssetKind::Video {
                self.error = Some(
                    "Aucun espace libre ne peut accueillir cette vidéo dans les six heures autorisées.".into(),
                );
            }
            return false;
        };
        let video_shifted = asset.kind == CompositionAssetKind::Video
            && target_track_id.is_some()
            && start_us != snapped_start_us;
        if clip_duration_us <= 0 {
            return false;
        }

        self.snapshot_undo();
        let clip_id = uuid::Uuid::new_v4().to_string();
        let track_id = if let Some(track_id) = target_track_id {
            track_id.to_owned()
        } else if let Some(track_id) = self.active.as_mut().and_then(Composition::add_track) {
            track_id
        } else {
            self.undo.pop();
            self.error = Some("La composition a atteint sa limite de 32 pistes.".into());
            return false;
        };
        if let Some(composition) = &mut self.active {
            match asset.kind {
                CompositionAssetKind::Image => {
                    if composition.video_clips.is_empty() && composition.image_clips.is_empty() {
                        (composition.width, composition.height) =
                            crate::editing_studio::composition_canvas_size(
                                asset.width,
                                asset.height,
                            );
                    }
                    composition.image_clips.push(ImageClip {
                        clip_id: clip_id.clone(),
                        asset_id: asset.asset_id,
                        track_id: track_id.clone(),
                        start_us,
                        duration_us: clip_duration_us,
                    });
                }
                CompositionAssetKind::Video => {
                    if composition.video_clips.is_empty() && composition.image_clips.is_empty() {
                        (composition.width, composition.height) =
                            crate::editing_studio::composition_canvas_size(
                                asset.width,
                                asset.height,
                            );
                        (composition.fps_num, composition.fps_den) =
                            crate::editing_studio::composition_frame_rate(
                                asset.fps_num,
                                asset.fps_den,
                            );
                    }
                    composition.video_clips.push(VideoClip {
                        clip_id: clip_id.clone(),
                        asset_id: asset.asset_id,
                        track_id: track_id.clone(),
                        start_us,
                        source_in_us: 0,
                        duration_us: clip_duration_us,
                    });
                }
                CompositionAssetKind::Audio => composition.audio_clips.push(AudioClip {
                    clip_id: clip_id.clone(),
                    asset_id: asset.asset_id,
                    track_id: track_id.clone(),
                    kind: AudioClipKind::Voiceover,
                    start_us,
                    source_in_us: 0,
                    duration_us: clip_duration_us,
                    gain: 1.0,
                    fade_in_us: 0,
                    fade_out_us: 0,
                    narration_text: String::new(),
                }),
            }
        }
        self.selected_track_id = Some(track_id);
        self.selected_clip_id = Some(clip_id);
        self.mark_changed();
        self.notice = Some(if video_shifted {
            "La vidéo chevauchait un clip existant; elle a été placée au créneau libre le plus proche.".into()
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

    pub fn begin_timeline_drag(&mut self, clip_id: &str, mode: TimelineDragMode) {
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
            active
                .linked_clip_group(clip_id)
                .into_iter()
                .flat_map(|group| group.iter())
                .filter(|member| member.as_str() != clip_id)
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
        self.selected_clip_id = Some(clip_id.to_owned());
        self.timeline_drag = Some(TimelineDrag {
            clip_id: clip_id.to_owned(),
            mode,
            original,
            linked_originals,
        });
    }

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
            snap_timeline_drag_delta(active, &drag, delta_us, playhead_us, snap_tolerance_us)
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
                    if let Some(clip) = active
                        .text_clips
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
            }
        }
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
                .audio_clips
                .iter_mut()
                .find(|clip| clip.clip_id == drag.clip_id)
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
        if self.timeline_drag.take().is_none() {
            return;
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

    pub fn cancel_timeline_drag(&mut self) {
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
        if self.media_import_pending() {
            self.error = Some("Attends la fin de l’enregistrement ou de l’import en cours.".into());
            return;
        }
        if let (Some(composition), Some(track_id)) = (self.active.as_ref(), self.active_track_id())
            && composition.track_is_locked(&track_id)
        {
            self.error = Some("La piste sélectionnée est verrouillée.".into());
            return;
        }
        if let (Some(composition), Some(track_id)) = (self.active.as_ref(), self.active_track_id())
            && track_has_narrative_sequence(composition, &track_id)
        {
            self.error = Some(
                "Ce calque porte une séquence narrative; sélectionne un calque libre pour importer un overlay.".into(),
            );
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.file_dialog_rx = Some(rx);
        self.file_dialog_intent = Some(intent);
        self.file_dialog_track_id = self.active_track_id();
        let ctx = ctx.clone();
        let spawned = thread::Builder::new()
            .name("studio-composition-file-dialog".into())
            .spawn(move || {
                let dialog = rfd::FileDialog::new().set_title(match intent {
                    ImportIntent::Image => "Ajouter une image fixe au montage",
                    ImportIntent::Video => "Ajouter une vidéo au montage",
                    ImportIntent::Audio(_) => "Ajouter un média audio au montage",
                });
                let picked = match intent {
                    ImportIntent::Image => dialog
                        .add_filter("Images fixes", &["jpg", "jpeg", "png", "webp"])
                        .pick_file(),
                    ImportIntent::Video => {
                        dialog.add_filter("Vidéo MP4 H.264", &["mp4"]).pick_file()
                    }
                    ImportIntent::Audio(_) => dialog
                        .add_filter(
                            "Audio",
                            &["aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"],
                        )
                        .pick_file(),
                };
                let _ = tx.send(picked);
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.file_dialog_rx = None;
            self.file_dialog_intent = None;
            self.file_dialog_track_id = None;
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
            Ok(path) => {
                let intent = self.file_dialog_intent.take();
                let target_track_id = self.file_dialog_track_id.take();
                self.file_dialog_rx = None;
                if let (Some(path), Some(intent)) = (path, intent) {
                    if self.active.is_none() {
                        self.set_active(
                            Composition::blank(&self.project_id, "Montage sans titre"),
                            false,
                        );
                    }
                    self.start_asset_import_at(path, intent, None, target_track_id, false, ctx);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.file_dialog_rx = None;
                self.file_dialog_intent = None;
                self.file_dialog_track_id = None;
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
        ctx: &egui::Context,
    ) {
        let Some(composition) = self.active.as_ref() else {
            if delete_source_after_import {
                let _ = std::fs::remove_file(path);
            }
            return;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let worker_project_id = project_id.clone();
        let worker_composition_id = composition_id.clone();
        let kind = match intent {
            ImportIntent::Image => CompositionAssetKind::Image,
            ImportIntent::Video => CompositionAssetKind::Video,
            ImportIntent::Audio(_) => CompositionAssetKind::Audio,
        };
        let (tx, rx) = mpsc::channel();
        self.import_rx = Some(rx);
        let ctx = ctx.clone();
        let cleanup_path = path.clone();
        let spawned = thread::Builder::new()
            .name("studio-composition-media-import".into())
            .spawn(move || {
                let result = import_composition_asset(
                    &worker_project_id,
                    &worker_composition_id,
                    &path,
                    kind,
                );
                if delete_source_after_import {
                    let _ = std::fs::remove_file(&path);
                }
                let _ = tx.send(AssetImportMessage {
                    project_id,
                    composition_id,
                    intent,
                    insert_start_us,
                    target_track_id,
                    result,
                });
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.import_rx = None;
            if delete_source_after_import {
                let _ = std::fs::remove_file(cleanup_path);
            }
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
                if message.project_id == self.project_id
                    && self
                        .active
                        .as_ref()
                        .is_some_and(|active| active.composition_id == message.composition_id)
                {
                    match message.result {
                        Ok(asset) => {
                            let video_start_us = if matches!(message.intent, ImportIntent::Video) {
                                let start = self.active.as_ref().and_then(|active| {
                                    video_insert_start(
                                        &active.video_clips,
                                        self.playhead_us,
                                        asset.duration_us,
                                    )
                                });
                                if start.is_none() {
                                    self.error = Some(
                                        "Aucun espace libre ne peut accueillir cette vidéo dans les six heures autorisées.".into(),
                                    );
                                    remove_imported_asset(asset);
                                    ctx.request_repaint();
                                    return;
                                }
                                start
                            } else {
                                None
                            };
                            let playhead_us =
                                message.insert_start_us.unwrap_or(self.playhead_us).clamp(
                                    0,
                                    crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US
                                        .saturating_sub(1),
                                );
                            let track_id = message
                                .target_track_id
                                .unwrap_or_else(|| DEFAULT_TRACK_ID.to_owned());
                            let target_status = self.active.as_ref().map(|composition| {
                                (
                                    composition.track_index(&track_id).is_some(),
                                    composition.track_is_locked(&track_id),
                                    track_has_narrative_sequence(composition, &track_id),
                                )
                            });
                            if !target_status.is_some_and(|(exists, _, _)| exists) {
                                self.error = Some(
                                    "La piste ciblée n’existe plus; le média n’a pas été ajouté."
                                        .into(),
                                );
                                remove_imported_asset(asset);
                                ctx.request_repaint();
                                return;
                            }
                            if target_status.is_some_and(|(_, locked, _)| locked) {
                                self.error = Some("La piste ciblée est verrouillée.".into());
                                remove_imported_asset(asset);
                                ctx.request_repaint();
                                return;
                            }
                            if target_status.is_some_and(|(_, _, narrative)| narrative) {
                                self.error = Some(
                                    "Le calque ciblé porte une séquence narrative; le média n’a pas été ajouté.".into(),
                                );
                                remove_imported_asset(asset);
                                ctx.request_repaint();
                                return;
                            }
                            self.snapshot_undo();
                            let selected_clip_id = match message.intent {
                                ImportIntent::Image => {
                                    let maximum_duration_us =
                                        crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;
                                    let frame_duration_us =
                                        self.active.as_ref().map_or(33_334, |active| {
                                            let fps_num = i64::from(active.fps_num.max(1));
                                            let fps_den = i64::from(active.fps_den.max(1));
                                            (1_000_000_i64
                                                .saturating_mul(fps_den)
                                                .saturating_add(fps_num - 1)
                                                / fps_num)
                                                .clamp(1, maximum_duration_us)
                                        });
                                    let image_duration_us = DEFAULT_IMAGE_DURATION_US
                                        .max(frame_duration_us)
                                        .min(maximum_duration_us);
                                    let requested_start_us =
                                        playhead_us.min(maximum_duration_us.saturating_sub(1));
                                    let remaining_us =
                                        maximum_duration_us.saturating_sub(requested_start_us);
                                    let (image_start_us, image_duration_us) = if remaining_us
                                        >= frame_duration_us
                                    {
                                        (requested_start_us, image_duration_us.min(remaining_us))
                                    } else {
                                        (
                                            maximum_duration_us.saturating_sub(frame_duration_us),
                                            frame_duration_us,
                                        )
                                    };
                                    let clip_id = uuid::Uuid::new_v4().to_string();
                                    if let Some(active) = &mut self.active {
                                        active.assets.push(asset.clone());
                                        if active.video_clips.is_empty()
                                            && active.image_clips.is_empty()
                                        {
                                            (active.width, active.height) =
                                                crate::editing_studio::composition_canvas_size(
                                                    asset.width,
                                                    asset.height,
                                                );
                                        }
                                        active.image_clips.push(ImageClip {
                                            clip_id: clip_id.clone(),
                                            asset_id: asset.asset_id,
                                            track_id,
                                            start_us: image_start_us,
                                            duration_us: image_duration_us,
                                        });
                                    }
                                    clip_id
                                }
                                ImportIntent::Video => {
                                    let clip_id = uuid::Uuid::new_v4().to_string();
                                    if let Some(active) = &mut self.active {
                                        active.assets.push(asset.clone());
                                        if active.video_clips.is_empty()
                                            && active.image_clips.is_empty()
                                        {
                                            (active.width, active.height) =
                                                crate::editing_studio::composition_canvas_size(
                                                    asset.width,
                                                    asset.height,
                                                );
                                        }
                                        if active.video_clips.is_empty() {
                                            (active.fps_num, active.fps_den) =
                                                crate::editing_studio::composition_frame_rate(
                                                    asset.fps_num,
                                                    asset.fps_den,
                                                );
                                        }
                                        active.video_clips.push(crate::editing_studio::VideoClip {
                                            clip_id: clip_id.clone(),
                                            asset_id: asset.asset_id,
                                            track_id,
                                            start_us: video_start_us.unwrap_or(playhead_us),
                                            source_in_us: 0,
                                            duration_us: asset.duration_us,
                                        });
                                    }
                                    clip_id
                                }
                                ImportIntent::Audio(kind) => {
                                    let clip_id = uuid::Uuid::new_v4().to_string();
                                    if let Some(active) = &mut self.active {
                                        active.assets.push(asset.clone());
                                        active.audio_clips.push(AudioClip {
                                            clip_id: clip_id.clone(),
                                            asset_id: asset.asset_id,
                                            track_id,
                                            kind,
                                            start_us: playhead_us,
                                            source_in_us: 0,
                                            duration_us: asset.duration_us,
                                            gain: 1.0,
                                            fade_in_us: 0,
                                            fade_out_us: 0,
                                            narration_text: String::new(),
                                        });
                                    }
                                    clip_id
                                }
                            };
                            self.selected_clip_id = Some(selected_clip_id);
                            self.mark_changed();
                            self.notice = Some(
                                if video_start_us.is_some_and(|start| start != playhead_us) {
                                    "La vidéo chevauchait un clip existant; elle a été placée juste après lui.".into()
                                } else {
                                    "Média ajouté au montage".into()
                                },
                            );
                        }
                        Err(error) => self.error = Some(error),
                    }
                } else if let Ok(asset) = message.result {
                    let path = PathBuf::from(asset.path);
                    let waveform = asset.waveform_path.map(PathBuf::from);
                    thread::spawn(move || {
                        let _ = std::fs::remove_file(path);
                        if let Some(waveform) = waveform {
                            let _ = std::fs::remove_file(waveform);
                        }
                    });
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.import_rx = None;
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
        self.cancel_track_rename();
        self.active = composition;
        self.selected_clip_id = None;
        self.selected_track_id = self
            .active
            .as_ref()
            .and_then(|composition| composition.tracks.first())
            .map(|track| track.track_id.clone());
        self.playhead_us = 0;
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
            self.waveform_textures.clear();
            self.waveform_attempted.clear();
        }
        self.video_preview_rx = None;
        self.waveform_rx = None;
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
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
                .map(TimelineClipData::Audio)
        })
}

fn timeline_clip_track_id(clip: &TimelineClipData) -> &str {
    match clip {
        TimelineClipData::Video(clip) => &clip.track_id,
        TimelineClipData::Image(clip) => &clip.track_id,
        TimelineClipData::Text(clip) => &clip.track_id,
        TimelineClipData::Audio(clip) => &clip.track_id,
    }
}

fn timeline_clip_id(clip: &TimelineClipData) -> &str {
    match clip {
        TimelineClipData::Video(clip) => &clip.clip_id,
        TimelineClipData::Image(clip) => &clip.clip_id,
        TimelineClipData::Text(clip) => &clip.clip_id,
        TimelineClipData::Audio(clip) => &clip.clip_id,
    }
}

fn timeline_clip_bounds(clip: &TimelineClipData) -> (i64, i64) {
    match clip {
        TimelineClipData::Video(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Image(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Text(clip) => (clip.start_us, clip.duration_us),
        TimelineClipData::Audio(clip) => (clip.start_us, clip.duration_us),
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

fn track_has_narrative_sequence(composition: &Composition, track_id: &str) -> bool {
    composition.sequences.iter().any(|sequence| {
        sequence.clip_ids.iter().any(|clip_id| {
            composition
                .clip_timing_on_track(clip_id)
                .is_some_and(|(_, _, sequence_track_id)| sequence_track_id == track_id)
        })
    })
}

fn snap_timeline_drag_delta(
    composition: &Composition,
    drag: &TimelineDrag,
    delta_us: i64,
    playhead_us: i64,
    tolerance_us: i64,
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
    let mut dragged_ids = drag
        .linked_originals
        .iter()
        .map(|clip| timeline_clip_id(clip).to_owned())
        .collect::<HashSet<_>>();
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
            .audio_clips
            .iter_mut()
            .find(|clip| clip.clip_id == clip_id)
        {
            clip.start_us = new_start_us;
        }
    }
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
    fn set_timeline_values(&mut self, start_us: i64, source_in_us: i64, duration_us: i64);
}

impl TimelineMutableClip for VideoClip {
    fn set_timeline_values(&mut self, start_us: i64, source_in_us: i64, duration_us: i64) {
        self.start_us = start_us;
        self.source_in_us = source_in_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for TextClip {
    fn set_timeline_values(&mut self, start_us: i64, _source_in_us: i64, duration_us: i64) {
        self.start_us = start_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for AudioClip {
    fn set_timeline_values(&mut self, start_us: i64, source_in_us: i64, duration_us: i64) {
        self.start_us = start_us;
        self.source_in_us = source_in_us;
        self.duration_us = duration_us;
    }
}

impl TimelineMutableClip for ImageClip {
    fn set_timeline_values(&mut self, start_us: i64, _source_in_us: i64, duration_us: i64) {
        self.start_us = start_us;
        self.duration_us = duration_us;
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
    clip.set_timeline_values(start_us, source_in_us, duration_us);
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
            clip.set_timeline_values(start_us, original.source_in_us, original.duration_us);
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
            clip.set_timeline_values(original.start_us, original.source_in_us, duration_us);
            true
        }
    }
}

fn nearest_video_start(clips: &[VideoClip], requested_us: i64, duration_us: i64) -> Option<i64> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us);
    let requested_us = requested_us.clamp(0, maximum_start);
    let mut candidates = vec![requested_us, 0, maximum_start];
    for clip in clips {
        candidates.push(
            clip.start_us
                .saturating_sub(duration_us)
                .clamp(0, maximum_start),
        );
        candidates.push(
            clip.start_us
                .saturating_add(clip.duration_us)
                .clamp(0, maximum_start),
        );
    }
    candidates.sort_unstable();
    candidates.dedup();
    candidates
        .into_iter()
        .filter(|start_us| {
            clips.iter().all(|clip| {
                let end_us = clip.start_us.saturating_add(clip.duration_us);
                *start_us >= end_us || start_us.saturating_add(duration_us) <= clip.start_us
            })
        })
        .min_by_key(|start_us| (start_us.abs_diff(requested_us), *start_us))
}

fn video_insert_start(clips: &[VideoClip], requested_us: i64, duration_us: i64) -> Option<i64> {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    if duration_us <= 0 || duration_us > MAX_COMPOSITION_DURATION_US {
        return None;
    }
    let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(duration_us);
    let mut candidate = requested_us.clamp(0, maximum_start);
    let mut ordered = clips.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|clip| (clip.start_us, clip.duration_us));
    for clip in ordered {
        let end_us = clip.start_us.saturating_add(clip.duration_us);
        if end_us <= candidate {
            continue;
        }
        if candidate.saturating_add(duration_us) <= clip.start_us {
            return Some(candidate);
        }
        candidate = end_us;
        if candidate > maximum_start {
            return None;
        }
    }
    (candidate <= maximum_start).then_some(candidate)
}

fn remove_imported_asset(asset: CompositionAsset) {
    let path = PathBuf::from(asset.path);
    let waveform = asset.waveform_path.map(PathBuf::from);
    thread::spawn(move || {
        let _ = std::fs::remove_file(path);
        if let Some(waveform) = waveform {
            let _ = std::fs::remove_file(waveform);
        }
    });
}

fn read_waveform_preview(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    const MAX_WAVEFORM_BYTES: u64 = 8 * 1024 * 1024;
    let studio_root = crate::desktop_data::root()?
        .join("editing-studio")
        .canonicalize()
        .map_err(|error| format!("Le dossier des médias du Studio est inaccessible : {error}"))?;
    let path = path
        .canonicalize()
        .map_err(|error| format!("La forme d’onde est inaccessible : {error}"))?;
    if !path.is_file() || !path.starts_with(&studio_root) {
        return Err("La forme d’onde se trouve hors du dossier Desktop du Studio.".into());
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Impossible de vérifier la forme d’onde : {error}"))?;
    if metadata.len() > MAX_WAVEFORM_BYTES {
        return Err("La forme d’onde dépasse la limite de 8 Mio.".into());
    }
    let bytes = std::fs::read(&path)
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
    let studio_root = crate::desktop_data::root()?
        .join("editing-studio")
        .canonicalize()
        .map_err(|error| format!("Le dossier des médias du Studio est inaccessible : {error}"))?;
    let path = path
        .canonicalize()
        .map_err(|error| format!("Le média vidéo est inaccessible : {error}"))?;
    if !path.is_file() || !path.starts_with(&studio_root) {
        return Err("Le média vidéo se trouve hors du dossier Desktop du Studio.".into());
    }
    let bytes = crate::editing_studio::extract_frame_png(&path, frame_index)?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| format!("La vignette vidéo est illisible : {error}"))?
        .thumbnail(320, 180)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

fn read_image_preview(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    let studio_root = crate::desktop_data::root()?
        .join("editing-studio")
        .canonicalize()
        .map_err(|error| format!("Le dossier des médias du Studio est inaccessible : {error}"))?;
    let path = path
        .canonicalize()
        .map_err(|error| format!("Le média image est inaccessible : {error}"))?;
    if !path.is_file() || !path.starts_with(&studio_root) {
        return Err("Le média image se trouve hors du dossier Desktop du Studio.".into());
    }
    let image = image::open(&path)
        .map_err(|error| format!("La vignette image est illisible : {error}"))?
        .thumbnail(320, 180)
        .to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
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
mod tests {
    use super::*;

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
        });
        editor.project_id = "project".into();
        editor.set_active_after_load(Some(original.clone()));
        editor.selected_clip_id = Some("text".into());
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
        editor.sync_rx = Some((editor.edit_revision, rx));
        editor.poll_external_compositions(&egui::Context::default());
        assert_eq!(editor.active.as_ref().unwrap().revision, 2);
        assert_eq!(editor.playhead_us, 2_000_000);
        assert_eq!(editor.selected_clip_id.as_deref(), Some("text"));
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
        editor.sync_rx = Some((editor.edit_revision, rx));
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
}
