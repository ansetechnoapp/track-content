use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

use eframe::egui;

use super::super::{
    DesignAnchor, DesignBoard, DesignComment, DesignCommentDraft, DesignCommentKind,
    DesignEventsPage, DesignStore,
};
use super::Workspace;

pub struct DesignUiState {
    pub board_mode: bool,
    pub center_mode: bool,
    availability_probe: bool,
    pub board: Option<DesignBoard>,
    pub stale_cache: bool,
    pub(super) inactive_project_cache: Option<DesignViewCache>,
    pub comments: Vec<DesignComment>,
    pub selected_revision_id: String,
    pub selected_comment_id: Option<String>,
    pub error: Option<String>,
    pub loading: bool,
    pub kind: DesignCommentKind,
    pub anchor: DesignAnchor,
    pub anchor_tool: DesignAnchorTool,
    pub draft_text: String,
    pub rework_text: String,
    pub rework_revision: u64,
    pub rework_comment_id: Option<String>,
    pub draft_dirty: bool,
    pub draft_revision: u64,
    pub draft_saving_revision: Option<u64>,
    pub draft_save_at: Option<Instant>,
    pub draft_save_error: Option<String>,
    pub mutation_error: Option<String>,
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub compare: bool,
    pub image_rect: Option<egui::Rect>,
    pub region_drag_start: Option<egui::Pos2>,
    pub texture_cache: std::collections::HashMap<(String, u32), egui::TextureHandle>,
    pub texture_errors: std::collections::HashMap<(String, u32), String>,
    pub texture_queue: std::collections::VecDeque<(String, String, u32)>,
    pub texture_pending: std::collections::HashSet<(String, u32)>,
    pub event_cursor: i64,
    pub refresh_at: Instant,
    load_generation: u64,
    mutation_generation: u64,
    mutation_request: Option<DesignMutationRequest>,
    mutation_rx: Option<Receiver<DesignMutationResult>>,
    load_rx: Option<Receiver<DesignLoadResult>>,
    event_rx: Option<Receiver<Result<DesignEventsPage, String>>>,
    texture_rx: Option<Receiver<DesignTextureResult>>,
    draft_save_rx: Option<Receiver<DesignDraftSaveResult>>,
    refresh_after_events: bool,
}

pub(super) struct DesignViewCache {
    pub(super) project_id: String,
    board: DesignBoard,
    comments: Vec<DesignComment>,
    selected_revision_id: String,
    selected_comment_id: Option<String>,
    texture_cache: std::collections::HashMap<(String, u32), egui::TextureHandle>,
    texture_errors: std::collections::HashMap<(String, u32), String>,
    event_cursor: i64,
}

impl Default for DesignUiState {
    fn default() -> Self {
        Self {
            board_mode: false,
            center_mode: false,
            availability_probe: false,
            board: None,
            stale_cache: false,
            inactive_project_cache: None,
            comments: Vec::new(),
            selected_revision_id: String::new(),
            selected_comment_id: None,
            error: None,
            loading: false,
            kind: DesignCommentKind::Correct,
            anchor: DesignAnchor::General,
            anchor_tool: DesignAnchorTool::None,
            draft_text: String::new(),
            rework_text: String::new(),
            rework_revision: 0,
            rework_comment_id: None,
            draft_dirty: false,
            draft_revision: 0,
            draft_saving_revision: None,
            draft_save_at: None,
            draft_save_error: None,
            mutation_error: None,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            compare: false,
            image_rect: None,
            region_drag_start: None,
            texture_cache: std::collections::HashMap::new(),
            texture_errors: std::collections::HashMap::new(),
            texture_queue: std::collections::VecDeque::new(),
            texture_pending: std::collections::HashSet::new(),
            event_cursor: 0,
            refresh_at: Instant::now() - Duration::from_secs(10),
            load_generation: 0,
            mutation_generation: 0,
            mutation_request: None,
            mutation_rx: None,
            load_rx: None,
            event_rx: None,
            texture_rx: None,
            draft_save_rx: None,
            refresh_after_events: false,
        }
    }
}

impl DesignUiState {
    pub(super) fn take_project_cache(&mut self, project_id: &str) -> Option<DesignViewCache> {
        if project_id.is_empty() {
            return None;
        }
        let board = self.board.take()?;
        if board.project_id != project_id {
            self.board = Some(board);
            return None;
        }

        let selected_revision_id = std::mem::take(&mut self.selected_revision_id);
        let mut textures = std::mem::take(&mut self.texture_cache)
            .into_iter()
            .collect::<Vec<_>>();
        textures.sort_by_key(|((revision_id, dimension), _)| {
            (
                revision_id != &selected_revision_id,
                std::cmp::Reverse(*dimension),
            )
        });
        let mut texture_cache = std::collections::HashMap::new();
        let mut used_bytes = 0usize;
        const MAX_CACHED_DESIGN_TEXTURE_BYTES: usize = 48 * 1024 * 1024;
        for (key, texture) in textures {
            let estimated_bytes = (key.1 as usize)
                .saturating_mul(key.1 as usize)
                .saturating_mul(4);
            if estimated_bytes <= MAX_CACHED_DESIGN_TEXTURE_BYTES.saturating_sub(used_bytes) {
                used_bytes = used_bytes.saturating_add(estimated_bytes);
                texture_cache.insert(key, texture);
            }
        }

        self.texture_queue.clear();
        self.texture_pending.clear();
        self.texture_rx = None;
        self.load_rx = None;
        self.event_rx = None;

        Some(DesignViewCache {
            project_id: project_id.to_owned(),
            board,
            comments: std::mem::take(&mut self.comments),
            selected_revision_id,
            selected_comment_id: self.selected_comment_id.take(),
            texture_cache,
            texture_errors: std::mem::take(&mut self.texture_errors),
            event_cursor: self.event_cursor,
        })
    }

    pub(super) fn restore_project_cache(&mut self, cache: DesignViewCache) {
        self.board = Some(cache.board);
        self.comments = cache.comments;
        self.selected_revision_id = cache.selected_revision_id;
        self.selected_comment_id = cache.selected_comment_id;
        self.texture_cache = cache.texture_cache;
        self.texture_errors = cache.texture_errors;
        self.event_cursor = cache.event_cursor;
        self.stale_cache = true;
        self.refresh_at = Instant::now() - Duration::from_secs(5);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesignAnchorTool {
    None,
    Point,
    Region,
}

struct DesignLoadResult {
    project_id: String,
    project_generation: u64,
    generation: u64,
    requested_revision_id: String,
    #[allow(clippy::type_complexity)]
    result: Result<
        (
            DesignBoard,
            Option<String>,
            Vec<DesignComment>,
            Option<DesignCommentDraft>,
            i64,
        ),
        String,
    >,
}

struct DesignTextureResult {
    project_id: String,
    revision_id: String,
    max_dimension: u32,
    result: Result<egui::ColorImage, String>,
}

#[derive(Clone)]
enum DesignMutation {
    Publish {
        draft: DesignCommentDraft,
        draft_revision: u64,
    },
    AcceptCorrection {
        comment_id: String,
        revision_id: String,
        comment_revision: u64,
    },
    RequestRework {
        comment_id: String,
        revision_id: String,
        comment_revision: u64,
        body: String,
        rework_text: String,
        rework_revision: u64,
    },
    ResolveComment {
        comment_id: String,
        revision_id: String,
        comment_revision: u64,
    },
    ApproveBoard {
        expected_board_revision: i64,
    },
}

#[derive(Clone)]
struct DesignMutationRequest {
    project_id: String,
    project_generation: u64,
    selected_revision_id: String,
    started_at_ms: i64,
    mutation: DesignMutation,
}

struct DesignMutationResult {
    project_id: String,
    project_generation: u64,
    selected_revision_id: String,
    generation: u64,
    identity: DesignMutationIdentity,
    result: Result<DesignMutationOutput, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DesignMutationIdentity {
    revision_id: Option<String>,
    comment_id: Option<String>,
    comment_revision: Option<u64>,
    draft_revision: Option<u64>,
    board_revision: Option<i64>,
}

#[allow(clippy::large_enum_variant)]
enum DesignMutationOutput {
    Comment(DesignComment),
    Approved(i64),
}

struct DesignDraftSaveResult {
    project_id: String,
    project_generation: u64,
    revision_id: String,
    draft_revision: u64,
    result: Result<(), String>,
}

impl Workspace {
    pub fn ensure_design_board_loaded_for_availability(&mut self) {
        let board_loaded_for_project = self
            .design
            .board
            .as_ref()
            .is_some_and(|board| board.project_id == self.project_id);
        if self.project_id.is_empty()
            || board_loaded_for_project
            || self.design.loading
            || self.design.error.is_some()
        {
            return;
        }
        self.design.availability_probe = true;
        self.refresh_design(true);
    }

    pub(super) fn refresh_design_for_timeline(&mut self) {
        let board_loaded_for_project = self
            .design
            .board
            .as_ref()
            .is_some_and(|board| board.project_id == self.project_id);
        if board_loaded_for_project && !self.design.loading && self.design.error.is_none() {
            self.design.availability_probe = true;
            self.refresh_design(false);
        }
    }

    pub fn design_availability_pending(&self) -> bool {
        self.design.draft_dirty
            || self.design.draft_save_rx.is_some()
            || self.design.mutation_request.is_some()
            || self.design.mutation_rx.is_some()
            || (!self.design.selected_revision_id.is_empty()
                && !self.design.draft_text.trim().is_empty())
    }

    pub fn set_design_board_mode(&mut self, active: bool) {
        if self.design.board_mode == active {
            return;
        }
        self.design.board_mode = active;
        if active {
            self.design.center_mode = true;
            self.refresh_design(true);
        }
    }

    pub fn set_design_center_mode(&mut self, active: bool) {
        if self.design.center_mode == active {
            return;
        }
        self.design.center_mode = active;
        if active {
            self.refresh_design(true);
        }
    }

    pub fn refresh_design(&mut self, force: bool) {
        if self.project_id.is_empty()
            || (!self.design.board_mode
                && !self.design.center_mode
                && !self.design.availability_probe)
            || self.design.load_rx.is_some()
            || (!force && self.design.refresh_at.elapsed() < Duration::from_secs(4))
        {
            return;
        }
        self.design.refresh_at = Instant::now();
        self.design.loading = true;
        let project_id = self.project_id.clone();
        let project_generation = self.project_generation;
        self.design.load_generation = self.design.load_generation.wrapping_add(1);
        let generation = self.design.load_generation;
        let requested_revision_id = self.design.selected_revision_id.clone();
        let (tx, rx) = mpsc::channel();
        self.design.load_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let store = DesignStore::open()?;
                let cursor = store.latest_event_id(&project_id)?;
                let board = store.board(&project_id)?;
                let selected_revision_id = if requested_revision_id.is_empty()
                    || !board
                        .scenes
                        .iter()
                        .flat_map(|scene| &scene.frames)
                        .any(|frame| {
                            frame
                                .revisions
                                .iter()
                                .any(|revision| revision.revision_id == requested_revision_id)
                        }) {
                    board
                        .scenes
                        .iter()
                        .flat_map(|scene| &scene.frames)
                        .next()
                        .map(|frame| frame.current.revision_id.clone())
                } else {
                    Some(requested_revision_id.clone())
                };
                let (comments, draft) = if let Some(revision_id) = &selected_revision_id {
                    (
                        store.comments(&project_id, revision_id, 0, 250)?,
                        store.comment_draft(&project_id, revision_id)?,
                    )
                } else {
                    (Vec::new(), None)
                };
                Ok((board, selected_revision_id, comments, draft, cursor))
            })();
            let _ = tx.send(DesignLoadResult {
                project_id,
                project_generation,
                generation,
                requested_revision_id,
                result,
            });
        });
    }

    pub fn design_review_selection_blocked(&self) -> bool {
        self.design.loading
            || self.design.stale_cache
            || self.design.mutation_request.is_some()
            || self.design.draft_dirty
            || self.design.draft_save_rx.is_some()
    }

    pub fn select_design_review_revision(&mut self, revision_id: &str) -> Result<(), String> {
        let board = self
            .design
            .board
            .as_ref()
            .filter(|board| board.project_id == self.project_id)
            .ok_or("Charge la planche design du projet avant de choisir une frame.")?;
        if !board
            .scenes
            .iter()
            .flat_map(|scene| &scene.frames)
            .any(|frame| frame.current.revision_id == revision_id)
        {
            return Err("Frame design introuvable dans la planche active.".into());
        }
        if self.design_review_selection_blocked() {
            return Err(
                "Termine le chargement ou la sauvegarde du brouillon avant de changer de frame."
                    .into(),
            );
        }
        self.design.selected_revision_id = revision_id.to_owned();
        self.design.comments.clear();
        self.design.selected_comment_id = None;
        self.design.draft_text.clear();
        self.design.draft_dirty = false;
        self.design.kind = DesignCommentKind::Correct;
        self.design.anchor = DesignAnchor::General;
        self.design.anchor_tool = DesignAnchorTool::None;
        self.design.zoom = 1.0;
        self.design.pan = egui::Vec2::ZERO;
        self.design.compare = false;
        self.design.image_rect = None;
        self.sync_composition_to_design_revision(revision_id);
        self.refresh_design(true);
        Ok(())
    }

    pub fn select_design_revision(&mut self, revision_id: &str) {
        if self.design.selected_revision_id == revision_id {
            self.sync_composition_to_design_revision(revision_id);
            return;
        }
        if self.design.stale_cache {
            self.design.error = Some(
                "La planche affichée vient du cache; attends sa vérification avant de changer de frame."
                    .into(),
            );
            return;
        }
        if self.design.mutation_request.is_some() {
            self.design.error = Some(
                "Termine ou abandonne l’action de conception en attente avant de changer de frame."
                    .into(),
            );
            return;
        }
        if self.design.selected_revision_id.is_empty()
            && self.design.draft_dirty
            && !self.design.draft_text.trim().is_empty()
            && self.design.draft_save_rx.is_none()
        {
            // A draft entered before the first frame has no persistence key yet.
            // Bind it to the newly selected revision without clearing the user's text.
            self.design.selected_revision_id = revision_id.to_owned();
            self.design.comments.clear();
            self.design.selected_comment_id = None;
            self.design.zoom = 1.0;
            self.design.pan = egui::Vec2::ZERO;
            self.design.compare = false;
            self.design.image_rect = None;
            self.design.error = None;
            self.sync_composition_to_design_revision(revision_id);
            self.refresh_design(true);
            return;
        }
        if let Err(error) = self.persist_design_draft_now_checked() {
            self.design.error = Some(error);
            return;
        }
        self.design.selected_revision_id = revision_id.to_owned();
        self.design.comments.clear();
        self.design.selected_comment_id = None;
        self.design.draft_text.clear();
        self.design.draft_dirty = false;
        self.design.kind = DesignCommentKind::Correct;
        self.design.anchor = DesignAnchor::General;
        self.design.anchor_tool = DesignAnchorTool::None;
        self.design.zoom = 1.0;
        self.design.pan = egui::Vec2::ZERO;
        self.design.compare = false;
        self.design.image_rect = None;
        self.sync_composition_to_design_revision(revision_id);
        self.refresh_design(true);
    }

    /// Selects the frame under the shared playhead without snapping the
    /// playhead back to the beginning of that frame.
    pub fn select_design_revision_from_timeline(&mut self, revision_id: &str) {
        let playhead_us = self.composition.playhead_us;
        self.select_design_revision(revision_id);
        self.composition.set_playhead_us(playhead_us);
        self.current_time_seconds = self.composition.playhead_us as f64 / 1_000_000.0;
        let _ = self.player.command("seek", Some(self.current_time_seconds));
    }

    fn sync_composition_to_design_revision(&mut self, revision_id: &str) {
        let Some(frame_id) = self
            .design
            .board
            .as_ref()
            .filter(|board| board.project_id == self.project_id)
            .and_then(|board| {
                board
                    .scenes
                    .iter()
                    .flat_map(|scene| &scene.frames)
                    .find(|frame| {
                        frame
                            .revisions
                            .iter()
                            .any(|revision| revision.revision_id == revision_id)
                    })
                    .map(|frame| frame.frame_id.clone())
            })
        else {
            return;
        };
        let Some((clip_id, start_us)) = self.composition.active.as_ref().and_then(|composition| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.design_frame_id.as_deref() == Some(frame_id.as_str()))
                .map(|clip| (clip.clip_id.clone(), clip.start_us))
        }) else {
            return;
        };
        self.composition.select_clip(Some(clip_id));
        self.composition.set_playhead_us(start_us);
        self.current_time_seconds = self.composition.playhead_us as f64 / 1_000_000.0;
        let _ = self.player.command("seek", Some(self.current_time_seconds));
    }

    pub fn mark_design_draft_changed(&mut self) {
        if self.design.stale_cache {
            return;
        }
        self.design.draft_revision = self.design.draft_revision.wrapping_add(1);
        self.design.draft_dirty = true;
        if self.design.draft_save_error.take().is_some() {
            self.design.error = None;
        }
        self.design.draft_save_at = Some(Instant::now() + Duration::from_millis(450));
    }

    pub fn mark_design_rework_changed(&mut self) {
        if self.design.stale_cache {
            return;
        }
        self.design.rework_revision = self.design.rework_revision.wrapping_add(1);
    }

    pub(super) fn persist_design_draft_now_checked(&mut self) -> Result<(), String> {
        if !self.design.draft_dirty && self.design.draft_save_rx.is_none() {
            return Ok(());
        }
        if let Some(error) = self.design.draft_save_error.as_deref() {
            return Err(format!(
                "La sauvegarde Studio du brouillon de conception a échoué : {error}. Le texte est conservé; reprends l’enregistrement dans le panneau Conception avant de reprendre la navigation."
            ));
        }
        if self.design.selected_revision_id.is_empty() {
            return if self.design.draft_text.trim().is_empty() {
                Ok(())
            } else {
                Err("Le brouillon n’a pas encore de révision cible; le texte reste ouvert.".into())
            };
        }
        if self.design.draft_save_rx.is_some() {
            return Err("La sauvegarde Studio du brouillon de conception est en cours; attends sa confirmation avant de changer de frame ou de projet.".into());
        }
        if self.design.draft_dirty {
            self.design.draft_save_at = Some(Instant::now());
            return Err("La sauvegarde Studio du brouillon de conception a été lancée; attends sa confirmation avant de changer de frame ou de projet.".into());
        }
        Ok(())
    }

    pub fn publish_design_comment_async(&mut self) -> bool {
        if self.design.draft_text.trim().is_empty() || self.design.selected_revision_id.is_empty() {
            return false;
        }
        if let Some(error) = self.design.draft_save_error.as_deref() {
            self.design.error = Some(format!(
                "Le brouillon n’a pas été enregistré : {error}. Reprends l’enregistrement depuis le panneau Conception avant de publier."
            ));
            return false;
        }
        if self.design.draft_dirty || self.design.draft_save_rx.is_some() {
            if self.design.draft_save_rx.is_none() {
                self.design.draft_save_at = Some(Instant::now());
            }
            self.design.error = Some(
                "Le brouillon est en cours d’enregistrement; réessaie après sa confirmation."
                    .into(),
            );
            return false;
        }
        let draft = DesignCommentDraft {
            project_id: self.project_id.clone(),
            revision_id: self.design.selected_revision_id.clone(),
            body: self.design.draft_text.trim().to_owned(),
            kind: self.design.kind,
            anchor: self.design.anchor.clone(),
        };
        self.start_design_mutation(DesignMutation::Publish {
            draft,
            draft_revision: self.design.draft_revision,
        })
    }

    pub fn accept_design_correction_async(
        &mut self,
        comment_id: &str,
        revision_id: &str,
        comment_revision: u64,
    ) -> bool {
        self.start_design_mutation(DesignMutation::AcceptCorrection {
            comment_id: comment_id.to_owned(),
            revision_id: revision_id.to_owned(),
            comment_revision,
        })
    }

    pub fn request_design_rework_async(
        &mut self,
        comment_id: &str,
        revision_id: &str,
        comment_revision: u64,
        comment_body: &str,
    ) -> bool {
        let rework_text = self.design.rework_text.clone();
        let body = format!(
            "{}\n\nPrécision de revue :\n{}",
            comment_body,
            rework_text.trim()
        );
        self.start_design_mutation(DesignMutation::RequestRework {
            comment_id: comment_id.to_owned(),
            revision_id: revision_id.to_owned(),
            comment_revision,
            body,
            rework_text,
            rework_revision: self.design.rework_revision,
        })
    }

    pub fn resolve_design_comment_async(
        &mut self,
        comment_id: &str,
        revision_id: &str,
        comment_revision: u64,
    ) -> bool {
        self.start_design_mutation(DesignMutation::ResolveComment {
            comment_id: comment_id.to_owned(),
            revision_id: revision_id.to_owned(),
            comment_revision,
        })
    }

    pub fn approve_design_board_async(&mut self, expected_board_revision: i64) -> bool {
        self.start_design_mutation(DesignMutation::ApproveBoard {
            expected_board_revision,
        })
    }

    pub fn retry_design_mutation(&mut self) {
        if self.design.mutation_rx.is_none() && self.design.mutation_request.is_some() {
            self.launch_design_mutation();
        }
    }

    pub fn dismiss_design_mutation_error(&mut self) {
        if self.design.mutation_rx.is_none() {
            self.design.mutation_request = None;
            self.design.mutation_error = None;
        }
    }

    pub fn design_mutation_locked(&self) -> bool {
        self.design.mutation_request.is_some()
    }

    pub fn design_mutation_pending(&self) -> bool {
        self.design.mutation_rx.is_some()
    }

    pub fn design_draft_save_pending(&self) -> bool {
        self.design.draft_save_rx.is_some()
    }

    pub fn retry_design_draft_save(&mut self) {
        if self.design.draft_dirty
            && self.design.draft_save_rx.is_none()
            && !self.design.selected_revision_id.is_empty()
        {
            self.design.draft_save_error = None;
            self.design.draft_save_at = Some(Instant::now());
            self.design.error = None;
        }
    }

    pub(super) fn flush_design_draft_on_shutdown(&mut self) {
        if !self.design.draft_dirty || self.design.selected_revision_id.is_empty() {
            return;
        }
        let draft = DesignCommentDraft {
            project_id: self.project_id.clone(),
            revision_id: self.design.selected_revision_id.clone(),
            body: self.design.draft_text.clone(),
            kind: self.design.kind,
            anchor: self.design.anchor.clone(),
        };
        let pending_save = self.design.draft_save_rx.take();
        std::thread::spawn(move || {
            if let Some(receiver) = pending_save {
                let _ = receiver.recv();
            }
            let _ = DesignStore::open().and_then(|mut store| store.save_comment_draft(&draft));
        });
    }

    fn start_design_mutation(&mut self, mutation: DesignMutation) -> bool {
        if self.design.stale_cache {
            self.design.error = Some(
                "La planche affichée vient du cache; attends sa vérification avant de l’annoter."
                    .into(),
            );
            return false;
        }
        if self.project_id.is_empty() {
            self.design.error = Some("Sélectionne un projet avant cette action.".into());
            return false;
        }
        if self.design.mutation_request.is_some() || self.design.mutation_rx.is_some() {
            self.design.error = Some(
                "Une action de conception attend encore sa confirmation ou sa reprise.".into(),
            );
            return false;
        }
        self.design.mutation_error = None;
        self.design.mutation_request = Some(DesignMutationRequest {
            project_id: self.project_id.clone(),
            project_generation: self.project_generation,
            selected_revision_id: self.design.selected_revision_id.clone(),
            started_at_ms: unix_time_ms(),
            mutation,
        });
        self.launch_design_mutation();
        true
    }

    fn launch_design_mutation(&mut self) {
        let Some(request) = self.design.mutation_request.clone() else {
            return;
        };
        self.design.mutation_generation = self.design.mutation_generation.wrapping_add(1);
        let generation = self.design.mutation_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.design.mutation_rx = Some(rx);
        let spawn_result = std::thread::Builder::new()
            .name("studio-design-mutation".into())
            .spawn(move || {
                let result = run_design_mutation(&request);
                let _ = tx.send(DesignMutationResult {
                    project_id: request.project_id,
                    project_generation: request.project_generation,
                    selected_revision_id: request.selected_revision_id,
                    generation,
                    identity: request.mutation.identity(),
                    result,
                });
            });
        if let Err(error) = spawn_result {
            self.design.mutation_rx = None;
            let error = format!("Impossible de lancer le worker de conception : {error}");
            self.design.mutation_error = Some(error.clone());
            self.design.error = Some(error);
        }
    }

    fn poll_design_mutation(&mut self, ctx: &egui::Context) {
        let Some(result) = self
            .design
            .mutation_rx
            .as_ref()
            .map(|receiver| receiver.try_recv())
        else {
            return;
        };
        match result {
            Ok(message) => {
                self.design.mutation_rx = None;
                let Some(request) = self.design.mutation_request.clone() else {
                    return;
                };
                if !is_current_design_mutation(
                    &self.project_id,
                    self.project_generation,
                    &self.design.selected_revision_id,
                    self.design.mutation_generation,
                    &request,
                    &message,
                ) {
                    let error = "La réponse de conception appartient à un contexte précédent; vérifie l’état avant de poursuivre.".to_owned();
                    self.design.mutation_error = Some(error.clone());
                    self.design.error = Some(error);
                    ctx.request_repaint();
                    return;
                }
                match message.result {
                    Err(error) => {
                        self.design.mutation_error = Some(error.clone());
                        self.design.error = Some(error);
                    }
                    Ok(output) => {
                        self.design.mutation_request = None;
                        self.design.mutation_error = None;
                        match (&request.mutation, output) {
                            (
                                DesignMutation::Publish {
                                    draft,
                                    draft_revision,
                                },
                                DesignMutationOutput::Comment(comment),
                            ) => {
                                self.design.comments.push(comment);
                                if self.design.draft_revision == *draft_revision
                                    && self.design.draft_text.trim() == draft.body
                                {
                                    self.design.draft_text.clear();
                                    self.design.draft_dirty = false;
                                    self.design.draft_save_at = None;
                                    self.design.kind = DesignCommentKind::Correct;
                                    self.design.anchor = DesignAnchor::General;
                                    self.design.anchor_tool = DesignAnchorTool::None;
                                }
                                self.notice = Some("Retour de conception publié.".into());
                            }
                            (
                                DesignMutation::AcceptCorrection { .. },
                                DesignMutationOutput::Comment(updated),
                            ) => {
                                replace_design_comment(&mut self.design.comments, updated);
                                self.notice = Some("Correction de conception acceptée.".into());
                            }
                            (
                                DesignMutation::ResolveComment { .. },
                                DesignMutationOutput::Comment(updated),
                            ) => {
                                replace_design_comment(&mut self.design.comments, updated);
                                self.notice = Some("Remarque de conception résolue.".into());
                            }
                            (
                                DesignMutation::RequestRework {
                                    comment_id,
                                    rework_text,
                                    rework_revision,
                                    ..
                                },
                                DesignMutationOutput::Comment(updated),
                            ) => {
                                replace_design_comment(&mut self.design.comments, updated);
                                if self.design.rework_comment_id.as_deref()
                                    == Some(comment_id.as_str())
                                    && self.design.rework_revision == *rework_revision
                                    && self.design.rework_text == *rework_text
                                {
                                    self.design.rework_comment_id = None;
                                    self.design.rework_text.clear();
                                }
                                self.notice = Some("Nouvelle correction demandée.".into());
                            }
                            (
                                DesignMutation::ApproveBoard { .. },
                                DesignMutationOutput::Approved(board_revision),
                            ) => {
                                self.notice = Some(format!(
                                    "Planche r{board_revision} validée · étape suivante : Agents."
                                ));
                            }
                            _ => {
                                let error = "La réponse de conception ne correspond pas à l’action demandée.".to_owned();
                                self.design.error = Some(error);
                                self.design.load_rx = None;
                                self.design.loading = false;
                                self.design.refresh_at = Instant::now() - Duration::from_secs(5);
                                self.refresh_design(true);
                                ctx.request_repaint();
                                return;
                            }
                        }
                        self.design.error = None;
                        self.design.load_rx = None;
                        self.design.loading = false;
                        self.design.refresh_at = Instant::now() - Duration::from_secs(5);
                        self.refresh_design(true);
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.design.mutation_rx = None;
                let error = "Le worker de mutation de conception s’est interrompu.".to_owned();
                self.design.mutation_error = Some(error.clone());
                self.design.error = Some(error);
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(120)),
        }
    }

    pub fn queue_design_texture(&mut self, revision_id: &str, max_dimension: u32) {
        let key = (revision_id.to_owned(), max_dimension);
        if self.design.texture_cache.contains_key(&key)
            || !self.design.texture_pending.insert(key.clone())
        {
            return;
        }
        self.design.texture_queue.push_back((
            self.project_id.clone(),
            revision_id.to_owned(),
            max_dimension,
        ));
        self.start_next_design_texture();
    }

    fn start_next_design_texture(&mut self) {
        if self.design.texture_rx.is_some() {
            return;
        }
        let (project_id, revision_id, max_dimension) = loop {
            let Some((project_id, revision_id, max_dimension)) =
                self.design.texture_queue.pop_front()
            else {
                return;
            };
            let cached_larger_texture = self
                .design
                .texture_cache
                .iter()
                .filter(|((cached_revision, dimension), _)| {
                    cached_revision == &revision_id && *dimension > max_dimension
                })
                .min_by_key(|((_, dimension), _)| *dimension)
                .map(|(_, texture)| (*texture).clone());
            if let Some(texture) = cached_larger_texture {
                let key = (revision_id, max_dimension);
                self.design.texture_pending.remove(&key);
                self.design.texture_cache.insert(key, texture);
                continue;
            }
            break (project_id, revision_id, max_dimension);
        };
        let worker_project_id = project_id.clone();
        let worker_revision_id = revision_id.clone();
        let (tx, rx) = mpsc::channel();
        self.design.texture_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let store = DesignStore::open()?;
                let (_revision, bytes) =
                    store.read_image(&worker_project_id, &worker_revision_id)?;
                let decoded = image::load_from_memory(&bytes)
                    .map_err(|error| {
                        format!("Impossible de décoder l’aperçu de conception : {error}")
                    })?
                    .thumbnail(max_dimension, max_dimension)
                    .to_rgba8();
                let size = [decoded.width() as usize, decoded.height() as usize];
                Ok(egui::ColorImage::from_rgba_unmultiplied(
                    size,
                    decoded.as_raw(),
                ))
            })();
            let _ = tx.send(DesignTextureResult {
                project_id,
                revision_id,
                max_dimension,
                result,
            });
        });
    }

    fn start_design_event_poll(&mut self) {
        if self.design.event_rx.is_some()
            || self.project_id.is_empty()
            || (!self.design.board_mode && !self.design.center_mode)
        {
            return;
        }
        let project_id = self.project_id.clone();
        let cursor = self.design.event_cursor;
        let (tx, rx) = mpsc::channel();
        self.design.event_rx = Some(rx);
        std::thread::spawn(move || {
            let result =
                DesignStore::open().and_then(|store| store.events(&project_id, cursor, 1_500));
            let _ = tx.send(result);
        });
    }

    pub(super) fn poll_design_workers(&mut self, ctx: &egui::Context) {
        self.poll_design_mutation(ctx);
        if let Some(rx) = &self.design.load_rx {
            match rx.try_recv() {
                Ok(message) => {
                    self.design.load_rx = None;
                    self.design.loading = false;
                    self.design.availability_probe = false;
                    let availability_only = !self.design.board_mode && !self.design.center_mode;
                    if message.project_id == self.project_id
                        && message.project_generation == self.project_generation
                        && message.generation == self.design.load_generation
                    {
                        match message.result {
                            Ok((board, selected_revision_id, comments, draft, cursor)) => {
                                self.design.board = Some(board.clone());
                                self.design.stale_cache = false;
                                if self.design.mutation_error.is_none()
                                    && !self.design.draft_dirty
                                    && self.design.draft_save_rx.is_none()
                                {
                                    self.design.error = None;
                                }
                                self.design.event_cursor = cursor.max(self.design.event_cursor);
                                let current_selection_exists =
                                    !self.design.selected_revision_id.is_empty()
                                        && board.scenes.iter().flat_map(|scene| &scene.frames).any(
                                            |frame| {
                                                frame.revisions.iter().any(|revision| {
                                                    revision.revision_id
                                                        == self.design.selected_revision_id
                                                })
                                            },
                                        );
                                if !current_selection_exists {
                                    self.design.selected_revision_id =
                                        selected_revision_id.clone().unwrap_or_default();
                                }
                                if self.design.selected_revision_id
                                    == selected_revision_id.clone().unwrap_or_default()
                                    && (message.requested_revision_id.is_empty()
                                        || message.requested_revision_id
                                            == self.design.selected_revision_id)
                                {
                                    self.design.comments = comments;
                                    if !self.design.draft_dirty {
                                        self.design.draft_text = draft
                                            .as_ref()
                                            .map_or_else(String::new, |draft| draft.body.clone());
                                        if let Some(draft) = draft {
                                            self.design.kind = draft.kind;
                                            self.design.anchor = draft.anchor;
                                        }
                                    }
                                } else if !self.design.selected_revision_id.is_empty() {
                                    self.design.refresh_at =
                                        Instant::now() - Duration::from_secs(5);
                                }
                                if !availability_only {
                                    if !self.design.selected_revision_id.is_empty() {
                                        self.queue_design_texture(
                                            &self.design.selected_revision_id.clone(),
                                            1800,
                                        );
                                    }
                                    for revision in board
                                        .scenes
                                        .iter()
                                        .flat_map(|scene| &scene.frames)
                                        .map(|frame| &frame.current)
                                    {
                                        self.queue_design_texture(&revision.revision_id, 320);
                                    }
                                    if let Some(previous) = self.design_selected_previous_revision()
                                    {
                                        self.queue_design_texture(&previous, 900);
                                    }
                                }
                            }
                            Err(error) => self.design.error = Some(error),
                        }
                    }
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.design.load_rx = None;
                    self.design.loading = false;
                    self.design.availability_probe = false;
                    self.design.error =
                        Some("Le chargement de la planche s’est interrompu.".into());
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(120)),
            }
        }

        if let Some(rx) = &self.design.event_rx {
            match rx.try_recv() {
                Ok(Ok(page)) => {
                    self.design.event_rx = None;
                    self.design.event_cursor = self.design.event_cursor.max(page.next_event_id);
                    if !page.events.is_empty() {
                        self.design.refresh_after_events = true;
                    }
                    ctx.request_repaint();
                }
                Ok(Err(error)) => {
                    self.design.event_rx = None;
                    self.design.error = Some(error);
                }
                Err(TryRecvError::Disconnected) => self.design.event_rx = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }

        if let Some(rx) = &self.design.texture_rx {
            match rx.try_recv() {
                Ok(message) => {
                    self.design.texture_rx = None;
                    let key = (message.revision_id.clone(), message.max_dimension);
                    self.design.texture_pending.remove(&key);
                    if message.project_id == self.project_id {
                        match message.result {
                            Ok(image) => {
                                self.design.texture_cache.insert(
                                    key.clone(),
                                    ctx.load_texture(
                                        format!("design-frame-{}-{}", key.0, key.1),
                                        image,
                                        egui::TextureOptions::LINEAR,
                                    ),
                                );
                                self.design.texture_errors.remove(&key);
                            }
                            Err(error) => {
                                self.design.texture_errors.insert(key, error.clone());
                                self.design.error = Some(error);
                            }
                        }
                    }
                    self.start_next_design_texture();
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.design.texture_rx = None;
                    self.start_next_design_texture();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(180)),
            }
        }

        let draft_save_result = self
            .design
            .draft_save_rx
            .as_ref()
            .map(|receiver| receiver.try_recv());
        if let Some(result) = draft_save_result {
            match result {
                Ok(message) => {
                    self.design.draft_save_rx = None;
                    let current = message.project_id == self.project_id
                        && message.project_generation == self.project_generation
                        && message.revision_id == self.design.selected_revision_id
                        && self.design.draft_saving_revision == Some(message.draft_revision);
                    if current {
                        self.design.draft_saving_revision = None;
                        match message.result {
                            Ok(()) => {
                                self.design.draft_save_error = None;
                                if self.design.draft_revision == message.draft_revision {
                                    self.design.draft_dirty = false;
                                    self.design.draft_save_at = None;
                                } else if self.design.draft_dirty {
                                    self.design.draft_save_at = Some(Instant::now());
                                }
                                if self.design.mutation_error.is_none() {
                                    self.design.error = None;
                                }
                            }
                            Err(error) => {
                                self.design.draft_dirty = true;
                                self.design.draft_save_at = None;
                                self.design.draft_save_error = Some(error.clone());
                                self.design.error = Some(error);
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                Err(TryRecvError::Disconnected) => {
                    self.design.draft_save_rx = None;
                    self.design.draft_saving_revision = None;
                    self.design.draft_dirty = true;
                    self.design.draft_save_at = None;
                    let error = "La sauvegarde du brouillon de frame s’est interrompue.".to_owned();
                    self.design.draft_save_error = Some(error.clone());
                    self.design.error = Some(error);
                    ctx.request_repaint();
                }
                Err(TryRecvError::Empty) => {}
            }
        }

        if self.design.draft_dirty
            && self.design.draft_save_rx.is_none()
            && self
                .design
                .draft_save_at
                .is_some_and(|at| Instant::now() >= at)
            && !self.design.selected_revision_id.is_empty()
        {
            let draft = DesignCommentDraft {
                project_id: self.project_id.clone(),
                revision_id: self.design.selected_revision_id.clone(),
                body: self.design.draft_text.clone(),
                kind: self.design.kind,
                anchor: self.design.anchor.clone(),
            };
            let revision = self.design.draft_revision;
            let project_id = self.project_id.clone();
            let project_generation = self.project_generation;
            let revision_id = self.design.selected_revision_id.clone();
            self.design.draft_saving_revision = Some(revision);
            self.design.draft_save_at = None;
            let (tx, rx) = mpsc::channel();
            self.design.draft_save_rx = Some(rx);
            std::thread::spawn(move || {
                let result =
                    DesignStore::open().and_then(|mut store| store.save_comment_draft(&draft));
                let _ = tx.send(DesignDraftSaveResult {
                    project_id,
                    project_generation,
                    revision_id,
                    draft_revision: revision,
                    result,
                });
            });
        }
        if self.design.draft_dirty
            && self.design.draft_save_rx.is_none()
            && self.design.draft_save_error.is_none()
            && !self.design.selected_revision_id.is_empty()
            && let Some(deadline) = self.design.draft_save_at {
                ctx.request_repaint_after(
                    deadline
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(250)),
                );
            }

        if self.design.refresh_after_events && self.design.load_rx.is_none() {
            self.design.refresh_after_events = false;
            self.refresh_design(true);
        }
        self.start_design_event_poll();
        if self.design.board_mode || self.design.center_mode {
            self.refresh_design(false);
        }
    }

    fn design_selected_previous_revision(&self) -> Option<String> {
        self.design
            .board
            .as_ref()?
            .scenes
            .iter()
            .flat_map(|scene| &scene.frames)
            .flat_map(|frame| &frame.revisions)
            .find(|revision| revision.revision_id == self.design.selected_revision_id)
            .and_then(|revision| revision.previous_revision_id.clone())
    }
}

impl DesignMutation {
    fn identity(&self) -> DesignMutationIdentity {
        match self {
            Self::Publish {
                draft,
                draft_revision,
            } => DesignMutationIdentity {
                revision_id: Some(draft.revision_id.clone()),
                comment_id: None,
                comment_revision: None,
                draft_revision: Some(*draft_revision),
                board_revision: None,
            },
            Self::AcceptCorrection {
                comment_id,
                revision_id,
                comment_revision,
            }
            | Self::ResolveComment {
                comment_id,
                revision_id,
                comment_revision,
            } => DesignMutationIdentity {
                revision_id: Some(revision_id.clone()),
                comment_id: Some(comment_id.clone()),
                comment_revision: Some(*comment_revision),
                draft_revision: None,
                board_revision: None,
            },
            Self::RequestRework {
                comment_id,
                revision_id,
                comment_revision,
                rework_revision,
                ..
            } => DesignMutationIdentity {
                revision_id: Some(revision_id.clone()),
                comment_id: Some(comment_id.clone()),
                comment_revision: Some(*comment_revision),
                draft_revision: Some(*rework_revision),
                board_revision: None,
            },
            Self::ApproveBoard {
                expected_board_revision,
            } => DesignMutationIdentity {
                revision_id: None,
                comment_id: None,
                comment_revision: None,
                draft_revision: None,
                board_revision: Some(*expected_board_revision),
            },
        }
    }
}

fn run_design_mutation(request: &DesignMutationRequest) -> Result<DesignMutationOutput, String> {
    let mut store = DesignStore::open()?;
    match &request.mutation {
        DesignMutation::Publish { draft, .. } => {
            if draft.project_id != request.project_id
                || draft.revision_id != request.selected_revision_id
            {
                return Err("La frame sélectionnée a changé avant la publication.".into());
            }
            if let Some(comment) = store
                .comments(&request.project_id, &draft.revision_id, 0, 250)?
                .into_iter()
                .find(|comment| {
                    comment.created_at_ms >= request.started_at_ms
                        && comment.body == draft.body
                        && comment.kind == draft.kind
                        && comment.anchor == draft.anchor
                })
            {
                return Ok(DesignMutationOutput::Comment(comment));
            }
            store
                .publish_comment(draft)
                .map(DesignMutationOutput::Comment)
        }
        DesignMutation::AcceptCorrection {
            comment_id,
            revision_id,
            comment_revision,
        } => {
            let comment = find_design_comment(&store, request, comment_id, revision_id)?;
            if comment.status == "resolved" {
                return Ok(DesignMutationOutput::Comment(comment));
            }
            if comment.revision != *comment_revision {
                return Err("La remarque a changé depuis sa lecture; actualise la frame avant de réessayer.".into());
            }
            store
                .accept_correction(&request.project_id, comment_id)
                .map(DesignMutationOutput::Comment)
        }
        DesignMutation::RequestRework {
            comment_id,
            revision_id,
            comment_revision,
            body,
            ..
        } => {
            let comment = find_design_comment(&store, request, comment_id, revision_id)?;
            if comment.revision == comment_revision.saturating_add(1)
                && comment.body == *body
                && comment.status == "pending"
            {
                return Ok(DesignMutationOutput::Comment(comment));
            }
            if comment.revision != *comment_revision {
                return Err("La remarque a changé depuis sa lecture; actualise la frame avant de réessayer.".into());
            }
            store
                .request_rework(&request.project_id, comment_id, body)
                .map(DesignMutationOutput::Comment)
        }
        DesignMutation::ResolveComment {
            comment_id,
            revision_id,
            comment_revision,
        } => {
            let comment = find_design_comment(&store, request, comment_id, revision_id)?;
            if comment.status == "resolved" {
                return Ok(DesignMutationOutput::Comment(comment));
            }
            if comment.revision != *comment_revision {
                return Err("La remarque a changé depuis sa lecture; actualise la frame avant de réessayer.".into());
            }
            store
                .resolve_comment(&request.project_id, comment_id)
                .map(DesignMutationOutput::Comment)
        }
        DesignMutation::ApproveBoard {
            expected_board_revision,
        } => {
            let board = store.board(&request.project_id)?;
            if board.revision != *expected_board_revision {
                if board.approval_current
                    && board.approved_revision == Some(*expected_board_revision)
                {
                    return Ok(DesignMutationOutput::Approved(*expected_board_revision));
                }
                return Err(
                    "La planche a changé depuis son affichage; actualise-la avant de la valider."
                        .into(),
                );
            }
            if board.approval_current && board.approved_revision == Some(*expected_board_revision) {
                return Ok(DesignMutationOutput::Approved(*expected_board_revision));
            }
            if !board.can_approve {
                return Err(board
                    .block_reason
                    .unwrap_or_else(|| "La planche ne peut pas encore être validée.".into()));
            }
            store
                .approve_board(&request.project_id)
                .map(|receipt| DesignMutationOutput::Approved(receipt.board_revision))
        }
    }
}

fn find_design_comment(
    store: &DesignStore,
    request: &DesignMutationRequest,
    comment_id: &str,
    revision_id: &str,
) -> Result<DesignComment, String> {
    if revision_id.is_empty() {
        return Err("La remarque n’a plus de frame de conception associée.".into());
    }
    if revision_id != request.selected_revision_id {
        return Err("La frame sélectionnée a changé depuis la lecture de la remarque.".into());
    }
    store
        .comments(&request.project_id, revision_id, 0, 250)?
        .into_iter()
        .find(|comment| comment.comment_id == comment_id)
        .ok_or_else(|| "La remarque ne relève plus de la frame sélectionnée.".into())
}

fn is_current_design_mutation(
    project_id: &str,
    project_generation: u64,
    selected_revision_id: &str,
    generation: u64,
    request: &DesignMutationRequest,
    message: &DesignMutationResult,
) -> bool {
    message.project_id == project_id
        && message.project_generation == project_generation
        && message.selected_revision_id == selected_revision_id
        && message.generation == generation
        && request.project_id == message.project_id
        && request.project_generation == message.project_generation
        && request.selected_revision_id == message.selected_revision_id
        && request.mutation.identity() == message.identity
}

fn replace_design_comment(comments: &mut Vec<DesignComment>, updated: DesignComment) {
    if let Some(comment) = comments
        .iter_mut()
        .find(|comment| comment.comment_id == updated.comment_id)
    {
        *comment = updated;
    } else {
        comments.push(updated);
    }
}

fn unix_time_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}
