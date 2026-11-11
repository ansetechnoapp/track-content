use std::sync::mpsc::{self, TryRecvError};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use super::*;

#[derive(Clone)]
pub(super) enum RenderMutation {
    SetCommentSelection {
        comment_id: String,
        revision: u64,
        selected: bool,
    },
    EditComment {
        comment_id: String,
        revision: u64,
        body: String,
    },
    ReopenComment {
        comment_id: String,
        revision: u64,
    },
    ReopenAndSelectComment {
        comment_id: String,
        revision: u64,
    },
    ResolveComment {
        comment_id: String,
        revision: u64,
    },
    WithdrawComment {
        comment_id: String,
        revision: u64,
    },
    CreateBatch {
        request_id: String,
        general_instruction: String,
    },
    CreateComment {
        draft: CommentDraft,
        draft_revision: u64,
    },
}

#[derive(Clone)]
pub(super) struct RenderMutationRequest {
    project_id: String,
    project_generation: u64,
    version_id: String,
    target_version_id: String,
    return_to_version_id: Option<String>,
    started_at_ms: i64,
    mutation: RenderMutation,
}

pub(super) struct RenderMutationResult {
    project_id: String,
    project_generation: u64,
    version_id: String,
    target_version_id: String,
    generation: u64,
    identity: RenderMutationIdentity,
    result: Result<RenderMutationOutput, String>,
}

pub(super) struct ImportFilePickerMessage {
    project_id: String,
    project_generation: u64,
    render_id: String,
    generation: u64,
    path: Option<PathBuf>,
}

pub(super) struct CommentHistoryMessage {
    project_id: String,
    project_generation: u64,
    comment_id: String,
    generation: u64,
    result: Result<Vec<(u64, String, i64)>, String>,
}

pub(super) struct VersionExportMessage {
    project_id: String,
    project_generation: u64,
    version: Version,
    generation: u64,
    result: Result<Option<String>, String>,
}

enum RenderMutationOutput {
    Unit,
    Comment(Comment),
    Batch(crate::editing_studio::CorrectionBatch),
}

impl Workspace {
    pub fn request_import_file(&mut self, ctx: &egui::Context) {
        if self.import_picker_rx.is_some() || self.project_id.is_empty() {
            return;
        }
        if self
            .import_picker_error
            .take()
            .is_some_and(|error| self.notice.as_deref() == Some(error.as_str()))
        {
            self.notice = None;
        }
        self.import_picker_generation = self.import_picker_generation.wrapping_add(1);
        let generation = self.import_picker_generation;
        let project_id = self.project_id.clone();
        let project_generation = self.project_generation;
        let render_id = self.render_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.import_picker_rx = Some(rx);
        self.import_picker_error = None;
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("studio-render-file-dialog".into())
            .spawn(move || {
                let path = rfd::FileDialog::new()
                    .add_filter("Vidéo MP4", &["mp4"])
                    .pick_file();
                let _ = tx.send(ImportFilePickerMessage {
                    project_id,
                    project_generation,
                    render_id,
                    generation,
                    path,
                });
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.import_picker_rx = None;
            let message = format!("Impossible d’ouvrir le sélecteur de fichier : {error}");
            self.import_picker_error = Some(message.clone());
            self.notice = Some(message);
        }
    }

    pub fn retry_import_file_request(&mut self, ctx: &egui::Context) {
        self.request_import_file(ctx);
    }

    pub fn import_file_request_failed(&self) -> bool {
        self.import_picker_error.is_some()
    }

    pub fn dismiss_import_file_request_error(&mut self) {
        self.import_picker_error = None;
    }

    fn poll_import_file_picker(&mut self, ctx: &egui::Context) -> bool {
        match self.import_picker_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.import_picker_rx = None;
                let is_current = message.generation == self.import_picker_generation
                    && message.project_generation == self.project_generation
                    && message.project_id == self.project_id
                    && message.render_id == self.render_id;
                if is_current {
                    if let Some(path) = message.path {
                        self.import_picker_error = None;
                        self.import_path = Some(path);
                        self.import_target_new = self.render_id.is_empty();
                        self.import_render_id = self.render_id.clone();
                        self.import_render_name.clear();
                        self.import_dialog_open = true;
                        self.import_feedback = None;
                    }
                }
                ctx.request_repaint();
                false
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.import_picker_rx = None;
                let message = "Le sélecteur de fichier s’est interrompu.".to_owned();
                self.import_picker_error = Some(message.clone());
                self.notice = Some(message);
                ctx.request_repaint();
                false
            }
            Some(Err(TryRecvError::Empty)) => true,
            None => false,
        }
    }

    pub fn ensure_comment_history(&mut self, ctx: &egui::Context) {
        let Some(comment_id) = self.history_comment_id.clone() else {
            return;
        };
        let key = (self.project_id.clone(), comment_id.clone());
        if self.project_id.is_empty() || self.history_read_key.as_ref() == Some(&key) {
            return;
        }
        self.request_comment_history(&comment_id, ctx);
    }

    pub fn retry_comment_history(&mut self, ctx: &egui::Context) {
        let Some(comment_id) = self.history_comment_id.clone() else {
            return;
        };
        self.history_read_key = None;
        self.request_comment_history(&comment_id, ctx);
    }

    fn request_comment_history(&mut self, comment_id: &str, ctx: &egui::Context) {
        if self.project_id.is_empty() || self.history_read_rx.is_some() {
            return;
        }
        self.history_read_generation = self.history_read_generation.wrapping_add(1);
        let generation = self.history_read_generation;
        let project_id = self.project_id.clone();
        let project_generation = self.project_generation;
        let comment_id = comment_id.to_owned();
        self.history_read_key = Some((project_id.clone(), comment_id.clone()));
        self.history_revisions.clear();
        self.history_read_error = None;
        let worker_project_id = project_id.clone();
        let worker_comment_id = comment_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.history_read_rx = Some(rx);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("studio-comment-history-read".into())
            .spawn(move || {
                let result = StudioStore::open().and_then(|store| {
                    store.comment_revisions(&worker_project_id, &worker_comment_id)
                });
                let _ = tx.send(CommentHistoryMessage {
                    project_id,
                    project_generation,
                    comment_id,
                    generation,
                    result,
                });
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.history_read_rx = None;
            self.history_read_error = Some(format!(
                "Impossible de lancer la lecture de l’historique : {error}"
            ));
        }
    }

    pub fn close_comment_history(&mut self) {
        self.history_read_generation = self.history_read_generation.wrapping_add(1);
        self.history_comment_id = None;
        self.history_read_rx = None;
        self.history_read_key = None;
        self.history_revisions.clear();
        self.history_read_error = None;
    }

    pub fn comment_history_pending(&self) -> bool {
        self.history_read_rx.is_some()
    }

    pub fn comment_history_rows(&self) -> &[(u64, String, i64)] {
        &self.history_revisions
    }

    pub fn comment_history_error(&self) -> Option<&str> {
        self.history_read_error.as_deref()
    }

    pub fn start_version_export(&mut self, version: &Version, ctx: &egui::Context) {
        let project_id = self.project_id.clone();
        let project_generation = self.project_generation;
        self.start_version_export_for_context(project_id, project_generation, version, ctx);
    }

    fn start_version_export_for_context(
        &mut self,
        project_id: String,
        project_generation: u64,
        version: &Version,
        ctx: &egui::Context,
    ) {
        if self.export_rx.is_some() {
            return;
        }
        self.export_generation = self.export_generation.wrapping_add(1);
        let generation = self.export_generation;
        let version = version.clone();
        self.export_retry_version = Some((project_id.clone(), project_generation, version.clone()));
        self.export_status = Some(format!(
            "Préparation de l’export de la version {}…",
            version.version_number
        ));
        let (tx, rx) = mpsc::sync_channel(1);
        self.export_rx = Some(rx);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("studio-version-export".into())
            .spawn(move || {
                let result = rfd::FileDialog::new()
                    .set_file_name(format!("version-{}.mp4", version.version_number))
                    .save_file()
                    .map(|path| export_version_file(&version, path))
                    .transpose();
                let _ = tx.send(VersionExportMessage {
                    project_id,
                    project_generation,
                    version,
                    generation,
                    result,
                });
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.export_rx = None;
            self.export_status = Some(format!(
                "Échec de l’export : impossible de lancer le sélecteur de fichier ({error})."
            ));
        }
    }

    pub fn retry_version_export(&mut self, ctx: &egui::Context) {
        let Some((project_id, project_generation, version)) = self.export_retry_version.clone()
        else {
            return;
        };
        self.start_version_export_for_context(project_id, project_generation, &version, ctx);
    }

    pub fn version_export_retry_available(&self) -> bool {
        self.export_rx.is_none() && self.export_retry_version.is_some()
    }

    pub fn version_export_pending(&self) -> bool {
        self.export_rx.is_some()
    }

    fn poll_version_export(&mut self, ctx: &egui::Context) -> bool {
        match self.export_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.export_rx = None;
                if message.generation == self.export_generation {
                    let version_number = message.version.version_number;
                    let project_context = if message.project_generation == self.project_generation {
                        format!("projet {}", message.project_id)
                    } else {
                        format!("ancien contexte du projet {}", message.project_id)
                    };
                    let operation = match message.result {
                        Ok(Some(path)) => {
                            self.export_retry_version = None;
                            Some(format!(
                                "Version {version_number} du {project_context} enregistrée dans {path}"
                            ))
                        }
                        Ok(None) => {
                            self.export_retry_version = None;
                            None
                        }
                        Err(error) => Some(format!(
                            "Échec de l’export de la version {version_number} du {project_context} : {error}"
                        )),
                    };
                    self.export_status = operation;
                }
                ctx.request_repaint();
                false
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.export_rx = None;
                self.export_status =
                    Some("Le travailleur d’export s’est interrompu; vous pouvez réessayer.".into());
                ctx.request_repaint();
                false
            }
            Some(Err(TryRecvError::Empty)) => true,
            None => false,
        }
    }

    pub fn refresh(&mut self, force: bool) {
        if self.project_id.is_empty()
            || (!force && self.render_read_rx.is_some())
            || (!force && self.refresh_at.elapsed() < Duration::from_secs(5))
        {
            return;
        }
        self.refresh_at = Instant::now();
        let project_id = self.project_id.clone();
        self.render_read_generation = self.render_read_generation.wrapping_add(1);
        let generation = self.render_read_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.render_read_rx = Some(rx);
        std::thread::spawn(move || {
            let result =
                StudioStore::open().and_then(|store| store.list_renders(&project_id, 0, 100));
            let _ = tx.send(ProjectReadResult {
                project_id,
                generation,
                result,
            });
        });
    }

    pub fn refresh_selected_render(&mut self) {
        self.request_versions(false);
    }

    pub fn refresh_version(&mut self) {
        self.request_comments(false);
    }

    pub fn retry_review_reads(&mut self) {
        self.refresh(true);
        self.request_versions(true);
        self.request_comments(true);
        self.request_draft(true);
        self.request_event_poll(true);
        self.request_correction_review(true);
        self.begin_index_if_needed();
    }

    pub fn review_reads_pending(&self) -> bool {
        self.render_read_rx.is_some()
            || self.version_read_rx.is_some()
            || self.comments_read_rx.is_some()
            || self.draft_read_rx.is_some()
            || self.event_read_rx.is_some()
            || self.correction_read_rx.is_some()
            || self.history_read_rx.is_some()
    }

    pub fn visible_review_error(&self) -> Option<&str> {
        self.review_read_errors
            .values()
            .next()
            .map(String::as_str)
            .or(self.refresh_error.as_deref())
    }

    fn set_review_read_error(&mut self, kind: ReviewReadKind, error: String) {
        self.review_read_errors.insert(kind, error);
    }

    fn clear_review_read_error(&mut self, kind: ReviewReadKind) {
        self.review_read_errors.remove(&kind);
    }

    pub fn poll_review_reads(&mut self, ctx: &egui::Context) {
        let mut pending = false;
        let correction_selection_key = self
            .correction_review
            .as_ref()
            .map(|review| (self.project_id.clone(), review.comment_id.clone()));
        if self.correction_selection_key != correction_selection_key {
            self.correction_read_generation = self.correction_read_generation.wrapping_add(1);
            self.correction_read_rx = None;
            self.correction_read_key = None;
            self.correction_selection_key = correction_selection_key;
            self.clear_review_read_error(ReviewReadKind::Correction);
        }

        pending |= self.poll_import_file_picker(ctx);
        pending |= self.poll_comment_history(ctx);
        pending |= self.poll_version_export(ctx);

        match self.render_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.render_read_rx = None;
                if is_current_project_read(&self.project_id, self.render_read_generation, &message)
                {
                    match replace_cache_on_success(&mut self.renders, message.result) {
                        Ok(()) => {
                            self.renders_loaded_project_id = message.project_id.clone();
                            self.clear_review_read_error(ReviewReadKind::Renders);
                            self.refresh_error = None;
                            let keep_render = self
                                .renders
                                .iter()
                                .any(|render| render.render_id == self.render_id);
                            if !keep_render {
                                self.invalidate_render_selection_reads();
                                self.render_id = self
                                    .renders
                                    .first()
                                    .map(|render| render.render_id.clone())
                                    .unwrap_or_default();
                                self.version_id.clear();
                                self.versions.clear();
                                self.comments.clear();
                                self.frame_index = None;
                                self.media_info = None;
                                self.draft_loaded_key = None;
                            }
                            let thumbnail_versions = self
                                .renders
                                .iter()
                                .filter_map(|render| render.latest_version.as_ref())
                                .cloned()
                                .collect::<Vec<_>>();
                            for version in thumbnail_versions {
                                self.enqueue_thumbnail(version);
                            }
                            self.refresh_selected_render();
                        }
                        Err(error) => self.set_review_read_error(
                            ReviewReadKind::Renders,
                            format!(
                                "Impossible de charger les rendus du projet {} : {error}",
                                message.project_id
                            ),
                        ),
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.render_read_rx = None;
                self.set_review_read_error(
                    ReviewReadKind::Renders,
                    "La lecture des rendus s’est interrompue.".into(),
                );
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Empty)) => pending = true,
            None => {}
        }

        match self.version_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.version_read_rx = None;
                self.version_read_key = None;
                if is_current_selection_read(
                    &self.project_id,
                    &self.render_id,
                    self.version_read_generation,
                    &message,
                ) {
                    match replace_cache_on_success(&mut self.versions, message.result) {
                        Ok(()) => {
                            self.clear_review_read_error(ReviewReadKind::Versions);
                            let selected_version = self
                                .versions
                                .iter()
                                .any(|version| version.version_id == self.version_id)
                                .then(|| self.version_id.clone())
                                .or_else(|| {
                                    self.versions
                                        .first()
                                        .map(|version| version.version_id.clone())
                                })
                                .unwrap_or_default();
                            if selected_version != self.version_id {
                                self.invalidate_version_selection_reads();
                                self.version_id = selected_version;
                                self.comments.clear();
                                self.frame_index = None;
                                self.media_info = None;
                                self.indexed_version_id = None;
                                self.loading_version_id = None;
                                self.index_rx = None;
                                self.draft_loaded_key = None;
                            }
                            self.refresh_version();
                        }
                        Err(error) => {
                            self.set_review_read_error(
                                ReviewReadKind::Versions,
                                format!(
                                    "Impossible de charger les versions du rendu {} (projet {}) : {error}",
                                    message.selection_id, message.project_id
                                ),
                            );
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.version_read_rx = None;
                self.version_read_key = None;
                self.set_review_read_error(
                    ReviewReadKind::Versions,
                    "La lecture des versions s’est interrompue.".into(),
                );
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Empty)) => pending = true,
            None => {}
        }

        match self.comments_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.comments_read_rx = None;
                self.comments_read_key = None;
                if is_current_selection_read(
                    &self.project_id,
                    &self.version_id,
                    self.comments_read_generation,
                    &message,
                ) {
                    match replace_cache_on_success(&mut self.comments, message.result) {
                        Ok(()) => {
                            self.clear_review_read_error(ReviewReadKind::Comments);
                            self.refresh_error = None;
                            self.begin_index_if_needed();
                            self.request_draft(false);
                        }
                        Err(error) => {
                            self.set_review_read_error(
                                ReviewReadKind::Comments,
                                format!(
                                    "Impossible de charger les commentaires de la version {} (projet {}) : {error}",
                                    message.selection_id, message.project_id
                                ),
                            );
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.comments_read_rx = None;
                self.comments_read_key = None;
                self.set_review_read_error(
                    ReviewReadKind::Comments,
                    "La lecture des commentaires s’est interrompue.".into(),
                );
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Empty)) => pending = true,
            None => {}
        }

        match self.draft_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.draft_read_rx = None;
                self.draft_read_key = None;
                if is_current_selection_read(
                    &self.project_id,
                    &self.version_id,
                    self.draft_read_generation,
                    &message,
                ) {
                    if message.result.is_ok() {
                        self.clear_review_read_error(ReviewReadKind::Draft);
                    }
                    match message.result {
                        Ok(_) if self.draft_dirty || self.composing => {
                            self.draft_loaded_key =
                                Some((message.project_id, message.selection_id));
                        }
                        Ok(Some(draft)) => {
                            self.draft_loaded_key =
                                Some((message.project_id, message.selection_id));
                            self.draft_target_point = Some(super::super::media::FramePoint {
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
                            self.draft_loaded_key =
                                Some((message.project_id, message.selection_id));
                            self.draft_text.clear();
                            self.draft_anchor = None;
                            self.draft_target_point = None;
                            self.draft_dirty = false;
                            self.composing = false;
                        }
                        Err(error) => {
                            self.set_review_read_error(
                                ReviewReadKind::Draft,
                                format!(
                                    "Impossible de reprendre le brouillon de la version {} (projet {}) : {error}",
                                    message.selection_id, message.project_id
                                ),
                            );
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.draft_read_rx = None;
                self.draft_read_key = None;
                self.set_review_read_error(
                    ReviewReadKind::Draft,
                    "La lecture du brouillon s’est interrompue.".into(),
                );
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Empty)) => pending = true,
            None => {}
        }

        match self.event_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.event_read_rx = None;
                if is_current_project_read(&self.project_id, self.event_read_generation, &message) {
                    match message.result {
                        Ok(event_id) => {
                            self.clear_review_read_error(ReviewReadKind::EventCursor);
                            if event_id != self.last_event_id {
                                self.last_event_id = event_id;
                                self.refresh(true);
                                self.request_correction_review(true);
                            }
                        }
                        Err(error) => {
                            self.set_review_read_error(
                                ReviewReadKind::EventCursor,
                                format!(
                                    "Impossible de vérifier les changements du projet {} : {error}",
                                    message.project_id
                                ),
                            );
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.event_read_rx = None;
                self.set_review_read_error(
                    ReviewReadKind::EventCursor,
                    "La vérification des changements s’est interrompue.".into(),
                );
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Empty)) => pending = true,
            None => {}
        }

        match self.correction_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.correction_read_rx = None;
                self.correction_read_key = None;
                if is_current_correction_read(
                    &self.project_id,
                    self.correction_review
                        .as_ref()
                        .map(|review| review.comment_id.as_str()),
                    self.correction_read_generation,
                    &message,
                ) {
                    match message.result {
                        Ok(comment) => {
                            self.clear_review_read_error(ReviewReadKind::Correction);
                            if let Some(review) = self.correction_review.as_mut() {
                                review.source_comment = comment;
                            }
                        }
                        Err(error) => {
                            self.set_review_read_error(
                                ReviewReadKind::Correction,
                                format!(
                                    "Impossible de rafraîchir le commentaire de correction {} (projet {}) : {error}",
                                    message.comment_id, message.project_id
                                ),
                            );
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.correction_read_rx = None;
                self.correction_read_key = None;
                self.set_review_read_error(
                    ReviewReadKind::Correction,
                    "La lecture du commentaire de correction s’est interrompue.".into(),
                );
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Empty)) => pending = true,
            None => {}
        }

        if !self.project_id.is_empty()
            && self.event_read_rx.is_none()
            && self.event_poll_at.elapsed() >= Duration::from_secs(1)
        {
            self.request_event_poll(false);
            pending = true;
        }
        pending |= self.review_reads_pending()
            || self.event_read_rx.is_some()
            || self.import_picker_rx.is_some()
            || self.export_rx.is_some();
        if pending {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    fn poll_comment_history(&mut self, ctx: &egui::Context) -> bool {
        match self.history_read_rx.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(message)) => {
                self.history_read_rx = None;
                let is_current = message.generation == self.history_read_generation
                    && message.project_generation == self.project_generation
                    && message.project_id == self.project_id
                    && self.history_comment_id.as_deref() == Some(message.comment_id.as_str());
                if is_current {
                    match message.result {
                        Ok(rows) => {
                            self.history_revisions = rows;
                            self.history_read_error = None;
                        }
                        Err(error) => {
                            self.history_read_error = Some(format!(
                                "Impossible de lire l’historique du commentaire : {error}"
                            ));
                        }
                    }
                }
                ctx.request_repaint();
                false
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.history_read_rx = None;
                self.history_read_error =
                    Some("La lecture de l’historique du commentaire s’est interrompue.".into());
                ctx.request_repaint();
                false
            }
            Some(Err(TryRecvError::Empty)) => true,
            None => false,
        }
    }

    pub fn invalidate_review_reads(&mut self) {
        self.cancel_media_index();
        self.render_read_generation = self.render_read_generation.wrapping_add(1);
        self.render_read_rx = None;
        self.version_read_generation = self.version_read_generation.wrapping_add(1);
        self.version_read_rx = None;
        self.version_read_key = None;
        self.comments_read_generation = self.comments_read_generation.wrapping_add(1);
        self.comments_read_rx = None;
        self.comments_read_key = None;
        self.draft_read_generation = self.draft_read_generation.wrapping_add(1);
        self.draft_read_rx = None;
        self.draft_read_key = None;
        self.event_read_generation = self.event_read_generation.wrapping_add(1);
        self.event_read_rx = None;
        self.event_poll_at = Instant::now();
        self.correction_read_generation = self.correction_read_generation.wrapping_add(1);
        self.correction_read_rx = None;
        self.correction_read_key = None;
        self.correction_selection_key = None;
        self.history_read_generation = self.history_read_generation.wrapping_add(1);
        self.history_read_rx = None;
        self.history_read_key = None;
        self.history_revisions.clear();
        self.history_read_error = None;
        self.import_picker_generation = self.import_picker_generation.wrapping_add(1);
        self.import_picker_rx = None;
        self.import_picker_error = None;
        self.review_read_errors.clear();
    }

    fn invalidate_render_selection_reads(&mut self) {
        self.import_picker_generation = self.import_picker_generation.wrapping_add(1);
        self.import_picker_rx = None;
        self.import_picker_error = None;
        self.close_comment_history();
        self.version_read_generation = self.version_read_generation.wrapping_add(1);
        self.version_read_rx = None;
        self.version_read_key = None;
        self.clear_review_read_error(ReviewReadKind::Versions);
        self.invalidate_version_selection_reads();
    }

    fn invalidate_version_selection_reads(&mut self) {
        self.cancel_media_index();
        self.close_comment_history();
        self.comments_read_generation = self.comments_read_generation.wrapping_add(1);
        self.comments_read_rx = None;
        self.comments_read_key = None;
        self.clear_review_read_error(ReviewReadKind::Comments);
        self.draft_read_generation = self.draft_read_generation.wrapping_add(1);
        self.draft_read_rx = None;
        self.draft_read_key = None;
        self.clear_review_read_error(ReviewReadKind::Draft);
    }

    fn request_versions(&mut self, force: bool) {
        if self.project_id.is_empty() || self.render_id.is_empty() {
            self.version_read_generation = self.version_read_generation.wrapping_add(1);
            self.version_read_rx = None;
            self.version_read_key = None;
            self.comments_read_generation = self.comments_read_generation.wrapping_add(1);
            self.comments_read_rx = None;
            self.comments_read_key = None;
            self.draft_read_generation = self.draft_read_generation.wrapping_add(1);
            self.draft_read_rx = None;
            self.draft_read_key = None;
            self.clear_review_read_error(ReviewReadKind::Versions);
            self.clear_review_read_error(ReviewReadKind::Comments);
            self.clear_review_read_error(ReviewReadKind::Draft);
            self.versions.clear();
            self.comments.clear();
            self.version_id.clear();
            return;
        }
        let key = (self.project_id.clone(), self.render_id.clone());
        if !force && self.version_read_key.as_ref() == Some(&key) && self.version_read_rx.is_some()
        {
            return;
        }
        self.version_read_key = Some(key.clone());
        self.version_read_generation = self.version_read_generation.wrapping_add(1);
        let generation = self.version_read_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.version_read_rx = Some(rx);
        std::thread::spawn(move || {
            let result = StudioStore::open()
                .and_then(|store| store.versions_for_project(&key.0, &key.1, 0, 100));
            let _ = tx.send(SelectionReadResult {
                project_id: key.0,
                selection_id: key.1,
                generation,
                result,
            });
        });
    }

    fn request_comments(&mut self, force: bool) {
        if self.project_id.is_empty() || self.version_id.is_empty() {
            self.comments_read_generation = self.comments_read_generation.wrapping_add(1);
            self.comments_read_rx = None;
            self.comments_read_key = None;
            self.draft_read_generation = self.draft_read_generation.wrapping_add(1);
            self.draft_read_rx = None;
            self.draft_read_key = None;
            self.clear_review_read_error(ReviewReadKind::Comments);
            self.clear_review_read_error(ReviewReadKind::Draft);
            self.comments.clear();
            self.frame_index = None;
            self.media_info = None;
            return;
        }
        let key = (self.project_id.clone(), self.version_id.clone());
        if !force
            && self.comments_read_key.as_ref() == Some(&key)
            && self.comments_read_rx.is_some()
        {
            return;
        }
        self.comments_read_key = Some(key.clone());
        self.comments_read_generation = self.comments_read_generation.wrapping_add(1);
        let generation = self.comments_read_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.comments_read_rx = Some(rx);
        std::thread::spawn(move || {
            let result =
                StudioStore::open().and_then(|store| store.comments(&key.0, &key.1, 0, 250));
            let _ = tx.send(SelectionReadResult {
                project_id: key.0,
                selection_id: key.1,
                generation,
                result,
            });
        });
    }

    fn request_draft(&mut self, force: bool) {
        if self.project_id.is_empty() || self.version_id.is_empty() {
            self.draft_read_generation = self.draft_read_generation.wrapping_add(1);
            self.draft_read_rx = None;
            self.draft_read_key = None;
            self.clear_review_read_error(ReviewReadKind::Draft);
            return;
        }
        let key = (self.project_id.clone(), self.version_id.clone());
        if self.draft_loaded_key.as_ref() == Some(&key)
            || self.draft_cancel_key.as_ref() == Some(&key)
            || self.cancelled_draft_key.as_ref() == Some(&key)
        {
            self.draft_loaded_key = Some(key);
            self.clear_review_read_error(ReviewReadKind::Draft);
            return;
        }
        if !force && self.draft_read_key.as_ref() == Some(&key) && self.draft_read_rx.is_some() {
            return;
        }
        self.draft_read_key = Some(key.clone());
        self.draft_read_generation = self.draft_read_generation.wrapping_add(1);
        let generation = self.draft_read_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.draft_read_rx = Some(rx);
        std::thread::spawn(move || {
            let result = StudioStore::open().and_then(|store| store.draft(&key.0, &key.1));
            let _ = tx.send(SelectionReadResult {
                project_id: key.0,
                selection_id: key.1,
                generation,
                result,
            });
        });
    }

    fn request_event_poll(&mut self, force: bool) {
        if self.project_id.is_empty() || (!force && self.event_read_rx.is_some()) {
            return;
        }
        self.event_poll_at = Instant::now();
        self.event_read_generation = self.event_read_generation.wrapping_add(1);
        let generation = self.event_read_generation;
        let project_id = self.project_id.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.event_read_rx = Some(rx);
        std::thread::spawn(move || {
            let result = StudioStore::open().and_then(|store| store.latest_event_id());
            let _ = tx.send(ProjectReadResult {
                project_id,
                generation,
                result,
            });
        });
    }

    fn request_correction_review(&mut self, force: bool) {
        let Some(comment_id) = self
            .correction_review
            .as_ref()
            .map(|review| review.comment_id.clone())
        else {
            self.correction_read_generation = self.correction_read_generation.wrapping_add(1);
            self.correction_read_rx = None;
            self.correction_read_key = None;
            self.correction_selection_key = None;
            self.clear_review_read_error(ReviewReadKind::Correction);
            return;
        };
        if self.project_id.is_empty() {
            return;
        }
        let key = (self.project_id.clone(), comment_id);
        self.correction_selection_key = Some(key.clone());
        if !force
            && self.correction_read_key.as_ref() == Some(&key)
            && self.correction_read_rx.is_some()
        {
            return;
        }
        self.correction_read_key = Some(key.clone());
        self.correction_read_generation = self.correction_read_generation.wrapping_add(1);
        let generation = self.correction_read_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.correction_read_rx = Some(rx);
        std::thread::spawn(move || {
            let result =
                StudioStore::open().and_then(|store| store.comments_for_comment(&key.0, &key.1));
            let _ = tx.send(CorrectionReadResult {
                project_id: key.0,
                comment_id: key.1,
                generation,
                result,
            });
        });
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
        self.cancel_media_index();
        self.index_generation = self.index_generation.wrapping_add(1).max(1);
        let generation = self.index_generation;
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_cancelled = std::sync::Arc::clone(&cancelled);
        let version_id = version.version_id.clone();
        self.loading_version_id = Some(version_id.clone());
        self.index_cancel = Some(cancelled);
        let (tx, rx) = mpsc::channel();
        self.index_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                if worker_cancelled.load(std::sync::atomic::Ordering::Acquire) {
                    return Err("L’indexation du média a été annulée.".into());
                }
                if !super::super::media::hash_file(PathBuf::from(&version.storage_path).as_path())?
                    .eq_ignore_ascii_case(&version.sha256)
                {
                    return Err(
                        "Le MP4 a changé depuis sa présentation; l’index précis est refusé.".into(),
                    );
                }
                if worker_cancelled.load(std::sync::atomic::Ordering::Acquire) {
                    return Err("L’indexation du média a été annulée.".into());
                }
                let (info, index) = super::super::media::inspect_media_cancellable(
                    PathBuf::from(&version.storage_path).as_path(),
                    &worker_cancelled,
                )?;
                if !super::super::media::hash_file(PathBuf::from(&version.storage_path).as_path())?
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
            let _ = tx.send(IndexResult {
                version_id,
                generation,
                result,
            });
        });
    }

    pub(super) fn cancel_media_index(&mut self) {
        if let Some(cancelled) = self.index_cancel.take() {
            cancelled.store(true, std::sync::atomic::Ordering::Release);
        }
        self.index_generation = self.index_generation.wrapping_add(1);
        self.index_rx = None;
        self.loading_version_id = None;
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
    pub fn select_render(&mut self, render_id: &str) -> bool {
        if self.render_id == render_id {
            return true;
        }
        if self.render_mutation_request.is_some() {
            self.notice = Some(
                "Termine ou abandonne l’action Studio en attente avant de changer de rendu.".into(),
            );
            return false;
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
        self.invalidate_render_selection_reads();
        self.render_id = render_id.to_owned();
        self.close_comment_history();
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
        if self.render_mutation_request.is_some() {
            self.notice = Some(
                "Termine ou abandonne l’action Studio en attente avant de changer de version."
                    .into(),
            );
            return false;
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
        self.invalidate_version_selection_reads();
        self.version_id = version_id.to_owned();
        self.close_comment_history();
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

    pub fn set_comment_selection_async(
        &mut self,
        comment_id: &str,
        revision: u64,
        selected: bool,
    ) -> bool {
        self.start_render_mutation(RenderMutation::SetCommentSelection {
            comment_id: comment_id.to_owned(),
            revision,
            selected,
        })
    }

    pub fn edit_comment_async(&mut self, comment_id: &str, revision: u64, body: &str) -> bool {
        self.start_render_mutation(RenderMutation::EditComment {
            comment_id: comment_id.to_owned(),
            revision,
            body: body.to_owned(),
        })
    }

    pub fn reopen_comment_async(&mut self, comment_id: &str, revision: u64) -> bool {
        self.start_render_mutation(RenderMutation::ReopenComment {
            comment_id: comment_id.to_owned(),
            revision,
        })
    }

    pub fn reopen_and_select_comment_async_for_version(
        &mut self,
        comment_id: &str,
        revision: u64,
        target_version_id: &str,
        return_to_version_id: Option<&str>,
    ) -> bool {
        self.start_render_mutation_for_target(
            RenderMutation::ReopenAndSelectComment {
                comment_id: comment_id.to_owned(),
                revision,
            },
            target_version_id,
            return_to_version_id,
        )
    }

    pub fn resolve_comment_async(&mut self, comment_id: &str, revision: u64) -> bool {
        self.start_render_mutation(RenderMutation::ResolveComment {
            comment_id: comment_id.to_owned(),
            revision,
        })
    }

    pub fn resolve_comment_async_for_version(
        &mut self,
        comment_id: &str,
        revision: u64,
        target_version_id: &str,
        return_to_version_id: Option<&str>,
    ) -> bool {
        self.start_render_mutation_for_target(
            RenderMutation::ResolveComment {
                comment_id: comment_id.to_owned(),
                revision,
            },
            target_version_id,
            return_to_version_id,
        )
    }

    pub fn withdraw_comment_async(&mut self, comment_id: &str, revision: u64) -> bool {
        self.start_render_mutation(RenderMutation::WithdrawComment {
            comment_id: comment_id.to_owned(),
            revision,
        })
    }

    pub fn create_batch_async(&mut self) -> bool {
        let request_id = uuid::Uuid::new_v4().to_string();
        self.start_render_mutation(RenderMutation::CreateBatch {
            request_id,
            general_instruction: self.instruction_general.clone(),
        })
    }

    pub fn create_comment_async(&mut self, draft: CommentDraft) -> bool {
        if let Some(error) = self.draft_save_error.as_deref() {
            self.notice = Some(format!(
                "Le brouillon n’a pas été enregistré : {error}. Reprends l’enregistrement depuis le panneau Commentaires avant de publier."
            ));
            return false;
        }
        if self.draft_dirty || self.draft_save_rx.is_some() {
            self.draft_save_at = Some(Instant::now());
            self.notice = Some(
                "Le brouillon est encore en cours d’enregistrement; réessaie après sa confirmation."
                    .into(),
            );
            return false;
        }
        self.start_render_mutation(RenderMutation::CreateComment {
            draft,
            draft_revision: self.draft_revision,
        })
    }

    pub fn retry_render_mutation(&mut self) {
        if self.render_mutation_rx.is_none() && self.render_mutation_request.is_some() {
            self.launch_render_mutation();
        }
    }

    pub fn dismiss_render_mutation_error(&mut self) {
        if self.render_mutation_rx.is_none() {
            self.render_mutation_request = None;
            self.render_mutation_error = None;
        }
    }

    pub fn render_mutation_error(&self) -> Option<&str> {
        self.render_mutation_error.as_deref()
    }

    pub fn render_mutation_pending(&self) -> bool {
        self.render_mutation_rx.is_some()
    }

    pub fn render_mutation_locked(&self) -> bool {
        self.render_mutation_request.is_some()
    }

    fn start_render_mutation(&mut self, mutation: RenderMutation) -> bool {
        let target_version_id = self.version_id.clone();
        self.start_render_mutation_for_target(mutation, &target_version_id, None)
    }

    fn start_render_mutation_for_target(
        &mut self,
        mutation: RenderMutation,
        target_version_id: &str,
        return_to_version_id: Option<&str>,
    ) -> bool {
        if self.project_id.is_empty() || self.version_id.is_empty() {
            self.notice = Some("Sélectionne un projet et une version avant cette action.".into());
            return false;
        }
        if self.render_mutation_request.is_some() || self.render_mutation_rx.is_some() {
            self.notice =
                Some("Une action précédente attend encore sa confirmation ou sa reprise.".into());
            return false;
        }
        self.render_mutation_error = None;
        self.render_mutation_request = Some(RenderMutationRequest {
            project_id: self.project_id.clone(),
            project_generation: self.project_generation,
            version_id: self.version_id.clone(),
            target_version_id: target_version_id.to_owned(),
            return_to_version_id: return_to_version_id.map(str::to_owned),
            started_at_ms: unix_time_ms(),
            mutation,
        });
        self.launch_render_mutation();
        true
    }

    fn launch_render_mutation(&mut self) {
        let Some(request) = self.render_mutation_request.clone() else {
            return;
        };
        self.render_mutation_generation = self.render_mutation_generation.wrapping_add(1);
        let generation = self.render_mutation_generation;
        let (tx, rx) = mpsc::sync_channel(1);
        self.render_mutation_rx = Some(rx);
        std::thread::spawn(move || {
            let result = run_render_mutation(&request);
            let _ = tx.send(RenderMutationResult {
                project_id: request.project_id,
                project_generation: request.project_generation,
                version_id: request.version_id,
                target_version_id: request.target_version_id,
                generation,
                identity: request.mutation.identity(),
                result,
            });
        });
    }

    pub(super) fn poll_render_mutation(&mut self, ctx: &egui::Context) {
        let Some(result) = self
            .render_mutation_rx
            .as_ref()
            .map(|receiver| receiver.try_recv())
        else {
            return;
        };
        match result {
            Ok(message) => {
                self.render_mutation_rx = None;
                let Some(request) = self.render_mutation_request.clone() else {
                    return;
                };
                if !is_current_render_mutation(
                    &self.project_id,
                    self.project_generation,
                    &self.version_id,
                    self.render_mutation_generation,
                    &request,
                    &message,
                ) {
                    let error = "La réponse du Studio appartient à une version ou une génération précédente; vérifie l’état avant de poursuivre.".to_owned();
                    self.render_mutation_error = Some(error.clone());
                    self.notice = Some(error);
                    ctx.request_repaint();
                    return;
                }
                match message.result {
                    Err(error) => {
                        self.render_mutation_error = Some(error.clone());
                        self.notice = Some(error);
                    }
                    Ok(output) => {
                        self.render_mutation_error = None;
                        self.render_mutation_request = None;
                        match (&request.mutation, output) {
                            (
                                RenderMutation::CreateComment {
                                    draft,
                                    draft_revision,
                                },
                                RenderMutationOutput::Comment(comment),
                            ) => {
                                self.comments.push(comment);
                                self.comments.sort_by_key(|comment| comment.timestamp_us);
                                if self.draft_revision == *draft_revision
                                    && self.draft_text == draft.body
                                {
                                    self.clear_composer_state();
                                    self.notice =
                                        Some("Commentaire enregistré sur son image exacte.".into());
                                } else {
                                    self.notice = Some(
                                        "Commentaire enregistré; le nouveau brouillon reste ouvert."
                                            .into(),
                                    );
                                }
                                self.refresh(true);
                                self.refresh_version();
                            }
                            (
                                RenderMutation::CreateBatch { .. },
                                RenderMutationOutput::Batch(batch),
                            ) => {
                                if let RenderMutation::CreateBatch {
                                    general_instruction,
                                    ..
                                } = &request.mutation
                                    && self.instruction_general == *general_instruction
                                {
                                    self.batch_dialog_open = false;
                                    self.instruction_general.clear();
                                }
                                self.notice = Some(format!(
                                    "Demande {} créée : en attente de prise en charge par un agent.",
                                    batch.batch_id
                                ));
                                self.refresh(true);
                                self.refresh_version();
                            }
                            (
                                RenderMutation::EditComment {
                                    comment_id,
                                    revision,
                                    body,
                                },
                                RenderMutationOutput::Unit,
                            ) => {
                                if self.editing_comment.as_ref()
                                    == Some(&(comment_id.clone(), *revision, body.clone()))
                                {
                                    self.editing_comment = None;
                                }
                                self.notice = Some(
                                    "Modification enregistrée; l’ancienne révision reste consultable."
                                        .into(),
                                );
                                self.refresh(true);
                                self.refresh_version();
                            }
                            (RenderMutation::ResolveComment { .. }, RenderMutationOutput::Unit) => {
                                self.notice = Some("Correction validée.".into());
                                if let Some(version_id) = request.return_to_version_id.as_deref() {
                                    if self.select_version(version_id) {
                                        self.correction_review = None;
                                    }
                                } else {
                                    self.correction_review = None;
                                }
                                self.refresh(true);
                                self.refresh_version();
                            }
                            (
                                RenderMutation::ReopenAndSelectComment { .. },
                                RenderMutationOutput::Unit,
                            ) => {
                                self.notice = Some(
                                    "Remarque rouverte et sélectionnée pour une nouvelle demande."
                                        .into(),
                                );
                                if let Some(version_id) = request.return_to_version_id.as_deref() {
                                    if self.select_version(version_id) {
                                        self.correction_review = None;
                                    }
                                }
                                self.refresh(true);
                                self.refresh_version();
                            }
                            (_, RenderMutationOutput::Unit) => {
                                self.refresh(true);
                                self.refresh_version();
                            }
                            _ => {
                                self.render_mutation_error = Some(
                                    "La réponse du Studio ne correspond pas à l’action demandée."
                                        .into(),
                                );
                                self.notice = self.render_mutation_error.clone();
                                return;
                            }
                        }
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.render_mutation_rx = None;
                let error = "Le worker de mutation Studio s’est interrompu.".to_owned();
                self.render_mutation_error = Some(error.clone());
                self.notice = Some(error);
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }
    }
}

impl RenderMutation {
    fn identity(&self) -> RenderMutationIdentity {
        match self {
            Self::SetCommentSelection {
                comment_id,
                revision,
                ..
            }
            | Self::EditComment {
                comment_id,
                revision,
                ..
            }
            | Self::ReopenComment {
                comment_id,
                revision,
            }
            | Self::ReopenAndSelectComment {
                comment_id,
                revision,
            }
            | Self::ResolveComment {
                comment_id,
                revision,
            }
            | Self::WithdrawComment {
                comment_id,
                revision,
            } => RenderMutationIdentity {
                comment_id: Some(comment_id.clone()),
                comment_revision: Some(*revision),
                draft_revision: None,
                request_id: None,
            },
            Self::CreateBatch { request_id, .. } => RenderMutationIdentity {
                comment_id: None,
                comment_revision: None,
                draft_revision: None,
                request_id: Some(request_id.clone()),
            },
            Self::CreateComment { draft_revision, .. } => RenderMutationIdentity {
                comment_id: None,
                comment_revision: None,
                draft_revision: Some(*draft_revision),
                request_id: None,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RenderMutationIdentity {
    comment_id: Option<String>,
    comment_revision: Option<u64>,
    draft_revision: Option<u64>,
    request_id: Option<String>,
}

fn run_render_mutation(request: &RenderMutationRequest) -> Result<RenderMutationOutput, String> {
    let mut store = StudioStore::open()?;
    match &request.mutation {
        RenderMutation::SetCommentSelection {
            comment_id,
            revision,
            selected,
        } => {
            verify_render_comment(&store, request, comment_id, *revision)?;
            store.toggle_comment_selection(&request.project_id, comment_id, *selected)?;
            Ok(RenderMutationOutput::Unit)
        }
        RenderMutation::EditComment {
            comment_id,
            revision,
            body,
        } => {
            let comment = find_render_comment(&store, request, comment_id)?;
            if comment.revision != *revision {
                if comment.revision == revision.saturating_add(1)
                    && comment.body == *body
                    && comment.status == "needs_correction"
                {
                    return Ok(RenderMutationOutput::Unit);
                }
                return Err("Le commentaire a changé depuis sa lecture; actualise la version avant de réessayer.".into());
            }
            store.edit_comment(&request.project_id, comment_id, *revision, body)?;
            Ok(RenderMutationOutput::Unit)
        }
        RenderMutation::ReopenComment {
            comment_id,
            revision,
        } => {
            let comment = verify_render_comment(&store, request, comment_id, *revision)?;
            if comment.status == "needs_correction" {
                return Ok(RenderMutationOutput::Unit);
            }
            store.reopen_comment(&request.project_id, comment_id, *revision)?;
            Ok(RenderMutationOutput::Unit)
        }
        RenderMutation::ReopenAndSelectComment {
            comment_id,
            revision,
        } => {
            let comment = find_render_comment(&store, request, comment_id)?;
            if comment.revision != *revision {
                return Err("Le commentaire a changé depuis sa lecture; actualise la version avant de réessayer.".into());
            }
            if comment.status != "needs_correction" {
                store.reopen_comment(&request.project_id, comment_id, *revision)?;
            }
            store.toggle_comment_selection(&request.project_id, comment_id, true)?;
            Ok(RenderMutationOutput::Unit)
        }
        RenderMutation::ResolveComment {
            comment_id,
            revision,
        } => {
            let comment = verify_render_comment(&store, request, comment_id, *revision)?;
            if comment.status == "resolved" {
                return Ok(RenderMutationOutput::Unit);
            }
            store.resolve_comment(&request.project_id, comment_id, *revision)?;
            Ok(RenderMutationOutput::Unit)
        }
        RenderMutation::WithdrawComment {
            comment_id,
            revision,
        } => {
            let comment = verify_render_comment(&store, request, comment_id, *revision)?;
            if comment.status == "withdrawn" {
                return Ok(RenderMutationOutput::Unit);
            }
            store.withdraw_comment(&request.project_id, comment_id, *revision)?;
            Ok(RenderMutationOutput::Unit)
        }
        RenderMutation::CreateBatch {
            request_id,
            general_instruction,
        } => store
            .create_batch(
                &request.project_id,
                &request.version_id,
                request_id,
                general_instruction,
            )
            .map(RenderMutationOutput::Batch),
        RenderMutation::CreateComment { draft, .. } => {
            if draft.project_id != request.project_id || draft.version_id != request.version_id {
                return Err("Le brouillon de commentaire a changé de projet ou de version.".into());
            }
            if let Some(comment) = store
                .comments(&request.project_id, &request.version_id, 0, 250)?
                .into_iter()
                .find(|comment| {
                    comment.created_at_ms >= request.started_at_ms
                        && comment.frame_index == draft.frame_index
                        && comment.pts == draft.pts
                        && comment.time_base_num == draft.time_base_num
                        && comment.time_base_den == draft.time_base_den
                        && comment.timestamp_us == draft.timestamp_us
                        && comment.proof_path == draft.proof_path
                        && comment.proof_sha256 == draft.proof_sha256
                        && comment.body == draft.body
                })
            {
                return Ok(RenderMutationOutput::Comment(comment));
            }
            store
                .create_comment(draft)
                .map(RenderMutationOutput::Comment)
        }
    }
}

fn verify_render_comment(
    store: &StudioStore,
    request: &RenderMutationRequest,
    comment_id: &str,
    expected_revision: u64,
) -> Result<Comment, String> {
    let comment = find_render_comment(store, request, comment_id)?;
    if comment.revision != expected_revision {
        return Err(
            "Le commentaire a changé depuis sa lecture; actualise la version avant de réessayer."
                .into(),
        );
    }
    Ok(comment)
}

fn find_render_comment(
    store: &StudioStore,
    request: &RenderMutationRequest,
    comment_id: &str,
) -> Result<Comment, String> {
    store
        .comments(&request.project_id, &request.target_version_id, 0, 250)?
        .into_iter()
        .find(|comment| comment.comment_id == comment_id)
        .ok_or_else(|| "Le commentaire n’appartient plus à la version sélectionnée.".into())
}

fn export_version_file(version: &Version, path: PathBuf) -> Result<String, String> {
    let source = PathBuf::from(&version.storage_path);
    if !crate::editing_studio::hash_file(&source)?.eq_ignore_ascii_case(&version.sha256) {
        return Err("Le rendu a changé depuis sa présentation; la copie est annulée.".into());
    }
    let mut input = std::fs::File::open(&source).map_err(|error| {
        format!(
            "Impossible d’ouvrir le rendu source {} : {error}",
            source.display()
        )
    })?;
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| {
            format!(
                "La destination {} existe déjà ou ne peut pas être créée : {error}",
                path.display()
            )
        })?;
    let copy_result = (|| {
        std::io::copy(&mut input, &mut output)
            .map_err(|error| format!("Copie interrompue : {error}"))?;
        output
            .sync_all()
            .map_err(|error| format!("Impossible de finaliser la copie : {error}"))?;
        Ok::<(), String>(())
    })();
    drop(output);
    if let Err(error) = copy_result {
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    match crate::editing_studio::hash_file(&path) {
        Ok(hash) if hash.eq_ignore_ascii_case(&version.sha256) => Ok(path.display().to_string()),
        Ok(_) => {
            let _ = std::fs::remove_file(&path);
            Err("La copie créée ne correspond pas au rendu d’origine.".into())
        }
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            Err(format!("Impossible de vérifier la copie créée : {error}"))
        }
    }
}

fn unix_time_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn is_current_render_mutation(
    project_id: &str,
    project_generation: u64,
    version_id: &str,
    generation: u64,
    request: &RenderMutationRequest,
    message: &RenderMutationResult,
) -> bool {
    message.project_id == project_id
        && message.project_generation == project_generation
        && message.version_id == version_id
        && message.target_version_id == request.target_version_id
        && message.generation == generation
        && request.project_id == message.project_id
        && request.project_generation == message.project_generation
        && request.version_id == message.version_id
        && request.mutation.identity() == message.identity
}

fn is_current_project_read<T>(
    current_project_id: &str,
    current_generation: u64,
    message: &ProjectReadResult<T>,
) -> bool {
    message.project_id.as_str() == current_project_id && message.generation == current_generation
}

fn is_current_selection_read<T>(
    current_project_id: &str,
    current_selection_id: &str,
    current_generation: u64,
    message: &SelectionReadResult<T>,
) -> bool {
    message.project_id.as_str() == current_project_id
        && message.selection_id.as_str() == current_selection_id
        && message.generation == current_generation
}

fn is_current_correction_read(
    current_project_id: &str,
    current_comment_id: Option<&str>,
    current_generation: u64,
    message: &CorrectionReadResult,
) -> bool {
    message.project_id.as_str() == current_project_id
        && current_comment_id == Some(message.comment_id.as_str())
        && message.generation == current_generation
}

fn replace_cache_on_success<T>(cache: &mut T, result: Result<T, String>) -> Result<(), String> {
    match result {
        Ok(value) => {
            *cache = value;
            Ok(())
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod review_read_tests {
    use super::*;

    #[test]
    fn project_reads_reject_old_project_and_generation_results() {
        let current = ProjectReadResult {
            project_id: "project-a".into(),
            generation: 8,
            result: Ok(3_i64),
        };
        let stale_generation = ProjectReadResult {
            project_id: "project-a".into(),
            generation: 7,
            result: Ok(2_i64),
        };
        let stale_project = ProjectReadResult {
            project_id: "project-b".into(),
            generation: 8,
            result: Ok(2_i64),
        };

        assert!(is_current_project_read("project-a", 8, &current));
        assert!(!is_current_project_read("project-a", 8, &stale_generation));
        assert!(!is_current_project_read("project-a", 8, &stale_project));
    }

    #[test]
    fn selection_reads_reject_a_result_for_a_previous_selection() {
        let message = SelectionReadResult {
            project_id: "project-a".into(),
            selection_id: "render-old".into(),
            generation: 12,
            result: Ok(Vec::<Version>::new()),
        };

        assert!(!is_current_selection_read(
            "project-a",
            "render-new",
            12,
            &message
        ));
        assert!(!is_current_selection_read(
            "project-a",
            "render-old",
            13,
            &message
        ));
    }

    #[test]
    fn failed_reads_leave_the_last_valid_cache_intact() {
        let mut cache = vec!["last valid value".to_owned()];

        let result = replace_cache_on_success(&mut cache, Err("database busy".into()));

        assert_eq!(result.unwrap_err(), "database busy");
        assert_eq!(cache, vec!["last valid value"]);
    }

    #[test]
    fn clearing_one_read_error_keeps_other_failures_visible() {
        let mut workspace = Workspace::default();
        workspace.set_review_read_error(ReviewReadKind::Versions, "versions failed".into());
        workspace.set_review_read_error(ReviewReadKind::Comments, "comments failed".into());

        workspace.clear_review_read_error(ReviewReadKind::Versions);

        assert_eq!(workspace.visible_review_error(), Some("comments failed"));
    }

    #[test]
    fn correction_reads_require_the_same_project_comment_and_generation() {
        let message = CorrectionReadResult {
            project_id: "project-a".into(),
            comment_id: "comment-a".into(),
            generation: 4,
            result: Err("offline".into()),
        };

        assert!(is_current_correction_read(
            "project-a",
            Some("comment-a"),
            4,
            &message
        ));
        assert!(!is_current_correction_read(
            "project-b",
            Some("comment-a"),
            4,
            &message
        ));
        assert!(!is_current_correction_read(
            "project-a",
            Some("comment-b"),
            4,
            &message
        ));
        assert!(!is_current_correction_read(
            "project-a",
            Some("comment-a"),
            5,
            &message
        ));
    }
}
