use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

use eframe::egui;
use sha2::{Digest, Sha256};

const MAX_PREVIEW_BYTES: usize = 48 * 1024 * 1024;

use super::{
    Comment, CommentDraft, FrameIndex, MediaInfo, Player, PlayerEvent, Render, StudioStore, Version,
};

pub struct Workspace {
    pub player: Player,
    pub project_id: String,
    pub render_id: String,
    pub version_id: String,
    pub renders: Vec<Render>,
    pub versions: Vec<Version>,
    pub comments: Vec<Comment>,
    pub frame_index: Option<FrameIndex>,
    pub media_info: Option<MediaInfo>,
    pub current_time_seconds: f64,
    pub current_frame_index: u64,
    pub time_entry: String,
    pub editing_time_entry: bool,
    pub timeline_group: Option<Vec<String>>,
    pub is_playing: bool,
    pub volume: f32,
    pub muted: bool,
    pub timeline_zoom: f32,
    pub timeline_start_seconds: f64,
    pub timeline_height: f32,
    pub left_width: f32,
    pub right_width: f32,
    pub refresh_at: Instant,
    pub refresh_error: Option<String>,
    pub notice: Option<String>,
    pub composing: bool,
    pub draft_text: String,
    pub draft_anchor: Option<PreparedProof>,
    draft_target_point: Option<super::media::FramePoint>,
    pub proof_loading: bool,
    pub draft_dirty: bool,
    draft_revision: u64,
    draft_saving_revision: Option<u64>,
    pub draft_save_at: Option<Instant>,
    pub editing_comment: Option<(String, u64, String)>,
    pub history_comment_id: Option<String>,
    pub selected_comment_id: Option<String>,
    pub filter: ReviewFilter,
    pub instruction_general: String,
    pub batch_dialog_open: bool,
    pub import_dialog_open: bool,
    pub import_path: Option<PathBuf>,
    pub import_target_new: bool,
    pub import_render_id: String,
    pub import_render_name: String,
    pub import_feedback: Option<String>,
    pub info_dialog_version: Option<String>,
    pub correction_review: Option<CorrectionReview>,
    pub pending_seek_after_load: Option<(String, f64)>,
    pub preview_textures: std::collections::HashMap<String, egui::TextureHandle>,
    pub preview_errors: std::collections::HashMap<String, String>,
    pub thumbnail_paths: std::collections::HashMap<String, String>,
    pub thumbnail_queue: std::collections::VecDeque<Version>,
    pub thumbnail_attempted: std::collections::HashSet<String>,
    comment_preview_queue: std::collections::VecDeque<(String, String)>,
    comment_preview_attempted: std::collections::HashSet<String>,
    comment_preview_rx: Option<Receiver<CommentPreviewResult>>,
    index_rx: Option<Receiver<IndexResult>>,
    proof_rx: Option<Receiver<ProofResult>>,
    thumbnail_rx: Option<Receiver<ThumbnailResult>>,
    pub import_rx: Option<Receiver<Result<Version, String>>>,
    pub export_rx: Option<Receiver<Result<String, String>>>,
    pub draft_save_rx: Option<Receiver<Result<(), String>>>,
    draft_cancel_rx: Option<Receiver<Result<(), String>>>,
    draft_cancel_key: Option<(String, String)>,
    cancelled_draft_key: Option<(String, String)>,
    pub player_dimensions: Option<(u32, u32)>,
    pub player_error: Option<String>,
    pub last_event_id: i64,
    pub event_poll_at: Instant,
    pub loading_version_id: Option<String>,
    pub loading_project_id: Option<String>,
    pub indexed_version_id: Option<String>,
    pub draft_loaded_key: Option<(String, String)>,
    pub pending_proof_frame_index: Option<u64>,
    pub export_status: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewFilter {
    All,
    NeedsCorrection,
    InProgress,
    ToVerify,
    Resolved,
}

#[derive(Clone, Debug)]
pub struct PreparedProof {
    pub version_id: String,
    pub point: super::media::FramePoint,
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub struct CorrectionReview {
    pub source_version_id: String,
    pub comment_id: String,
    pub source_comment: Comment,
}

struct IndexResult {
    version_id: String,
    result: Result<(MediaInfo, FrameIndex), String>,
}
struct ProofResult {
    version_id: String,
    point: super::media::FramePoint,
    result: Result<(PathBuf, String), String>,
}
struct ThumbnailResult {
    version_id: String,
    result: Result<(PathBuf, egui::ColorImage), String>,
}
struct CommentPreviewResult {
    path: String,
    result: Result<egui::ColorImage, String>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            player: Player::default(),
            project_id: String::new(),
            render_id: String::new(),
            version_id: String::new(),
            renders: Vec::new(),
            versions: Vec::new(),
            comments: Vec::new(),
            frame_index: None,
            media_info: None,
            current_time_seconds: 0.0,
            current_frame_index: 0,
            time_entry: "00:00.000".into(),
            editing_time_entry: false,
            timeline_group: None,
            is_playing: false,
            volume: 0.8,
            muted: false,
            timeline_zoom: 1.0,
            timeline_start_seconds: 0.0,
            timeline_height: 260.0,
            left_width: 274.0,
            right_width: 508.0,
            refresh_at: Instant::now(),
            refresh_error: None,
            notice: None,
            composing: false,
            draft_text: String::new(),
            draft_anchor: None,
            draft_target_point: None,
            proof_loading: false,
            draft_dirty: false,
            draft_revision: 0,
            draft_saving_revision: None,
            draft_save_at: None,
            editing_comment: None,
            history_comment_id: None,
            selected_comment_id: None,
            filter: ReviewFilter::All,
            instruction_general: String::new(),
            batch_dialog_open: false,
            import_dialog_open: false,
            import_path: None,
            import_target_new: true,
            import_render_id: String::new(),
            import_render_name: String::new(),
            import_feedback: None,
            info_dialog_version: None,
            correction_review: None,
            pending_seek_after_load: None,
            preview_textures: std::collections::HashMap::new(),
            preview_errors: std::collections::HashMap::new(),
            thumbnail_paths: std::collections::HashMap::new(),
            thumbnail_queue: std::collections::VecDeque::new(),
            thumbnail_attempted: std::collections::HashSet::new(),
            comment_preview_queue: std::collections::VecDeque::new(),
            comment_preview_attempted: std::collections::HashSet::new(),
            comment_preview_rx: None,
            index_rx: None,
            proof_rx: None,
            thumbnail_rx: None,
            import_rx: None,
            export_rx: None,
            draft_save_rx: None,
            draft_cancel_rx: None,
            draft_cancel_key: None,
            cancelled_draft_key: None,
            player_dimensions: None,
            player_error: None,
            last_event_id: 0,
            event_poll_at: Instant::now(),
            loading_version_id: None,
            loading_project_id: None,
            indexed_version_id: None,
            draft_loaded_key: None,
            pending_proof_frame_index: None,
            export_status: None,
        }
    }
}

impl Workspace {
    pub fn mark_draft_changed(&mut self) {
        self.draft_revision = self.draft_revision.wrapping_add(1);
        self.draft_dirty = true;
        self.draft_save_at = Some(Instant::now() + Duration::from_millis(450));
    }

    pub fn use_project(&mut self, project_id: &str) -> bool {
        if self.project_id == project_id {
            return true;
        }
        if let Err(error) = self.persist_composer_before_navigation() {
            self.notice = Some(error);
            return false;
        }
        self.project_id = project_id.to_owned();
        self.render_id.clear();
        self.version_id.clear();
        self.current_time_seconds = 0.0;
        self.current_frame_index = 0;
        self.time_entry = "00:00.000".into();
        self.editing_time_entry = false;
        self.is_playing = false;
        self.player_dimensions = None;
        self.player_error = None;
        self.pending_seek_after_load = None;
        self.renders.clear();
        self.versions.clear();
        self.comments.clear();
        self.frame_index = None;
        self.media_info = None;
        self.composing = false;
        self.draft_text.clear();
        self.draft_anchor = None;
        self.draft_target_point = None;
        self.draft_dirty = false;
        self.correction_review = None;
        self.draft_loaded_key = None;
        self.refresh_error = None;
        self.refresh_at = Instant::now();
        self.selected_comment_id = None;
        self.history_comment_id = None;
        self.editing_comment = None;
        self.preview_textures.clear();
        self.preview_errors.clear();
        self.comment_preview_queue.clear();
        self.comment_preview_attempted.clear();
        self.comment_preview_rx = None;
        self.thumbnail_paths.clear();
        self.thumbnail_queue.clear();
        self.thumbnail_attempted.clear();
        self.loading_project_id = None;
        self.loading_version_id = None;
        self.indexed_version_id = None;
        self.frame_index = None;
        self.media_info = None;
        self.pending_proof_frame_index = None;
        self.proof_loading = false;
        self.proof_rx = None;
        true
    }

    pub fn refresh(&mut self, force: bool) {
        if self.project_id.is_empty()
            || (!force && self.refresh_at.elapsed() < Duration::from_secs(5))
        {
            return;
        }
        self.refresh_at = Instant::now();
        let result = (|| {
            let store = StudioStore::open()?;
            let renders = store.list_renders(&self.project_id, 0, 100)?;
            Ok::<_, String>(renders)
        })();
        match result {
            Ok(renders) => {
                self.refresh_error = None;
                let keep_render = renders
                    .iter()
                    .any(|render| render.render_id == self.render_id);
                if !keep_render {
                    self.render_id = renders
                        .first()
                        .map(|render| render.render_id.clone())
                        .unwrap_or_default();
                    self.version_id.clear();
                }
                self.renders = renders;
                self.refresh_selected_render();
                let thumbnail_versions = self
                    .renders
                    .iter()
                    .filter_map(|render| render.latest_version.as_ref())
                    .cloned()
                    .collect::<Vec<_>>();
                for version in thumbnail_versions {
                    self.enqueue_thumbnail(version);
                }
            }
            Err(error) => self.refresh_error = Some(error),
        }
    }

    pub fn refresh_selected_render(&mut self) {
        if self.project_id.is_empty() || self.render_id.is_empty() {
            self.versions.clear();
            self.comments.clear();
            self.version_id.clear();
            return;
        }
        match StudioStore::open()
            .and_then(|store| store.versions_for_project(&self.project_id, &self.render_id, 0, 100))
        {
            Ok(versions) => {
                let was_selected = versions
                    .iter()
                    .any(|version| version.version_id == self.version_id);
                if !was_selected {
                    self.version_id = versions
                        .first()
                        .map(|version| version.version_id.clone())
                        .unwrap_or_default();
                }
                self.versions = versions;
                self.refresh_version();
            }
            Err(error) => self.refresh_error = Some(error),
        }
    }

    pub fn refresh_version(&mut self) {
        if self.project_id.is_empty() || self.version_id.is_empty() {
            self.comments.clear();
            self.frame_index = None;
            self.media_info = None;
            return;
        }
        match StudioStore::open()
            .and_then(|store| store.comments(&self.project_id, &self.version_id, 0, 250))
        {
            Ok(comments) => {
                self.comments = comments;
                self.refresh_error = None;
                self.begin_index_if_needed();
                self.restore_draft_if_needed();
            }
            Err(error) => self.refresh_error = Some(error),
        }
    }

    fn begin_index_if_needed(&mut self) {
        if self.loading_version_id.as_deref() == Some(&self.version_id)
            || self.indexed_version_id.as_deref() == Some(&self.version_id)
        {
            return;
        }
        let Some(version) = self.current_version().cloned() else {
            return;
        };
        let version_id = version.version_id.clone();
        self.loading_version_id = Some(version_id.clone());
        let (tx, rx) = mpsc::channel();
        self.index_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                if !super::media::hash_file(PathBuf::from(&version.storage_path).as_path())?
                    .eq_ignore_ascii_case(&version.sha256)
                {
                    return Err(
                        "Le MP4 a changé depuis sa présentation; l’index précis est refusé.".into(),
                    );
                }
                let (info, index) =
                    super::inspect_media(PathBuf::from(&version.storage_path).as_path())?;
                if !super::media::hash_file(PathBuf::from(&version.storage_path).as_path())?
                    .eq_ignore_ascii_case(&version.sha256)
                {
                    return Err(
                        "Le MP4 a changé pendant son indexation; la revue est suspendue.".into(),
                    );
                }
                if info.frame_count != version.frame_count
                    || info.width != version.width
                    || info.height != version.height
                    || info.time_base_num != version.time_base_num
                    || info.time_base_den != version.time_base_den
                {
                    return Err("Les métadonnées du fichier ne correspondent plus à la version enregistrée.".into());
                }
                Ok((info, index))
            })();
            let _ = tx.send(IndexResult { version_id, result });
        });
    }

    fn restore_draft_if_needed(&mut self) {
        let key = (self.project_id.clone(), self.version_id.clone());
        if self.draft_loaded_key.as_ref() == Some(&key) {
            return;
        }
        if self.draft_cancel_key.as_ref() == Some(&key) {
            return;
        }
        if self.cancelled_draft_key.as_ref() == Some(&key) {
            self.draft_loaded_key = Some(key);
            return;
        }
        self.draft_loaded_key = Some(key);
        let draft =
            StudioStore::open().and_then(|store| store.draft(&self.project_id, &self.version_id));
        match draft {
            Ok(Some(draft)) => {
                self.draft_target_point = Some(super::media::FramePoint {
                    frame_index: draft.frame_index,
                    pts: draft.pts,
                    timestamp_us: draft.timestamp_us,
                });
                self.draft_text = draft.body;
                self.draft_anchor = None;
                self.proof_loading = false;
                self.draft_dirty = false;
                self.composing = true;
                self.request_proof(draft.frame_index);
            }
            Ok(None) => {
                self.draft_text.clear();
                self.draft_anchor = None;
                self.draft_target_point = None;
                self.draft_dirty = false;
                self.composing = false
            }
            Err(error) => self.refresh_error = Some(error),
        }
    }

    pub fn current_version(&self) -> Option<&Version> {
        self.versions
            .iter()
            .find(|version| version.version_id == self.version_id)
    }
    pub fn current_render(&self) -> Option<&Render> {
        self.renders
            .iter()
            .find(|render| render.render_id == self.render_id)
    }

    pub fn refresh_correction_review(&mut self) {
        let Some(comment_id) = self
            .correction_review
            .as_ref()
            .map(|review| review.comment_id.clone())
        else {
            return;
        };
        match StudioStore::open()
            .and_then(|store| store.comments_for_comment(&self.project_id, &comment_id))
        {
            Ok(comment) => {
                if let Some(review) = self.correction_review.as_mut() {
                    review.source_comment = comment;
                }
            }
            Err(error) => self.notice = Some(error),
        }
    }

    pub fn select_render(&mut self, render_id: &str) -> bool {
        if self.render_id == render_id {
            return true;
        }
        if !self
            .renders
            .iter()
            .any(|render| render.render_id == render_id)
        {
            return false;
        }
        if let Err(error) = self.persist_composer_before_navigation() {
            self.notice = Some(error);
            return false;
        }
        self.clear_composer_state();
        self.render_id = render_id.to_owned();
        self.history_comment_id = None;
        self.editing_comment = None;
        self.version_id.clear();
        self.versions.clear();
        self.comments.clear();
        self.frame_index = None;
        self.media_info = None;
        self.indexed_version_id = None;
        self.loading_version_id = None;
        self.index_rx = None;
        self.pending_proof_frame_index = None;
        self.proof_loading = false;
        self.draft_loaded_key = None;
        self.refresh_selected_render();
        true
    }

    pub fn select_version(&mut self, version_id: &str) -> bool {
        if self.version_id == version_id {
            return true;
        }
        if !self
            .versions
            .iter()
            .any(|version| version.version_id == version_id)
        {
            return false;
        }
        if let Err(error) = self.persist_composer_before_navigation() {
            self.notice = Some(error);
            return false;
        }
        self.clear_composer_state();
        self.version_id = version_id.to_owned();
        self.history_comment_id = None;
        self.editing_comment = None;
        self.current_frame_index = 0;
        self.current_time_seconds = 0.0;
        self.frame_index = None;
        self.media_info = None;
        self.indexed_version_id = None;
        self.loading_version_id = None;
        self.index_rx = None;
        self.player_dimensions = None;
        self.player_error = None;
        self.draft_loaded_key = None;
        self.selected_comment_id = None;
        self.pending_proof_frame_index = None;
        self.proof_loading = false;
        self.proof_rx = None;
        self.timeline_group = None;
        self.time_entry = "00:00.000".into();
        self.editing_time_entry = false;
        self.refresh_version();
        if let Some(version) = self.current_version().cloned() {
            self.enqueue_thumbnail(version);
        }
        true
    }

    pub fn open_version(&mut self, version_id: &str) {
        if self.select_version(version_id) {
            let _ = self.player.command("seek", Some(0.0));
        }
    }

    pub fn seek_frame(&mut self, frame_index: u64) {
        let Some(point) = self
            .frame_index
            .as_ref()
            .and_then(|index| index.point(frame_index))
        else {
            return;
        };
        let _ = self
            .player
            .command("seek", Some(point.timestamp_us as f64 / 1_000_000.0));
    }

    pub fn seek_seconds(&mut self, seconds: f64) {
        self.seek_us((seconds.max(0.0) * 1_000_000.0).round() as i64);
    }

    pub fn seek_us(&mut self, timestamp_us: i64) {
        let Some(point) = self
            .frame_index
            .as_ref()
            .and_then(|index| index.nearest(timestamp_us as f64 / 1_000_000.0))
        else {
            return;
        };
        self.seek_frame(point.frame_index);
    }

    pub fn zoom_timeline(&mut self, factor: f32) {
        let duration = self
            .current_version()
            .map_or(0.0, Version::duration_seconds);
        let previous_span = duration / self.timeline_zoom.max(1.0) as f64;
        let center = self.timeline_start_seconds + previous_span * 0.5;
        self.timeline_zoom = (self.timeline_zoom * factor).clamp(1.0, 64.0);
        let new_span = duration / self.timeline_zoom as f64;
        self.timeline_start_seconds =
            (center - new_span * 0.5).clamp(0.0, (duration - new_span).max(0.0));
    }

    pub fn cancel_composer(&mut self) {
        let project_id = self.project_id.clone();
        let version_id = self.version_id.clone();
        let key = (project_id.clone(), version_id.clone());
        let pending_save = self.draft_save_rx.take();
        self.composing = false;
        self.draft_text.clear();
        self.draft_anchor = None;
        self.draft_target_point = None;
        self.draft_dirty = false;
        self.draft_save_at = None;
        self.draft_saving_revision = None;
        self.notice = None;
        self.pending_proof_frame_index = None;
        self.proof_loading = false;
        self.proof_rx = None;
        self.draft_cancel_key = Some(key);
        let (tx, rx) = mpsc::channel();
        self.draft_cancel_rx = Some(rx);
        std::thread::spawn(move || {
            if let Some(receiver) = pending_save {
                let _ = receiver.recv();
            }
            let result =
                StudioStore::open().and_then(|store| store.delete_draft(&project_id, &version_id));
            let _ = tx.send(result);
        });
    }

    pub fn return_to_correction_origin(&mut self) {
        if let Some(review) = self.correction_review.clone() {
            self.select_version(&review.source_version_id);
        }
    }

    fn persist_composer_before_navigation(&mut self) -> Result<(), String> {
        if !self.composing {
            return Ok(());
        }
        let Some(draft) = self.comment_draft_for_current_state() else {
            return if self.draft_text.trim().is_empty() {
                Ok(())
            } else {
                Err(
                    "Le brouillon n’a pas encore d’image cible indexée; le texte reste ouvert."
                        .into(),
                )
            };
        };
        if let Some(receiver) = self.draft_save_rx.take() {
            match receiver.try_recv() {
                Ok(Ok(())) => {
                    self.draft_saving_revision = None;
                }
                Ok(Err(error)) => {
                    self.draft_saving_revision = None;
                    self.draft_dirty = true;
                    self.draft_save_at = Some(Instant::now() + Duration::from_secs(2));
                    return Err(format!(
                        "La sauvegarde du brouillon a échoué; le Studio reste sur cette version : {error}"
                    ));
                }
                Err(TryRecvError::Empty) => {
                    self.draft_save_rx = Some(receiver);
                    return Err(
                        "La sauvegarde du brouillon est encore en cours; le Studio reste sur cette version.".into(),
                    );
                }
                Err(TryRecvError::Disconnected) => {
                    self.draft_saving_revision = None;
                    self.draft_dirty = true;
                    self.draft_save_at = Some(Instant::now() + Duration::from_secs(2));
                    return Err(
                        "La sauvegarde du brouillon s’est interrompue; le Studio reste sur cette version.".into(),
                    );
                }
            }
        }
        StudioStore::open()?.save_draft(&draft)?;
        self.draft_dirty = false;
        self.draft_save_at = None;
        self.draft_saving_revision = None;
        Ok(())
    }

    fn comment_draft_for_current_state(&self) -> Option<CommentDraft> {
        let version = self.current_version()?;
        let target = self
            .draft_target_point
            .or_else(|| self.draft_anchor.as_ref().map(|anchor| anchor.point))?;
        let prepared = self.draft_anchor.as_ref().filter(|anchor| {
            anchor.version_id == version.version_id
                && anchor.point.frame_index == target.frame_index
        });
        Some(CommentDraft {
            project_id: self.project_id.clone(),
            version_id: version.version_id.clone(),
            frame_index: target.frame_index,
            pts: target.pts,
            time_base_num: version.time_base_num,
            time_base_den: version.time_base_den,
            timestamp_us: target.timestamp_us,
            proof_path: prepared
                .map_or_else(String::new, |anchor| anchor.path.display().to_string()),
            proof_sha256: prepared.map_or_else(String::new, |anchor| anchor.sha256.clone()),
            body: self.draft_text.clone(),
            updated_at_ms: 0,
        })
    }

    pub fn clear_composer_state(&mut self) {
        self.composing = false;
        self.draft_text.clear();
        self.draft_anchor = None;
        self.draft_target_point = None;
        self.draft_dirty = false;
        self.draft_save_at = None;
        self.draft_saving_revision = None;
        self.proof_loading = false;
        self.proof_rx = None;
        self.pending_proof_frame_index = None;
    }

    pub fn point_at_current(&self) -> Option<super::media::FramePoint> {
        self.frame_index
            .as_ref()?
            .point(self.current_frame_index)
            .or_else(|| {
                self.frame_index
                    .as_ref()?
                    .nearest(self.current_time_seconds)
            })
    }

    pub fn request_comment(&mut self) {
        if self.draft_cancel_rx.is_some() {
            self.notice = Some("La suppression du brouillon précédent se termine encore.".into());
            return;
        }
        let Some(point) = self.point_at_current() else {
            self.notice = Some("L’indexation précise n’est pas encore prête.".into());
            return;
        };
        let _ = self.player.command("pause", None);
        self.composing = true;
        self.selected_comment_id = None;
        self.draft_target_point = Some(point);
        if self.cancelled_draft_key.as_ref()
            == Some(&(self.project_id.clone(), self.version_id.clone()))
        {
            self.cancelled_draft_key = None;
        }
        self.request_proof(point.frame_index);
    }

    pub fn request_proof(&mut self, frame_index: u64) {
        let Some(version) = self.current_version().cloned() else {
            return;
        };
        let Some(index) = self.frame_index.as_ref() else {
            self.pending_proof_frame_index = Some(frame_index);
            return;
        };
        let Some(point) = index.point(frame_index) else {
            self.notice = Some("Cette image ne figure pas dans l’index décodé.".into());
            return;
        };
        self.draft_target_point = Some(point);
        if self.proof_loading {
            self.pending_proof_frame_index = Some(frame_index);
            return;
        }
        self.proof_loading = true;
        let version_id = version.version_id.clone();
        let (tx, rx) = mpsc::channel();
        self.proof_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let store = StudioStore::open()?;
                super::media::save_frame_proof(&store, &version, point)
            })();
            let _ = tx.send(ProofResult {
                version_id,
                point,
                result,
            });
        });
    }

    pub fn poll_workers(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.index_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if message.version_id == self.version_id {
                        self.loading_version_id = None;
                        match message.result {
                            Ok((info, index)) => {
                                self.media_info = Some(info);
                                self.frame_index = Some(index);
                                self.indexed_version_id = Some(message.version_id);
                                if self.current_frame_index
                                    >= self
                                        .frame_index
                                        .as_ref()
                                        .map(|index| index.points.len() as u64)
                                        .unwrap_or(0)
                                {
                                    self.current_frame_index = 0;
                                }
                                if let Some(pending) = self.pending_proof_frame_index.take() {
                                    self.request_proof(pending);
                                }
                            }
                            Err(error) => {
                                self.frame_index = None;
                                self.media_info = None;
                                self.refresh_error = Some(error);
                            }
                        }
                    }
                    self.index_rx = None;
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.loading_version_id = None;
                    self.index_rx = None;
                    self.refresh_error = Some("L’indexation du média s’est interrompue.".into());
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }
        if let Some(rx) = &self.thumbnail_rx {
            match rx.try_recv() {
                Ok(message) => {
                    if let Ok((path, preview)) = message.result {
                        let path_text = path.display().to_string();
                        self.preview_textures.insert(
                            path_text.clone(),
                            ctx.load_texture(
                                format!("studio-proof-thumb-{}", message.version_id),
                                preview,
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                        self.thumbnail_paths.insert(message.version_id, path_text);
                    }
                    self.thumbnail_rx = None;
                    self.start_next_thumbnail();
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.thumbnail_rx = None;
                    self.start_next_thumbnail();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(250)),
            }
        }
        if let Some(rx) = &self.comment_preview_rx {
            match rx.try_recv() {
                Ok(message) => {
                    match message.result {
                        Ok(preview) => {
                            self.preview_textures.insert(
                                message.path.clone(),
                                ctx.load_texture(
                                    format!("studio-comment-preview-{}", message.path),
                                    preview,
                                    egui::TextureOptions::LINEAR,
                                ),
                            );
                            self.preview_errors.remove(&message.path);
                        }
                        Err(error) => {
                            self.preview_errors.insert(message.path, error);
                        }
                    }
                    self.comment_preview_rx = None;
                    self.start_next_comment_preview();
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.comment_preview_rx = None;
                    self.start_next_comment_preview();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(250)),
            }
        }
        if let Some(rx) = &self.proof_rx {
            match rx.try_recv() {
                Ok(message) => {
                    self.proof_loading = false;
                    if message.version_id == self.version_id {
                        match message.result {
                            Ok((path, sha)) => {
                                self.queue_comment_preview(&path.display().to_string(), &sha);
                                self.draft_anchor = Some(PreparedProof {
                                    version_id: message.version_id,
                                    point: message.point,
                                    path,
                                    sha256: sha,
                                });
                                self.mark_draft_changed();
                            }
                            Err(error) => self.notice = Some(error),
                        }
                    }
                    self.proof_rx = None;
                    if let Some(next) = self.pending_proof_frame_index.take() {
                        self.request_proof(next);
                    }
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.proof_loading = false;
                    self.proof_rx = None;
                    self.notice = Some("L’extraction exacte de l’image s’est interrompue.".into());
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if let Some(rx) = &self.draft_save_rx {
            match rx.try_recv() {
                Ok(Ok(())) => {
                    self.draft_save_rx = None;
                    self.complete_draft_save();
                }
                Ok(Err(error)) => {
                    self.notice = Some(error);
                    self.draft_save_rx = None;
                    self.draft_saving_revision = None;
                    self.draft_dirty = true;
                    self.draft_save_at = Some(Instant::now() + Duration::from_secs(2));
                }
                Err(TryRecvError::Disconnected) => {
                    self.notice = Some("La sauvegarde du brouillon s’est interrompue.".into());
                    self.draft_save_rx = None;
                    self.draft_saving_revision = None;
                    self.draft_dirty = true;
                    self.draft_save_at = Some(Instant::now() + Duration::from_secs(2));
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let cancel_result = self
            .draft_cancel_rx
            .as_ref()
            .map(|receiver| receiver.try_recv());
        if let Some(result) = cancel_result {
            match result {
                Ok(Ok(())) => {
                    self.cancelled_draft_key = self.draft_cancel_key.take();
                    self.draft_cancel_rx = None;
                    if self.cancelled_draft_key.as_ref()
                        == Some(&(self.project_id.clone(), self.version_id.clone()))
                    {
                        self.draft_loaded_key = self.cancelled_draft_key.clone();
                    }
                }
                Ok(Err(error)) => {
                    self.notice = Some(format!("Impossible de retirer le brouillon : {error}"));
                    self.draft_cancel_key = None;
                    self.draft_cancel_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.notice = Some("La suppression du brouillon s’est interrompue.".into());
                    self.draft_cancel_key = None;
                    self.draft_cancel_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.draft_dirty
            && self.draft_save_rx.is_none()
            && self
                .draft_save_at
                .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.start_draft_save();
        }
        self.poll_player();
    }

    fn start_draft_save(&mut self) {
        let Some(draft) = self.comment_draft_for_current_state() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.draft_save_rx = Some(rx);
        self.draft_saving_revision = Some(self.draft_revision);
        self.draft_save_at = None;
        std::thread::spawn(move || {
            let result = StudioStore::open().and_then(|store| store.save_draft(&draft));
            let _ = tx.send(result);
        });
    }

    fn complete_draft_save(&mut self) {
        let completed_revision = self.draft_saving_revision.take();
        if completed_revision == Some(self.draft_revision) {
            self.draft_dirty = false;
            self.draft_save_at = None;
        } else {
            self.draft_dirty = true;
            self.draft_save_at
                .get_or_insert_with(|| Instant::now() + Duration::from_millis(100));
        }
    }

    fn enqueue_thumbnail(&mut self, version: Version) {
        if self.thumbnail_attempted.insert(version.version_id.clone()) {
            self.thumbnail_queue.push_back(version);
            self.start_next_thumbnail();
        }
    }

    fn start_next_thumbnail(&mut self) {
        if self.thumbnail_rx.is_some() {
            return;
        }
        let Some(version) = self.thumbnail_queue.pop_front() else {
            return;
        };
        let version_id = version.version_id.clone();
        let point = super::media::FramePoint {
            frame_index: 0,
            pts: 0,
            timestamp_us: 0,
        };
        let (tx, rx) = mpsc::channel();
        self.thumbnail_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let store = StudioStore::open()?;
                let (path, sha) = super::media::save_frame_proof(&store, &version, point)?;
                let png = std::fs::read(&path).map_err(|error| {
                    format!("Impossible de relire la miniature du rendu : {error}")
                })?;
                let preview = decode_proof_preview(&png, &sha)?;
                Ok((path, preview))
            })();
            let _ = tx.send(ThumbnailResult { version_id, result });
        });
    }

    pub fn queue_comment_preview(&mut self, path: &str, sha256: &str) {
        if self.preview_textures.contains_key(path)
            || !self.comment_preview_attempted.insert(path.to_owned())
        {
            return;
        }
        self.comment_preview_queue
            .push_back((path.to_owned(), sha256.to_owned()));
        self.start_next_comment_preview();
    }

    fn start_next_comment_preview(&mut self) {
        if self.comment_preview_rx.is_some() {
            return;
        }
        let Some((path, sha256)) = self.comment_preview_queue.pop_front() else {
            return;
        };
        let worker_path = path.clone();
        let (tx, rx) = mpsc::channel();
        self.comment_preview_rx = Some(rx);
        std::thread::spawn(move || {
            let result = read_proof_preview(PathBuf::from(worker_path).as_path(), &sha256);
            let _ = tx.send(CommentPreviewResult { path, result });
        });
    }

    fn poll_player(&mut self) {
        for event in self.player.take_events() {
            match event {
                PlayerEvent::Presented { media_time, .. } => {
                    if !media_time.is_finite() {
                        continue;
                    }
                    self.current_time_seconds = media_time.max(0.0);
                    if !self.editing_time_entry {
                        self.time_entry = format_timestamp(self.current_time_seconds)
                    }
                    if let Some(point) = self
                        .frame_index
                        .as_ref()
                        .and_then(|index| index.nearest(media_time))
                    {
                        self.current_frame_index = point.frame_index;
                    }
                }
                PlayerEvent::Metadata {
                    duration,
                    video_width,
                    video_height,
                    ..
                } => {
                    self.player_dimensions = Some((video_width, video_height));
                    if let Some((version_id, seconds)) = self.pending_seek_after_load.take() {
                        if version_id == self.version_id {
                            let _ = self.player.command("seek", Some(seconds.min(duration)));
                        }
                    }
                }
                PlayerEvent::Error { code, .. } => {
                    self.player_error = Some(format!(
                        "Le lecteur n’a pas pu décoder cette version (code {code})."
                    ))
                }
                PlayerEvent::Ended { media_time, .. } => {
                    self.current_time_seconds = media_time;
                    self.is_playing = false;
                }
                PlayerEvent::Playing { .. } => self.is_playing = true,
                PlayerEvent::Paused { .. } => self.is_playing = false,
            }
        }
    }
}

#[cfg(test)]
mod draft_save_tests {
    use super::*;

    #[test]
    fn completing_an_older_draft_save_keeps_newer_edits_dirty() {
        let mut workspace = Workspace::default();
        workspace.draft_dirty = true;
        workspace.draft_revision = 2;
        workspace.draft_saving_revision = Some(1);
        workspace.draft_save_at = Some(Instant::now());

        workspace.complete_draft_save();

        assert!(workspace.draft_dirty);
        assert!(workspace.draft_save_at.is_some());
    }

    #[test]
    fn changing_projects_clears_the_previous_reader_state() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-one".into();
        workspace.current_time_seconds = 12.5;
        workspace.current_frame_index = 375;
        workspace.time_entry = "00:12.500".into();
        workspace.is_playing = true;
        workspace.player_dimensions = Some((1920, 1080));
        workspace.player_error = Some("ancienne erreur".into());
        workspace.pending_seek_after_load = Some(("old-version".into(), 12.5));

        assert!(workspace.use_project("project-two"));

        assert_eq!(workspace.current_time_seconds, 0.0);
        assert_eq!(workspace.current_frame_index, 0);
        assert_eq!(workspace.time_entry, "00:00.000");
        assert!(!workspace.is_playing);
        assert_eq!(workspace.player_dimensions, None);
        assert_eq!(workspace.player_error, None);
        assert_eq!(workspace.pending_seek_after_load, None);
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if !self.composing {
            return;
        }
        if let Some(draft) = self.comment_draft_for_current_state() {
            if let Some(receiver) = self.draft_save_rx.take() {
                let _ = receiver.recv_timeout(Duration::from_secs(5));
            }
            if let Ok(store) = StudioStore::open() {
                let _ = store.save_draft(&draft);
            }
        }
    }
}

fn read_proof_preview(
    path: &std::path::Path,
    expected_sha256: &str,
) -> Result<egui::ColorImage, String> {
    let studio_root = crate::desktop_data::root()?
        .join("editing-studio")
        .canonicalize()
        .map_err(|error| format!("Le dossier des preuves du Studio est inaccessible : {error}"))?;
    let path = path
        .canonicalize()
        .map_err(|error| format!("L’image de référence est inaccessible : {error}"))?;
    if !path.is_file() || !path.starts_with(&studio_root) {
        return Err("L’image de référence se trouve hors du dossier Desktop du Studio.".into());
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Impossible de vérifier l’image de référence : {error}"))?;
    if metadata.len() > MAX_PREVIEW_BYTES as u64 {
        return Err("L’image de référence dépasse la limite de 48 Mio.".into());
    }
    let bytes = std::fs::read(&path)
        .map_err(|error| format!("Impossible de lire l’image de référence : {error}"))?;
    if bytes.len() > MAX_PREVIEW_BYTES {
        return Err("L’image de référence dépasse la limite de 48 Mio.".into());
    }
    decode_proof_preview(&bytes, expected_sha256)
}

fn decode_proof_preview(bytes: &[u8], expected_sha256: &str) -> Result<egui::ColorImage, String> {
    let actual = format!("{:x}", Sha256::digest(bytes));
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err("L’empreinte de l’image de référence a changé.".into());
    }
    let image = image::load_from_memory(bytes)
        .map_err(|error| format!("L’image de référence ne peut pas être décodée : {error}"))?
        .thumbnail(320, 180)
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        image.as_raw(),
    ))
}

#[cfg(test)]
mod proof_preview_tests {
    use super::decode_proof_preview;
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
    use sha2::{Digest, Sha256};
    use std::io::Cursor;

    #[test]
    fn proof_preview_checks_its_hash_and_decodes_on_the_worker_shape() {
        let source = RgbaImage::from_pixel(640, 360, Rgba([24, 48, 72, 255]));
        let mut output = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(source)
            .write_to(&mut output, ImageFormat::Png)
            .unwrap();
        let png = output.into_inner();
        let sha256 = format!("{:x}", Sha256::digest(&png));

        let preview = decode_proof_preview(&png, &sha256).unwrap();

        assert_eq!(preview.size, [320, 180]);
        assert!(decode_proof_preview(&png, &"0".repeat(64)).is_err());
    }
}

fn format_timestamp(seconds: f64) -> String {
    let milliseconds = (seconds.max(0.0) * 1_000.0).round() as u64;
    let whole_seconds = milliseconds / 1_000;
    let millis = milliseconds % 1_000;
    if whole_seconds >= 3_600 {
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            whole_seconds / 3_600,
            (whole_seconds / 60) % 60,
            whole_seconds % 60,
            millis
        )
    } else {
        format!(
            "{:02}:{:02}.{:03}",
            whole_seconds / 60,
            whole_seconds % 60,
            millis
        )
    }
}

pub fn import_request(
    project_id: String,
    render_id: Option<String>,
    name: Option<String>,
    expected_previous_version_id: Option<String>,
    path: PathBuf,
) -> Result<Version, String> {
    let sha = super::media::hash_file(&path)?;
    let request = super::PresentRequest {
        schema_version: super::SCHEMA_VERSION,
        request_id: uuid::Uuid::new_v4().to_string(),
        project_id,
        render_id,
        name,
        expected_previous_version_id,
        artifact_id: None,
        path: Some(path),
        sha256: sha,
        origin: "user".into(),
        agent_id: None,
        correction_batch_id: None,
    };
    let mut store = StudioStore::open()?;
    super::present_media(&mut store, &request, "user")
}
