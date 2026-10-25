use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;

use crate::editing_studio::{
    AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, StudioStore,
    TextAlignment, TextClip, TimelineEdit, Version, VideoClip, import_composition_asset,
};

const MAX_UNDO_STEPS: usize = 100;
const DEFAULT_TEXT_DURATION_US: i64 = 3_000_000;

pub struct CompositionEditorState {
    pub project_id: String,
    pub compositions: Vec<Composition>,
    pub active: Option<Composition>,
    pub selected_clip_id: Option<String>,
    pub playhead_us: i64,
    pub dirty: bool,
    pub saving: bool,
    pub loading: bool,
    pub load_failed: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    edit_revision: u64,
    loaded_project_id: String,
    load_rx: Option<Receiver<CompositionLoadMessage>>,
    save_rx: Option<Receiver<CompositionSaveMessage>>,
    file_dialog_rx: Option<Receiver<Option<PathBuf>>>,
    file_dialog_intent: Option<ImportIntent>,
    import_rx: Option<Receiver<AssetImportMessage>>,
    saving_revision: Option<u64>,
    undo: Vec<Composition>,
    redo: Vec<Composition>,
    undo_edit_deadline: Option<Instant>,
    undo_edit_key: Option<String>,
    timeline_drag: Option<TimelineDrag>,
    waveform_textures: HashMap<String, egui::TextureHandle>,
    waveform_attempted: HashSet<String>,
    waveform_rx: Option<Receiver<WaveformPreviewMessage>>,
    sync_rx: Option<(u64, Receiver<CompositionLoadMessage>)>,
    sync_at: Instant,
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
}

#[derive(Clone)]
enum TimelineClipData {
    Video(VideoClip),
    Text(TextClip),
    Audio(AudioClip),
}

struct WaveformPreviewMessage {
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
    Video,
    Audio(AudioClipKind),
}

struct AssetImportMessage {
    project_id: String,
    composition_id: String,
    intent: ImportIntent,
    result: Result<CompositionAsset, String>,
}

impl Default for CompositionEditorState {
    fn default() -> Self {
        Self {
            project_id: String::new(),
            compositions: Vec::new(),
            active: None,
            selected_clip_id: None,
            playhead_us: 0,
            dirty: false,
            saving: false,
            loading: false,
            load_failed: false,
            error: None,
            notice: None,
            edit_revision: 0,
            loaded_project_id: String::new(),
            load_rx: None,
            save_rx: None,
            file_dialog_rx: None,
            file_dialog_intent: None,
            import_rx: None,
            saving_revision: None,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_edit_deadline: None,
            undo_edit_key: None,
            timeline_drag: None,
            waveform_textures: HashMap::new(),
            waveform_attempted: HashSet::new(),
            waveform_rx: None,
            sync_rx: None,
            sync_at: Instant::now(),
        }
    }
}

impl CompositionEditorState {
    pub fn media_import_pending(&self) -> bool {
        self.file_dialog_rx.is_some() || self.import_rx.is_some()
    }

    pub fn ensure_loaded(&mut self, project_id: &str, ctx: &egui::Context) {
        if self.project_id != project_id {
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
        self.project_id = project_id.to_owned();
        self.compositions.clear();
        self.active = None;
        self.selected_clip_id = None;
        self.playhead_us = 0;
        self.dirty = false;
        self.saving = false;
        self.loading = false;
        self.load_failed = false;
        self.error = None;
        self.notice = None;
        self.edit_revision = 0;
        self.loaded_project_id.clear();
        self.load_rx = None;
        self.save_rx = None;
        self.file_dialog_rx = None;
        self.file_dialog_intent = None;
        self.import_rx = None;
        self.saving_revision = None;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        self.timeline_drag = None;
        self.waveform_textures.clear();
        self.waveform_attempted.clear();
        self.waveform_rx = None;
        self.sync_rx = None;
        self.sync_at = Instant::now();
    }

    pub fn prepare_project_change(&mut self) -> Result<(), String> {
        if self.dirty {
            self.start_save();
            return Err("Le montage est en cours de sauvegarde. Attends sa confirmation avant de changer de projet.".into());
        }
        if self.saving {
            return Err("Le montage est encore en cours de sauvegarde. Attends sa confirmation avant de changer de projet.".into());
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
        self.poll_waveform(ctx);
        self.poll_file_dialog(ctx);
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
                                self.compositions = compositions;
                                let first = self.compositions.first().cloned();
                                self.set_active_after_load(first);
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
        if self.dirty && !self.saving {
            self.error = None;
            self.start_save();
        }
    }

    pub fn request_video_import(&mut self, ctx: &egui::Context) {
        self.request_file_import(ImportIntent::Video, ctx);
    }

    pub fn request_audio_import(&mut self, kind: AudioClipKind, ctx: &egui::Context) {
        self.request_file_import(ImportIntent::Audio(kind), ctx);
    }

    pub fn create_blank(&mut self, project_id: &str) {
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
        if self.dirty || self.saving || self.file_dialog_rx.is_some() || self.import_rx.is_some() {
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

    pub fn set_active(&mut self, composition: Composition, persist: bool) {
        self.selected_clip_id = None;
        self.playhead_us = 0;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
        self.active = Some(composition.clone());
        if !self
            .compositions
            .iter()
            .any(|item| item.composition_id == composition.composition_id)
        {
            self.compositions.insert(0, composition);
        }
        self.dirty = persist;
        self.error = None;
        self.edit_revision = self.edit_revision.wrapping_add(1);
        if persist {
            self.start_save();
        }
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
        let Some(selected_id) = self.selected_clip_id.as_deref() else {
            return;
        };
        let exists = self.active.as_ref().is_some_and(|composition| {
            composition
                .video_clips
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
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn mark_changed(&mut self) {
        let Some(active) = &mut self.active else {
            return;
        };
        active.updated_at_ms = now_ms();
        self.dirty = true;
        self.error = None;
        self.edit_revision = self.edit_revision.wrapping_add(1);
        self.start_save();
    }

    pub fn add_text_clip(&mut self) -> Option<String> {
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
        if asset.kind != CompositionAssetKind::Audio {
            return None;
        }
        self.snapshot_undo();
        let clip_id = uuid::Uuid::new_v4().to_string();
        let audio = AudioClip {
            clip_id: clip_id.clone(),
            asset_id: asset.asset_id.clone(),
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
        self.active.as_ref().is_some_and(|c| {
            c.video_clips
                .iter()
                .map(|v| (&v.clip_id, v.start_us, v.duration_us))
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

    pub fn apply_edits(&mut self, edits: &[TimelineEdit]) -> bool {
        let Some(mut updated) = self.active.clone() else {
            return false;
        };
        let mut selected = self.selected_clip_id.clone();
        for edit in edits {
            match updated.apply_timeline_edit(edit) {
                Ok(id) => selected = id,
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

    pub fn set_playhead_us(&mut self, playhead_us: i64) {
        let duration_us = self.active.as_ref().map_or(0, Composition::duration_us);
        self.playhead_us = playhead_us.clamp(0, duration_us.max(0));
    }

    pub fn begin_timeline_drag(&mut self, clip_id: &str, mode: TimelineDragMode) {
        let Some(active) = &self.active else { return };
        let original = active
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == clip_id)
            .cloned()
            .map(TimelineClipData::Video)
            .or_else(|| {
                active
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .cloned()
                    .map(TimelineClipData::Text)
            })
            .or_else(|| {
                active
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == clip_id)
                    .cloned()
                    .map(TimelineClipData::Audio)
            });
        let Some(original) = original else { return };
        self.snapshot_undo();
        self.selected_clip_id = Some(clip_id.to_owned());
        self.timeline_drag = Some(TimelineDrag {
            clip_id: clip_id.to_owned(),
            mode,
            original,
        });
    }

    pub fn update_timeline_drag(&mut self, delta_us: i64) {
        let delta_us = self.active.as_ref().map_or(delta_us, |c| {
            let frames = (delta_us as f64 * c.fps_num as f64
                / (1_000_000.0 * c.fps_den.max(1) as f64))
                .round();
            (frames * 1_000_000.0 * c.fps_den.max(1) as f64 / c.fps_num.max(1) as f64).round()
                as i64
        });
        let Some(drag) = self.timeline_drag.as_ref().map(|drag| TimelineDrag {
            clip_id: drag.clip_id.clone(),
            mode: drag.mode,
            original: drag.original.clone(),
        }) else {
            return;
        };
        let Some(active) = &mut self.active else {
            return;
        };
        match &drag.original {
            TimelineClipData::Video(original) => {
                let other_clips = active
                    .video_clips
                    .iter()
                    .filter(|clip| clip.clip_id != drag.clip_id)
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
                    apply_video_timeline_change(
                        clip,
                        original,
                        &other_clips,
                        drag.mode,
                        delta_us,
                        source_duration_us,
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
                    );
                    clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
                    clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
                }
            }
        }
        active.updated_at_ms = now_ms();
        self.dirty = true;
        self.error = None;
        self.edit_revision = self.edit_revision.wrapping_add(1);
    }

    pub fn finish_timeline_drag(&mut self) {
        self.timeline_drag = None;
        if self.dirty && !self.saving {
            self.start_save();
        }
    }

    pub fn waveform_texture(&self, asset_id: &str) -> Option<&egui::TextureHandle> {
        self.waveform_textures.get(asset_id)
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
        if self.file_dialog_rx.is_some() || self.import_rx.is_some() {
            return;
        }
        if self.project_id.trim().is_empty() {
            self.error = Some("Sélectionne un projet avant d’importer un média.".into());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.file_dialog_rx = Some(rx);
        self.file_dialog_intent = Some(intent);
        let ctx = ctx.clone();
        let spawned = thread::Builder::new()
            .name("studio-composition-file-dialog".into())
            .spawn(move || {
                let dialog = rfd::FileDialog::new().set_title(match intent {
                    ImportIntent::Video => "Ajouter une vidéo au montage",
                    ImportIntent::Audio(_) => "Ajouter un média audio au montage",
                });
                let picked = match intent {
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
                self.file_dialog_rx = None;
                if let (Some(path), Some(intent)) = (path, intent) {
                    if self.active.is_none() {
                        self.set_active(
                            Composition::blank(&self.project_id, "Montage sans titre"),
                            false,
                        );
                    }
                    self.start_asset_import(path, intent, ctx);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.file_dialog_rx = None;
                self.file_dialog_intent = None;
                self.error = Some("Le sélecteur de médias s’est interrompu.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
        }
    }

    fn start_asset_import(&mut self, path: PathBuf, intent: ImportIntent, ctx: &egui::Context) {
        let Some(composition) = self.active.as_ref() else {
            return;
        };
        let project_id = self.project_id.clone();
        let composition_id = composition.composition_id.clone();
        let worker_project_id = project_id.clone();
        let worker_composition_id = composition_id.clone();
        let kind = match intent {
            ImportIntent::Video => CompositionAssetKind::Video,
            ImportIntent::Audio(_) => CompositionAssetKind::Audio,
        };
        let (tx, rx) = mpsc::channel();
        self.import_rx = Some(rx);
        let ctx = ctx.clone();
        let spawned = thread::Builder::new()
            .name("studio-composition-media-import".into())
            .spawn(move || {
                let result = import_composition_asset(
                    &worker_project_id,
                    &worker_composition_id,
                    &path,
                    kind,
                );
                let _ = tx.send(AssetImportMessage {
                    project_id,
                    composition_id,
                    intent,
                    result,
                });
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.import_rx = None;
            self.error = Some(format!("Impossible de lancer l’import du média : {error}"));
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
                            self.snapshot_undo();
                            let playhead_us = self.playhead_us;
                            let selected_clip_id = match message.intent {
                                ImportIntent::Video => {
                                    let clip_id = uuid::Uuid::new_v4().to_string();
                                    if let Some(active) = &mut self.active {
                                        active.assets.push(asset.clone());
                                        if active.video_clips.is_empty() {
                                            (active.width, active.height) =
                                                crate::editing_studio::composition_canvas_size(
                                                    asset.width,
                                                    asset.height,
                                                );
                                            (active.fps_num, active.fps_den) =
                                                crate::editing_studio::composition_frame_rate(
                                                    asset.fps_num,
                                                    asset.fps_den,
                                                );
                                        }
                                        active.video_clips.push(crate::editing_studio::VideoClip {
                                            clip_id: clip_id.clone(),
                                            asset_id: asset.asset_id,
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
        self.active = composition;
        self.selected_clip_id = None;
        self.playhead_us = 0;
        self.dirty = false;
        self.edit_revision = 0;
        self.load_failed = false;
        self.undo.clear();
        self.redo.clear();
        self.undo_edit_deadline = None;
        self.undo_edit_key = None;
    }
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

fn apply_timeline_change<T: TimelineMutableClip>(
    clip: &mut T,
    original_start_us: i64,
    original_source_in_us: i64,
    original_duration_us: i64,
    mode: TimelineDragMode,
    delta_us: i64,
    source_duration_us: Option<i64>,
) {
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
            let actual_delta =
                delta_us.clamp(minimum_delta, original_duration_us.saturating_sub(1));
            (
                original_start_us.saturating_add(actual_delta),
                if source_duration_us.is_some() {
                    original_source_in_us.saturating_add(actual_delta)
                } else {
                    0
                },
                original_duration_us.saturating_sub(actual_delta).max(1),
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
            (
                original_start_us,
                original_source_in_us,
                original_duration_us
                    .saturating_add(delta_us)
                    .clamp(1, maximum_duration.max(1)),
            )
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
) {
    use crate::editing_studio::composition::MAX_COMPOSITION_DURATION_US;

    let original_end_us = original.start_us.saturating_add(original.duration_us);
    match mode {
        TimelineDragMode::Move => {
            let maximum_start = MAX_COMPOSITION_DURATION_US.saturating_sub(original.duration_us);
            let requested = original
                .start_us
                .saturating_add(delta_us)
                .clamp(0, maximum_start);
            let start_us = nearest_video_start(other_clips, requested, original.duration_us)
                .unwrap_or(original.start_us);
            clip.set_timeline_values(start_us, original.source_in_us, original.duration_us);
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
            let maximum_start = original_end_us.saturating_sub(1);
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
                original_end_us.saturating_sub(start_us).max(1),
            );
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
            let duration_us = if maximum_duration >= 1 {
                original
                    .duration_us
                    .saturating_add(delta_us)
                    .clamp(1, maximum_duration)
            } else {
                original.duration_us
            };
            clip.set_timeline_values(original.start_us, original.source_in_us, duration_us);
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

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_external_refresh_preserves_selection_and_playhead() {
        let mut editor = CompositionEditorState::default();
        let mut original = Composition::blank("project", "Before");
        original.revision = 1;
        original.text_clips.push(TextClip {
            clip_id: "text".into(),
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
        );

        assert_eq!(clip.duration_us, 3_000_000);
    }

    #[test]
    fn moving_video_clip_snaps_to_the_nearest_non_overlapping_slot() {
        let original = VideoClip {
            clip_id: "video".into(),
            asset_id: "asset-a".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 4_000_000,
        };
        let other = VideoClip {
            clip_id: "other".into(),
            asset_id: "asset-b".into(),
            start_us: 6_000_000,
            source_in_us: 0,
            duration_us: 3_000_000,
        };
        let mut moved = original.clone();

        apply_video_timeline_change(
            &mut moved,
            &original,
            &[other],
            TimelineDragMode::Move,
            4_000_000,
            Some(4_000_000),
        );

        assert_eq!(moved.start_us, 2_000_000);
        assert!(moved.start_us + moved.duration_us <= 6_000_000);
    }

    #[test]
    fn imported_video_is_placed_after_an_overlapping_clip() {
        let existing = VideoClip {
            clip_id: "video".into(),
            asset_id: "asset".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 5_000_000,
        };

        assert_eq!(
            video_insert_start(&[existing], 2_000_000, 2_000_000),
            Some(5_000_000)
        );
    }
}
