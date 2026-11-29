use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

use super::egui;
use super::{
    ACCENT, ACCENT_HOVER, PANEL_RAISED, ROW_SELECTED, SEPARATOR, STATUS_SUCCESS,
    ScriptVisualPreviewKey, ScriptVisualPreviewPixels, ScriptVisualsUiState, TEXT, TEXT_MUTED,
};
use crate::editing_studio::{
    ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
    ScriptVisualRecommendationRole, VisualCandidateKind, Workspace as StudioWorkspace,
};
use egui::{Color32, TextureHandle};

#[path = "gallery/remote_media.rs"]
mod remote_media;
#[path = "gallery/thumbnail_cache.rs"]
mod thumbnail_cache;

use thumbnail_cache::LruCache;

const PREVIEW_WORKERS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum GalleryFilter {
    #[default]
    All,
    Media,
    WebReferences,
    Agent,
    UserSubmitted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CardPlaceholder {
    RemotePending,
    RemoteUnavailable,
    ExternalLink,
    LocalReferenceFile,
    LocalMediaPending,
    LocalMediaUnavailable,
}

struct PreviewTask {
    key: ScriptVisualPreviewKey,
    project_id: String,
    generation: u64,
    kind: VisualCandidateKind,
}

struct PreviewReply {
    key: ScriptVisualPreviewKey,
    project_id: String,
    generation: u64,
    result: Result<ScriptVisualPreviewPixels, String>,
}

struct PreviewJob {
    key: ScriptVisualPreviewKey,
    project_id: String,
    generation: u64,
    receiver: mpsc::Receiver<PreviewReply>,
}

struct RemotePreviewTask {
    key: remote_media::RemoteThumbnailKey,
    project_id: String,
    generation: u64,
}

struct RemotePreviewReply {
    key: remote_media::RemoteThumbnailKey,
    project_id: String,
    generation: u64,
    result: Result<remote_media::PreviewResult, String>,
}

struct RemotePreviewJob {
    key: remote_media::RemoteThumbnailKey,
    project_id: String,
    generation: u64,
    receiver: mpsc::Receiver<RemotePreviewReply>,
}

struct RemoteDownloadReply {
    candidate_id: String,
    source_url: String,
    project_id: String,
    generation: u64,
    result: Result<remote_media::DownloadedMedia, String>,
}

struct RemoteDownloadJob {
    candidate_id: String,
    source_url: String,
    project_id: String,
    generation: u64,
    cancelled: Arc<AtomicBool>,
    receiver: mpsc::Receiver<RemoteDownloadReply>,
}

pub(crate) struct GalleryState {
    filter: GalleryFilter,
    search: String,
    import_url: String,
    thumbnails: LruCache<ScriptVisualPreviewKey, TextureHandle>,
    queue: VecDeque<PreviewTask>,
    jobs: Vec<PreviewJob>,
    errors: Vec<(ScriptVisualPreviewKey, u64, String)>,
    remote_thumbnails: LruCache<remote_media::RemoteThumbnailKey, TextureHandle>,
    remote_queue: VecDeque<RemotePreviewTask>,
    remote_jobs: Vec<RemotePreviewJob>,
    remote_errors: Vec<(remote_media::RemoteThumbnailKey, u64, String)>,
    remote_info: HashMap<remote_media::RemoteThumbnailKey, remote_media::RemoteSourceInfo>,
    download_jobs: Vec<RemoteDownloadJob>,
    download_errors: Vec<(String, String, u64, String)>,
}

impl Default for GalleryState {
    fn default() -> Self {
        Self {
            filter: GalleryFilter::All,
            search: String::new(),
            import_url: String::new(),
            thumbnails: LruCache::default(),
            queue: VecDeque::new(),
            jobs: Vec::new(),
            errors: Vec::new(),
            remote_thumbnails: LruCache::default(),
            remote_queue: VecDeque::new(),
            remote_jobs: Vec::new(),
            remote_errors: Vec::new(),
            remote_info: HashMap::new(),
            download_jobs: Vec::new(),
            download_errors: Vec::new(),
        }
    }
}

impl GalleryState {
    pub(super) fn thumbnail(&mut self, key: &ScriptVisualPreviewKey) -> Option<TextureHandle> {
        self.thumbnails.get(key)
    }

    fn remote_thumbnail(
        &mut self,
        key: &remote_media::RemoteThumbnailKey,
    ) -> Option<TextureHandle> {
        self.remote_thumbnails.get(key)
    }

    fn queue_remote_preview(
        &mut self,
        key: remote_media::RemoteThumbnailKey,
        project_id: &str,
        generation: u64,
    ) {
        if self.remote_thumbnails.contains_key(&key)
            || self.remote_queue.iter().any(|task| task.key == key)
            || self.remote_jobs.iter().any(|job| job.key == key)
            || self
                .remote_errors
                .iter()
                .any(|(stored, failed_generation, _)| {
                    stored == &key && *failed_generation == generation
                })
        {
            return;
        }
        self.remote_errors.retain(|(stored, failed_generation, _)| {
            stored != &key || *failed_generation == generation
        });
        self.remote_queue.push_back(RemotePreviewTask {
            key,
            project_id: project_id.to_owned(),
            generation,
        });
    }

    fn retry_remote_preview(
        &mut self,
        key: remote_media::RemoteThumbnailKey,
        project_id: &str,
        generation: u64,
    ) {
        self.remote_errors.retain(|(stored, failed_generation, _)| {
            stored != &key || *failed_generation != generation
        });
        self.queue_remote_preview(key, project_id, generation);
    }

    fn remote_info(
        &self,
        key: &remote_media::RemoteThumbnailKey,
    ) -> Option<&remote_media::RemoteSourceInfo> {
        self.remote_info.get(key)
    }

    fn remote_is_pending(&self, key: &remote_media::RemoteThumbnailKey) -> bool {
        self.remote_queue.iter().any(|task| &task.key == key)
            || self.remote_jobs.iter().any(|job| &job.key == key)
    }

    fn remote_error_for(
        &self,
        key: &remote_media::RemoteThumbnailKey,
        generation: u64,
    ) -> Option<&str> {
        self.remote_errors
            .iter()
            .find(|(stored, failed_generation, _)| {
                stored == key && *failed_generation == generation
            })
            .map(|(_, _, error)| error.as_str())
    }

    pub(super) fn is_downloading(&self) -> bool {
        !self.download_jobs.is_empty()
    }

    pub(super) fn cancel_downloads(&self) {
        for job in &self.download_jobs {
            job.cancelled.store(true, Ordering::Release);
        }
    }

    fn download_in_progress(&self, candidate_id: &str) -> bool {
        self.download_jobs
            .iter()
            .any(|job| job.candidate_id == candidate_id)
    }

    fn download_error_for(
        &self,
        candidate_id: &str,
        source_url: &str,
        generation: u64,
    ) -> Option<&str> {
        self.download_errors
            .iter()
            .find(|(stored_id, stored_url, stored_generation, _)| {
                stored_id == candidate_id
                    && stored_url == source_url
                    && *stored_generation == generation
            })
            .map(|(_, _, _, error)| error.as_str())
    }

    pub(super) fn queue_preview(
        &mut self,
        key: ScriptVisualPreviewKey,
        kind: VisualCandidateKind,
        project_id: &str,
        generation: u64,
    ) {
        if self.thumbnails.contains_key(&key)
            || self.queue.iter().any(|task| task.key == key)
            || self.jobs.iter().any(|job| job.key == key)
            || self.errors.iter().any(|(stored, failed_generation, _)| {
                stored == &key && *failed_generation == generation
            })
        {
            return;
        }
        self.errors.retain(|(stored, failed_generation, _)| {
            stored != &key || *failed_generation == generation
        });
        self.queue.push_back(PreviewTask {
            key,
            project_id: project_id.to_owned(),
            generation,
            kind,
        });
    }

    fn start_jobs(&mut self, ctx: &egui::Context) {
        let mut started_any = false;
        while self.jobs.len() + self.remote_jobs.len() < PREVIEW_WORKERS {
            if let Some(task) = self.queue.pop_front() {
                let (tx, receiver) = mpsc::channel();
                let worker_key = task.key.clone();
                let worker_project_id = task.project_id.clone();
                let worker_generation = task.generation;
                let repaint = ctx.clone();
                let spawn = thread::Builder::new()
                    .name("studio-script-visuals-gallery-thumbnail".into())
                    .spawn(move || {
                        let result = super::decode_candidate_preview(&worker_key, task.kind);
                        let _ = tx.send(PreviewReply {
                            key: worker_key,
                            project_id: worker_project_id,
                            generation: worker_generation,
                            result,
                        });
                        repaint.request_repaint();
                    });
                if let Err(error) = spawn {
                    self.errors.push((
                        task.key,
                        task.generation,
                        format!("Impossible de préparer la vignette : {error}"),
                    ));
                    continue;
                }
                self.jobs.push(PreviewJob {
                    key: task.key,
                    project_id: task.project_id,
                    generation: task.generation,
                    receiver,
                });
                started_any = true;
                continue;
            }
            let Some(task) = self.remote_queue.pop_front() else {
                break;
            };
            let (tx, receiver) = mpsc::channel();
            let worker_key = task.key.clone();
            let worker_project_id = task.project_id.clone();
            let worker_generation = task.generation;
            let source_url = task.key.source_url.clone();
            let repaint = ctx.clone();
            let spawn = thread::Builder::new()
                .name("studio-script-visuals-remote-thumbnail".into())
                .spawn(move || {
                    let result = remote_media::load_preview(&source_url);
                    let _ = tx.send(RemotePreviewReply {
                        key: worker_key,
                        project_id: worker_project_id,
                        generation: worker_generation,
                        result,
                    });
                    repaint.request_repaint();
                });
            if let Err(error) = spawn {
                self.remote_errors.push((
                    task.key,
                    task.generation,
                    format!("Impossible de lancer le worker de vignette : {error}"),
                ));
                continue;
            }
            self.remote_jobs.push(RemotePreviewJob {
                key: task.key,
                project_id: task.project_id,
                generation: task.generation,
                receiver,
            });
            started_any = true;
        }
        if started_any {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn poll_jobs(&mut self, project_id: &str, generation: u64, ctx: &egui::Context) {
        let mut remaining = Vec::with_capacity(self.jobs.len());
        for job in self.jobs.drain(..) {
            match job.receiver.try_recv() {
                Ok(reply)
                    if reply.project_id == project_id
                        && reply.generation == generation
                        && reply.key == job.key
                        && job.project_id == project_id
                        && job.generation == generation =>
                {
                    match reply.result {
                        Ok(pixels) => {
                            let rgba_bytes = pixels.rgba.len();
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [pixels.width, pixels.height],
                                &pixels.rgba,
                            );
                            let texture = ctx.load_texture(
                                format!("script-visual-gallery-{}", reply.key.candidate_id),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.thumbnails.insert(reply.key, texture, rgba_bytes);
                        }
                        Err(error) => self.errors.push((reply.key, reply.generation, error)),
                    }
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => remaining.push(job),
                Err(mpsc::TryRecvError::Disconnected) => self.errors.push((
                    job.key,
                    job.generation,
                    "La préparation de la vignette s’est arrêtée sans résultat.".into(),
                )),
            }
        }
        self.jobs = remaining;
        let mut remote_remaining = Vec::with_capacity(self.remote_jobs.len());
        for job in self.remote_jobs.drain(..) {
            match job.receiver.try_recv() {
                Ok(reply)
                    if reply.project_id == project_id
                        && reply.generation == generation
                        && reply.key == job.key
                        && job.project_id == project_id
                        && job.generation == generation =>
                {
                    match reply.result {
                        Ok(result) => {
                            let remote_info = result.info;
                            self.remote_info.insert(reply.key.clone(), remote_info);
                            match result.preview {
                                Ok(pixels) => {
                                    let rgba_bytes = pixels.rgba.len();
                                    let image = egui::ColorImage::from_rgba_unmultiplied(
                                        [pixels.width, pixels.height],
                                        &pixels.rgba,
                                    );
                                    let texture = ctx.load_texture(
                                        format!("script-visual-remote-{}", reply.key.candidate_id),
                                        image,
                                        egui::TextureOptions::LINEAR,
                                    );
                                    self.remote_thumbnails
                                        .insert(reply.key, texture, rgba_bytes);
                                }
                                Err(error) => {
                                    self.remote_errors
                                        .push((reply.key, reply.generation, error))
                                }
                            }
                        }
                        Err(error) => self
                            .remote_errors
                            .push((reply.key, reply.generation, error)),
                    }
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => remote_remaining.push(job),
                Err(mpsc::TryRecvError::Disconnected) => self.remote_errors.push((
                    job.key,
                    job.generation,
                    "La préparation de la vignette distante s’est arrêtée sans résultat.".into(),
                )),
            }
        }
        self.remote_jobs = remote_remaining;
        if !self.jobs.is_empty()
            || !self.queue.is_empty()
            || !self.remote_jobs.is_empty()
            || !self.remote_queue.is_empty()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn poll_download_jobs(
        &mut self,
        project_id: &str,
        ctx: &egui::Context,
    ) -> Vec<RemoteDownloadReply> {
        let mut replies = Vec::new();
        let mut remaining = Vec::with_capacity(self.download_jobs.len());
        for job in self.download_jobs.drain(..) {
            match job.receiver.try_recv() {
                Ok(reply)
                    if reply.project_id == project_id
                        && reply.generation == job.generation
                        && reply.candidate_id == job.candidate_id
                        && reply.source_url == job.source_url
                        && job.project_id == project_id =>
                {
                    if !job.cancelled.load(Ordering::Acquire) {
                        replies.push(reply);
                    } else if let Ok(media) = reply.result {
                        Self::cleanup_discarded_download(reply.project_id, media);
                    }
                }
                Ok(reply) => {
                    if let Ok(media) = reply.result {
                        Self::cleanup_discarded_download(reply.project_id, media);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => remaining.push(job),
                Err(mpsc::TryRecvError::Disconnected) => self.download_errors.push((
                    job.candidate_id,
                    job.source_url,
                    job.generation,
                    "Le téléchargement s’est arrêté sans résultat.".into(),
                )),
            }
        }
        self.download_jobs = remaining;
        if !self.download_jobs.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        replies
    }

    fn cleanup_discarded_download(project_id: String, media: remote_media::DownloadedMedia) {
        let fallback_project_id = project_id.clone();
        let fallback_media = media.clone();
        if thread::Builder::new()
            .name("studio-script-visuals-discarded-media-cleanup".into())
            .spawn(move || remote_media::remove_unreferenced_media(&project_id, &media))
            .is_err()
        {
            remote_media::remove_unreferenced_media(&fallback_project_id, &fallback_media);
        }
    }

    fn start_download(
        &mut self,
        project_id: &str,
        generation: u64,
        candidate: ScriptVisualCandidate,
        info: remote_media::RemoteSourceInfo,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if self.is_downloading() {
            return Err("Un téléchargement de média est déjà en cours.".into());
        }
        if !remote_media::can_download_media(&candidate.source_url, &info) {
            return Err("La source média complète ou son type déclaré n’est pas vérifié; seul l’aperçu reste disponible.".into());
        }
        self.download_errors
            .retain(|(candidate_id, source_url, _, _)| {
                candidate_id != &candidate.candidate_id || source_url != &candidate.source_url
            });
        let (tx, receiver) = mpsc::channel();
        let worker_project_id = project_id.to_owned();
        let worker_candidate = candidate.clone();
        let worker_info = info.clone();
        let job_candidate_id = candidate.candidate_id.clone();
        let job_source_url = candidate.source_url.clone();
        let worker_candidate_id = job_candidate_id.clone();
        let worker_source_url = job_source_url.clone();
        let worker_generation = generation;
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let spawn = thread::Builder::new()
            .name("studio-script-visuals-full-media-download".into())
            .spawn(move || {
                let result = remote_media::download_full_media(
                    &worker_project_id,
                    &worker_candidate,
                    &worker_info,
                    &worker_cancelled,
                );
                let _ = tx.send(RemoteDownloadReply {
                    candidate_id: worker_candidate_id,
                    source_url: worker_source_url,
                    project_id: worker_project_id,
                    generation: worker_generation,
                    result,
                });
            });
        if let Err(error) = spawn {
            return Err(format!("Impossible de lancer le téléchargement : {error}"));
        }
        self.download_jobs.push(RemoteDownloadJob {
            candidate_id: job_candidate_id,
            source_url: job_source_url,
            project_id: project_id.to_owned(),
            generation,
            cancelled,
            receiver,
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        Ok(())
    }

    fn error_for(&self, key: &ScriptVisualPreviewKey, generation: u64) -> Option<&str> {
        self.errors
            .iter()
            .find(|(stored, failed_generation, _)| {
                stored == key && *failed_generation == generation
            })
            .map(|(_, _, error)| error.as_str())
    }
}

/// Discreet progress hint for the background local-source discovery. It must
/// never block the gallery: scanning sources stay out of `busy_state`.
fn render_local_scan_indicator(ui: &mut egui::Ui, state: &ScriptVisualsUiState) {
    if !state.local_scan_running {
        return;
    }
    ui.spinner();
    ui.label(
        egui::RichText::new("Analyse des sources locales…")
            .small()
            .color(TEXT_MUTED()),
    );
}

pub(super) fn render(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    project_id: &str,
    ctx: &egui::Context,
) {
    let preview_aspect_ratio = gallery_aspect_ratio(state, workspace);
    let generation = state
        .external_revision_generation
        .wrapping_add(state.candidate_import_generation);
    state.gallery.poll_jobs(project_id, generation, ctx);
    let mut all_candidates = document.candidates.clone();
    for shared in &state.project_candidates {
        if !all_candidates
            .iter()
            .any(|existing| existing.candidate_id == shared.candidate_id)
        {
            all_candidates.push(shared.clone());
        }
    }
    let displayable_count = all_candidates
        .iter()
        .filter(|candidate| is_gallery_displayable(candidate))
        .count();
    let gallery_width = ui.available_width();
    if gallery_width < 840.0 {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Galerie visuelle");
            ui.label(
                egui::RichText::new(format!("{displayable_count} visuels"))
                    .small()
                    .color(TEXT_MUTED()),
            );
            render_local_scan_indicator(ui, state);
        });
        ui.horizontal_wrapped(|ui| render_gallery_filters(ui, state, document));
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Galerie visuelle");
            ui.label(
                egui::RichText::new(format!("{displayable_count} visuels"))
                    .small()
                    .color(TEXT_MUTED()),
            );
            render_local_scan_indicator(ui, state);
            render_gallery_filters(ui, state, document);
        });
    }
    ui.add_space(6.0);
    render_import_strip(ui, state, document, project_id, ctx);
    ui.add_space(8.0);

    let width = ui.available_width().max(1.0);
    let (columns, card_width) = gallery_grid_layout(width);
    let filter = state.gallery.filter;
    let query = state.gallery.search.trim().to_lowercase();
    let visible_candidates = visible_sorted_candidates(&all_candidates, filter, &query);

    egui::ScrollArea::vertical()
        .id_salt("script-visuals-gallery-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if visible_candidates.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(if displayable_count == 0 {
                            "Aucun visuel pour le moment"
                        } else {
                            "Aucun visuel avec ces filtres"
                        })
                        .strong()
                        .color(TEXT_MUTED()),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Ajoute un passage de script ou un média à explorer.",
                        )
                        .small()
                        .color(TEXT_MUTED()),
                    );
                });
                return;
            }

            egui::Grid::new("script-visuals-gallery-grid")
                .num_columns(columns)
                .spacing(egui::vec2(10.0, 10.0))
                .show(ui, |ui| {
                    for (index, candidate) in visible_candidates.iter().enumerate() {
                        render_card(
                            ui,
                            state,
                            document,
                            workspace,
                            candidate,
                            project_id,
                            generation,
                            ctx,
                            card_width,
                            preview_aspect_ratio,
                        );
                        if (index + 1) % columns == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
    state.gallery.start_jobs(ctx);
}

const GALLERY_SCROLLBAR_WIDTH: f32 = 14.0;
const GALLERY_COLUMN_GAP: f32 = 10.0;

fn gallery_grid_layout(available_width: f32) -> (usize, f32) {
    let grid_width = (available_width - GALLERY_SCROLLBAR_WIDTH).max(1.0);
    let columns: usize = if grid_width >= 760.0 {
        3
    } else if grid_width >= 460.0 {
        2
    } else {
        1
    };
    let gaps = GALLERY_COLUMN_GAP * columns.saturating_sub(1) as f32;
    let card_width = ((grid_width - gaps) / columns as f32).max(140.0);
    (columns, card_width)
}

#[cfg(test)]
mod grid_layout_tests {
    use super::gallery_grid_layout;

    #[test]
    fn gallery_grid_breakpoints_reserve_scrollbar_and_spacing() {
        assert_eq!(gallery_grid_layout(774.0).0, 3);
        assert_eq!(gallery_grid_layout(773.0).0, 2);
        assert_eq!(gallery_grid_layout(474.0).0, 2);
        assert_eq!(gallery_grid_layout(473.0).0, 1);
        assert!((gallery_grid_layout(774.0).1 - (760.0 - 20.0) / 3.0).abs() < 0.01);
    }
}

pub(super) fn poll_downloads(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    let generation = state
        .external_revision_generation
        .wrapping_add(state.candidate_import_generation);
    for reply in state.gallery.poll_download_jobs(project_id, ctx) {
        match reply.result {
            Ok(media) => {
                let matched_index = document.candidates.iter().position(|candidate| {
                    candidate.candidate_id == reply.candidate_id
                        && candidate.source_url == reply.source_url
                        && candidate.media_path.is_empty()
                });
                if let Some(index) = matched_index {
                    let candidate = &mut document.candidates[index];
                    candidate.kind = media.kind;
                    candidate.media_path = media.path;
                    candidate.media_sha256 = media.sha256;
                    candidate.media_duration_us = media.duration_us;
                    candidate.media_width = media.width;
                    candidate.media_height = media.height;
                    candidate.media_fps_num = media.fps_num;
                    candidate.media_fps_den = media.fps_den.max(1);
                    candidate.provider =
                        format!("{} · fichier complet local", media.provider_label);
                    state.notice = Some(
                        "Média complet téléchargé et validé dans le hub du projet. Vérifie ses droits et son crédit avant transfert.".into(),
                    );
                    super::mark_dirty(state);
                } else if !document
                    .candidates
                    .iter()
                    .any(|candidate| candidate.media_path == media.path)
                {
                    let cleanup_project_id = reply.project_id.clone();
                    if let Err(error) = thread::Builder::new()
                        .name("studio-script-visuals-orphan-cleanup".into())
                        .spawn(move || {
                            remote_media::remove_unreferenced_media(&cleanup_project_id, &media);
                        })
                    {
                        state.notice = Some(format!(
                            "Le projet a changé avant l’enregistrement. Le nettoyage du média téléchargé n’a pas pu démarrer : {error}"
                        ));
                    }
                }
                state
                    .gallery
                    .download_errors
                    .retain(|(candidate_id, source_url, _, _)| {
                        candidate_id != &reply.candidate_id || source_url != &reply.source_url
                    });
            }
            Err(error) => {
                state.gallery.download_errors.push((
                    reply.candidate_id,
                    reply.source_url,
                    generation,
                    error,
                ));
            }
        }
    }
    state.document = Some(document);
}

fn render_gallery_filters(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    let available = ui.available_width();
    let compact = available < 620.0;
    let filters = [
        (GalleryFilter::All, "Tout"),
        (GalleryFilter::Media, "Médias"),
        (GalleryFilter::WebReferences, "Réf. web"),
        (GalleryFilter::Agent, "Agent"),
        (GalleryFilter::UserSubmitted, "Mes médias"),
    ];
    if compact {
        ui.horizontal_wrapped(|ui| {
            for (filter, label) in filters {
                let count = document
                    .candidates
                    .iter()
                    .filter(|candidate| filter_matches(candidate, filter))
                    .count();
                let text = egui::RichText::new(format!("{label} {count}")).small();
                if ui
                    .selectable_label(state.gallery.filter == filter, text)
                    .clicked()
                {
                    state.gallery.filter = filter;
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut state.gallery.search)
                    .desired_width((available - 16.0).clamp(110.0, 220.0))
                    .hint_text("Rechercher…"),
            );
        });
    } else {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let search_width = if available < 760.0 { 140.0 } else { 180.0 };
            ui.add(
                egui::TextEdit::singleline(&mut state.gallery.search)
                    .desired_width(search_width)
                    .hint_text("Rechercher…"),
            );
            for (filter, label) in filters.into_iter().rev() {
                let count = document
                    .candidates
                    .iter()
                    .filter(|candidate| filter_matches(candidate, filter))
                    .count();
                let label = egui::RichText::new(format!("{label} {count}"));
                if ui
                    .selectable_label(state.gallery.filter == filter, label)
                    .clicked()
                {
                    state.gallery.filter = filter;
                }
            }
        });
    }
}

/// Bandeau d'import compact au-dessus de la grille : glisser-déposer à gauche,
/// URL de référence à droite. Il ne consomme plus de cellule de la grille.
fn render_import_strip(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    project_id: &str,
    ctx: &egui::Context,
) {
    let width = ui.available_width().max(1.0);
    let stacked = width < 500.0;
    let height = if stacked { 104.0 } else { 62.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.painter().rect_filled(rect, 6.0, PANEL_RAISED());
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, ACCENT()),
        egui::StrokeKind::Inside,
    );
    let layout = if stacked {
        egui::Layout::top_down(egui::Align::Min)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(10.0, 8.0)))
            .layout(layout),
    );
    content_ui.spacing_mut().item_spacing = egui::vec2(8.0, 3.0);

    let mut url_submitted = false;
    let mut pasted_url = None;
    let draw_drop_zone = |ui: &mut egui::Ui| {
        let response = ui
            .horizontal(|ui| {
            ui.label(egui::RichText::new("＋").size(20.0).color(ACCENT()));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(egui::RichText::new("Glisser un fichier"));
                ui.label(
                    egui::RichText::new("JPG · PNG · WebP · MP4 · SVG en référence")
                        .small()
                        .color(TEXT_MUTED()),
                );
                });
            })
            .response;
        response.on_hover_text("Wikimedia, Pexels, Pixabay : aperçu local uniquement.");
    };
    let draw_url_input = |ui: &mut egui::Ui,
                          state: &mut ScriptVisualsUiState,
                          pasted_url: &mut Option<String>,
                          edit_width: f32| {
        let url_response = ui.add(
            egui::TextEdit::singleline(&mut state.gallery.import_url)
                .desired_width(edit_width)
                .hint_text("https://…"),
        );
        if url_response.has_focus() {
            *pasted_url = ctx.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Paste(text) => Some(text.clone()),
                    _ => None,
                })
            });
        }
    };
    let draw_url_row = |ui: &mut egui::Ui,
                        state: &mut ScriptVisualsUiState,
                        url_submitted: &mut bool,
                        pasted_url: &mut Option<String>| {
        let edit_width = if stacked {
            (ui.available_width() - 165.0).clamp(110.0, 320.0)
        } else {
            (width - 390.0).clamp(110.0, 200.0)
        };
        if stacked {
            draw_url_input(ui, state, pasted_url, edit_width);
            *url_submitted |= ui.button("Ajouter la référence").clicked();
        } else {
            *url_submitted |= ui.button("Ajouter la référence").clicked();
            draw_url_input(ui, state, pasted_url, edit_width);
        }
    };

    if stacked {
        draw_drop_zone(&mut content_ui);
        content_ui.horizontal(|ui| {
            draw_url_row(ui, state, &mut url_submitted, &mut pasted_url);
        });
    } else {
        content_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            draw_url_row(ui, state, &mut url_submitted, &mut pasted_url);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                draw_drop_zone(ui);
            });
        });
    }

    if let Some(pasted) = pasted_url {
        add_provenance_candidate(state, document, &pasted);
    } else if url_submitted {
        let raw = state.gallery.import_url.trim().to_owned();
        add_provenance_candidate(state, document, &raw);
    }

    let input = ctx.input(|input| {
        (
            input.pointer.interact_pos(),
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone()),
        )
    });
    if let (Some(pointer), Some(path)) = input
        && rect.contains(pointer)
        && state.candidate_import_rx.is_none()
    {
        super::start_candidate_import(
            project_id,
            path,
            state.selected_passage_id.iter().cloned().collect(),
            None,
            state,
            ctx,
        );
    }
}

fn add_provenance_candidate(
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    raw: &str,
) {
    if let Some(url) = validate_provenance_url(raw.trim()) {
        let candidate = ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Reference,
            title: url
                .host_str()
                .map(str::to_owned)
                .unwrap_or_else(|| "Référence web".into()),
            description: "Référence fournie par l’utilisateur. URL conservée comme provenance; aucun média n’a été acquis et aucune page n’a été extraite.".into(),
            rationale: None,
            origin: ScriptVisualOrigin::UserSubmitted,
            recommendation_role: ScriptVisualRecommendationRole::Unspecified,
            display_duration_us: None,
            query: String::new(),
            source_url: url.to_string(),
            provider: "Référence utilisateur · non prévisualisable".into(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: state.selected_passage_id.iter().cloned().collect(),
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            linked_clip_id: None,
        };
        state.selected_candidate_id = Some(candidate.candidate_id.clone());
        document.candidates.push(candidate);
        state.gallery.import_url.clear();
        state.error = None;
        super::mark_dirty(state);
    } else {
        state.error = Some("Entre une URL HTTP ou HTTPS valide sans identifiants intégrés.".into());
    }
}

fn render_card(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    candidate: &ScriptVisualCandidate,
    project_id: &str,
    generation: u64,
    ctx: &egui::Context,
    width: f32,
    preview_aspect_ratio: f32,
) {
    let image_height = preview_frame_height(width - 8.0, preview_aspect_ratio);
    let image_bottom = 4.0 + image_height;
    let height = image_bottom + 120.0;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click_and_drag());
    let mut card_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    card_ui.set_clip_rect(card_ui.clip_rect().intersect(rect));
    let selected = state.selected_candidate_id.as_deref() == Some(candidate.candidate_id.as_str());
    let painter = card_ui.painter_at(rect);
    painter.rect_filled(
        rect,
        6.0,
        if selected {
            ROW_SELECTED()
        } else {
            PANEL_RAISED()
        },
    );
    painter.rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected {
                ACCENT()
            } else {
                SEPARATOR()
            },
        ),
        egui::StrokeKind::Inside,
    );
    let key = preview_key(candidate);
    let has_local_file = !candidate.media_path.trim().is_empty();
    let local_preview = if has_local_file
        && matches!(
            candidate.kind,
            VisualCandidateKind::Image | VisualCandidateKind::Video
        ) {
        let cached = state.gallery.thumbnail(&key);
        if cached.is_none() && card_ui.is_rect_visible(rect) {
            state
                .gallery
                .queue_preview(key.clone(), candidate.kind, project_id, generation);
        }
        cached
    } else {
        None
    };
    let remote_key = remote_media::RemoteThumbnailKey::for_candidate(candidate);
    let remote_reference = !has_local_file
        && matches!(
            candidate.kind,
            VisualCandidateKind::Reference | VisualCandidateKind::Idea
        )
        && remote_media::can_inspect_reference(&candidate.source_url);
    let empty_reference = !has_local_file
        && candidate.source_url.trim().is_empty()
        && matches!(
            candidate.kind,
            VisualCandidateKind::Reference | VisualCandidateKind::Idea
        );
    let external_reference = !has_local_file
        && !candidate.source_url.trim().is_empty()
        && matches!(
            candidate.kind,
            VisualCandidateKind::Reference | VisualCandidateKind::Idea
        );
    if remote_reference && card_ui.is_rect_visible(rect) {
        state
            .gallery
            .queue_remote_preview(remote_key.clone(), project_id, generation);
    }
    let remote_preview = if remote_reference {
        state.gallery.remote_thumbnail(&remote_key)
    } else {
        None
    };
    let remote_preview_pending = remote_reference
        && state.gallery.remote_is_pending(&remote_key)
        && remote_preview.is_none();
    let preview = local_preview.or(remote_preview);
    let remote_info = remote_reference
        .then(|| state.gallery.remote_info(&remote_key))
        .flatten()
        .cloned();
    let download_error = state
        .gallery
        .download_error_for(&candidate.candidate_id, &candidate.source_url, generation)
        .map(str::to_owned);
    let remote_error = remote_reference
        .then(|| state.gallery.remote_error_for(&remote_key, generation))
        .flatten()
        .map(str::to_owned);
    let local_error = state.gallery.error_for(&key, generation).is_some();
    let image_rect = egui::Rect::from_min_size(
        rect.min + egui::vec2(4.0, 4.0),
        egui::vec2(width - 8.0, image_height),
    );
    painter.rect_filled(image_rect, 4.0, super::INPUT_BG());
    if let Some(texture) = preview.as_ref() {
        let texture_size = texture.size_vec2();
        let texture_rect = fit_rect_inside(image_rect, texture_size.x, texture_size.y);
        painter.image(
            texture.id(),
            texture_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        if candidate.kind == VisualCandidateKind::Video && has_local_file {
            let badge_rect = egui::Rect::from_min_size(
                image_rect.min + egui::vec2(6.0, 6.0),
                egui::vec2(54.0, 18.0),
            );
            painter.rect_filled(
                badge_rect,
                4.0,
                Color32::from_rgba_unmultiplied(12, 17, 24, 210),
            );
            painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "▶ Vidéo",
                egui::FontId::proportional(10.0),
                TEXT(),
            );
        }
    } else {
        let placeholder = classify_card_placeholder(
            candidate,
            remote_reference,
            remote_preview_pending,
            remote_error.is_some(),
            local_error,
        );
        match placeholder {
            CardPlaceholder::RemotePending | CardPlaceholder::LocalMediaPending => {
                let spinner_rect = egui::Rect::from_center_size(
                    image_rect.center() - egui::vec2(0.0, 10.0),
                    egui::vec2(24.0, 24.0),
                );
                card_ui.put(spinner_rect, egui::Spinner::new().size(18.0));
                let status = if placeholder == CardPlaceholder::RemotePending {
                    "En attente d’aperçu"
                } else {
                    "Préparation de la vignette…"
                };
                painter.text(
                    image_rect.center() + egui::vec2(0.0, 18.0),
                    egui::Align2::CENTER_CENTER,
                    status,
                    egui::FontId::proportional(11.0),
                    TEXT_MUTED(),
                );
            }
            CardPlaceholder::RemoteUnavailable | CardPlaceholder::ExternalLink => {
                let marker = image_rect.center() - egui::vec2(0.0, 12.0);
                let stroke_color = if placeholder == CardPlaceholder::ExternalLink {
                    ACCENT()
                } else {
                    TEXT_MUTED()
                };
                painter.circle_stroke(marker, 17.0, egui::Stroke::new(1.5, stroke_color));
                painter.text(
                    marker,
                    egui::Align2::CENTER_CENTER,
                    "↗",
                    egui::FontId::proportional(18.0),
                    stroke_color,
                );
                let label = if placeholder == CardPlaceholder::RemoteUnavailable {
                    "Vignette indisponible"
                } else {
                    "Aperçu web non pris en charge"
                };
                painter.text(
                    marker + egui::vec2(0.0, 30.0),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(10.0),
                    TEXT_MUTED(),
                );
            }
            CardPlaceholder::LocalReferenceFile => {
                let marker = image_rect.center() - egui::vec2(0.0, 10.0);
                painter.text(
                    marker,
                    egui::Align2::CENTER_CENTER,
                    "📄",
                    egui::FontId::proportional(20.0),
                    ACCENT(),
                );
                painter.text(
                    marker + egui::vec2(0.0, 22.0),
                    egui::Align2::CENTER_CENTER,
                    "Référence locale (SVG)",
                    egui::FontId::proportional(10.5),
                    TEXT_MUTED(),
                );
            }
            CardPlaceholder::LocalMediaUnavailable => {
                painter.text(
                    image_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Vignette indisponible",
                    egui::FontId::proportional(12.0),
                    TEXT_MUTED(),
                );
            }
        }
    }
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 11.0),
        egui::Align2::LEFT_CENTER,
        truncate_for_card(&candidate.title, width - 16.0, 13.0),
        egui::FontId::proportional(13.0),
        TEXT(),
    );
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 34.0),
        egui::Align2::LEFT_CENTER,
        truncate_for_card(
            &format!(
                "{} · {}",
                origin_label(candidate.origin),
                role_label(candidate.recommendation_role)
            ),
            width - 16.0,
            10.0,
        ),
        egui::FontId::proportional(10.0),
        origin_color(candidate.origin),
    );
    let duration = candidate
        .display_duration_us
        .or_else(|| (candidate.media_duration_us > 0).then_some(candidate.media_duration_us));
    let duration_text = duration
        .map(|duration| format!("{:.1} s", duration as f64 / 1_000_000.0))
        .unwrap_or_else(|| "Durée inconnue".into());
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 55.0),
        egui::Align2::LEFT_CENTER,
        truncate_for_card(
            &format!(
                "{} · {duration_text}",
                remote_info
                    .as_ref()
                    .map(|info| info.provider_label.as_str())
                    .or_else(|| remote_media::provider_label(&candidate.source_url))
                    .unwrap_or(candidate.provider.as_str())
            ),
            width - 16.0,
            9.0,
        ),
        egui::FontId::proportional(9.0),
        TEXT_MUTED(),
    );
    let status = if !candidate.media_path.is_empty() {
        if state.gallery.error_for(&key, generation).is_some() {
            "Média local · aperçu indisponible"
        } else {
            "Média local"
        }
    } else if !remote_reference {
        if empty_reference {
            "Aucune source URL"
        } else {
            "Référence web · aperçu indisponible"
        }
    } else if download_error.is_some() {
        "Échec du téléchargement"
    } else if remote_error.is_some() {
        "Vignette indisponible"
    } else if state.gallery.remote_is_pending(&remote_key) || remote_info.is_none() {
        "En attente d’aperçu"
    } else if remote_info.as_ref().is_some_and(|info| info.preview_cached) {
        "Aperçu en cache local · média distant"
    } else if preview.is_some() {
        "Aperçu temporaire · média distant"
    } else {
        "Aperçu uniquement · média distant"
    };
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 76.0),
        egui::Align2::LEFT_CENTER,
        truncate_for_card(status, width - 16.0, 9.0),
        egui::FontId::proportional(9.0),
        if status.starts_with("Média local") {
            STATUS_SUCCESS()
        } else {
            TEXT_MUTED()
        },
    );
    if let Some(error) = download_error
        .as_deref()
        .or(remote_error.as_deref())
        .or_else(|| state.gallery.error_for(&key, generation))
    {
        response.clone().on_hover_text(error);
    }
    let mut child_clicked = false;
    if candidate.kind == VisualCandidateKind::Video
        && !candidate.media_path.is_empty()
        && response.hovered()
    {
        let play_rect = egui::Rect::from_center_size(
            image_rect.center(),
            egui::vec2(110.0_f32.min(image_rect.width() - 12.0).max(72.0), 28.0),
        );
        if card_ui
            .put(play_rect, egui::Button::new("▶ Aperçu rapide").small())
            .clicked()
        {
            child_clicked = true;
            state.selected_candidate_id = Some(candidate.candidate_id.clone());
            super::candidate_video_preview::request_play(state);
        }
    }
    let button_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.top() + image_bottom + 88.0),
        egui::vec2((width - 16.0).max(80.0), 24.0),
    );
    let button = if !candidate.media_path.is_empty() {
        Some(("✦ Placer sur la timeline", true, None))
    } else if state.gallery.download_in_progress(&candidate.candidate_id) {
        Some(("Téléchargement…", false, None))
    } else if state.gallery.is_downloading() {
        Some(("Téléchargement occupé", false, None))
    } else if download_error.is_some() {
        remote_info
            .as_ref()
            .filter(|info| remote_media::can_download_media(&candidate.source_url, info))
            .map(|info| ("Réessayer", true, Some(info.clone())))
    } else if remote_error.is_some()
        && !remote_info
            .as_ref()
            .is_some_and(|info| remote_media::can_download_media(&candidate.source_url, info))
    {
        Some(("Réessayer l’aperçu", true, None))
    } else if let Some(info) = remote_info.as_ref() {
        if remote_media::can_download_media(&candidate.source_url, info) {
            Some(("Télécharger localement", true, Some(info.clone())))
        } else {
            Some(("Aperçu uniquement", false, None))
        }
    } else if empty_reference {
        Some(("💡 Insérer l’idée", true, None))
    } else if remote_reference {
        Some(("Analyser la source…", false, None))
    } else if external_reference {
        Some(("↗ Insérer la référence", true, None))
    } else {
        Some(("✦ Placer sur la timeline", true, None))
    };
    if let Some((label, enabled, info)) = button {
        let button_response = card_ui
            .add_enabled_ui(enabled, |ui| {
                ui.put(
                    button_rect,
                    egui::Button::new(label)
                        .small()
                        .min_size(button_rect.size()),
                )
            })
            .inner;
        if !enabled {
            let disabled_reason = if state.gallery.download_in_progress(&candidate.candidate_id) {
                "Téléchargement du média complet en cours."
            } else if state.gallery.is_downloading() {
                "Un autre média est en cours de téléchargement."
            } else if remote_info
                .as_ref()
                .is_some_and(|info| !remote_media::can_download_media(&candidate.source_url, info))
            {
                "Cette page fournit un aperçu, sans URL média complète vérifiée."
            } else {
                "Attends la vérification de l’aperçu et de la source média."
            };
            button_response.clone().on_hover_text(disabled_reason);
        }
        if button_response.clicked() && enabled {
            child_clicked = true;
            if let Some(info) = info {
                if let Err(error) = state.gallery.start_download(
                    project_id,
                    generation,
                    candidate.clone(),
                    info.clone(),
                    ctx,
                ) {
                    state.gallery.download_errors.push((
                        candidate.candidate_id.clone(),
                        candidate.source_url.clone(),
                        generation,
                        error,
                    ));
                }
            } else if !candidate.media_path.is_empty() || empty_reference || external_reference {
                super::place_candidate_on_timeline(workspace, candidate, document);
                state.notice = Some(format!(
                    "Visuel '{}' placé sur la timeline.",
                    candidate.title
                ));
            } else if remote_reference {
                state
                    .gallery
                    .retry_remote_preview(remote_key.clone(), project_id, generation);
            }
        }
    }
    if response.clicked() && !child_clicked {
        state.selected_candidate_id = Some(candidate.candidate_id.clone());
        if let Some(placement) = document
            .placements
            .iter()
            .find(|placement| placement.candidate_id == candidate.candidate_id)
        {
            state.selected_placement_id = Some(placement.placement_id.clone());
            super::timeline::seek_playhead(workspace, placement.start_us);
        } else if let Some(first_passage_id) = candidate.passage_ids.first() {
            if let Some(passage) = document
                .passages
                .iter()
                .find(|p| &p.passage_id == first_passage_id)
            {
                if let Some(start_us) = passage.start_us {
                    super::timeline::seek_playhead(workspace, start_us);
                }
            }
        }
    }
    if response.drag_started() {
        state.dragging_candidate_id = Some(candidate.candidate_id.clone());
        state.selected_candidate_id = Some(candidate.candidate_id.clone());
    }
}

fn gallery_aspect_ratio(state: &ScriptVisualsUiState, workspace: &StudioWorkspace) -> f32 {
    let composition = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == workspace.project_id)
        .or_else(|| {
            state
                .compositions
                .iter()
                .find(|composition| composition.composition_id == state.destination_composition_id)
        })
        .or_else(|| state.compositions.first());
    let Some(composition) = composition else {
        return 16.0 / 9.0;
    };
    aspect_ratio_value(
        composition.aspect_ratio,
        composition.width,
        composition.height,
    )
}

fn aspect_ratio_value(
    ratio: Option<crate::editing_studio::CompositionAspectRatio>,
    width: u32,
    height: u32,
) -> f32 {
    ratio
        .map(|ratio| match ratio {
            crate::editing_studio::CompositionAspectRatio::Landscape16x9 => 16.0 / 9.0,
            crate::editing_studio::CompositionAspectRatio::Portrait9x16 => 9.0 / 16.0,
        })
        .or_else(|| (width > 0 && height > 0).then_some(width as f32 / height as f32))
        .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
        .unwrap_or(16.0 / 9.0)
}

fn preview_frame_height(width: f32, aspect_ratio: f32) -> f32 {
    (width.max(1.0) / aspect_ratio.max(0.01)).clamp(64.0, 1_024.0)
}

fn fit_rect_inside(frame: egui::Rect, source_width: f32, source_height: f32) -> egui::Rect {
    if source_width <= 0.0 || source_height <= 0.0 {
        return frame;
    }
    let scale = (frame.width() / source_width).min(frame.height() / source_height);
    let size = egui::vec2(source_width * scale, source_height * scale);
    egui::Rect::from_center_size(frame.center(), size)
}

fn truncate_for_card(text: &str, width: f32, font_size: f32) -> String {
    let max_chars = ((width.max(1.0) / (font_size.max(1.0) * 0.56)).floor() as usize).max(4);
    let mut characters = text.chars();
    let prefix = characters.by_ref().take(max_chars).collect::<String>();
    if characters.next().is_some() {
        let mut truncated = prefix
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect::<String>();
        truncated.push('…');
        truncated
    } else {
        prefix
    }
}

pub(super) fn preview_key(candidate: &ScriptVisualCandidate) -> ScriptVisualPreviewKey {
    ScriptVisualPreviewKey {
        candidate_id: candidate.candidate_id.clone(),
        media_path: candidate.media_path.clone(),
        media_sha256: candidate.media_sha256.clone(),
    }
}

fn validate_provenance_url(raw: &str) -> Option<url::Url> {
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "https" | "http")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(url)
}

fn is_gallery_displayable(candidate: &ScriptVisualCandidate) -> bool {
    candidate.kind != VisualCandidateKind::Idea
        && (!candidate.media_path.trim().is_empty() || !candidate.source_url.trim().is_empty())
}

fn is_local_visual_media(candidate: &ScriptVisualCandidate) -> bool {
    !candidate.media_path.trim().is_empty()
        && matches!(
            candidate.kind,
            VisualCandidateKind::Image | VisualCandidateKind::Video
        )
}

/// Display priority for the visual gallery: real local images/videos come first
/// so opening the gallery immediately shows visual media instead of web links.
fn candidate_display_priority(candidate: &ScriptVisualCandidate) -> u8 {
    if is_local_visual_media(candidate) {
        0
    } else if !candidate.media_path.trim().is_empty() {
        1
    } else if remote_media::can_inspect_reference(&candidate.source_url) {
        2
    } else if !candidate.source_url.trim().is_empty() {
        3
    } else {
        4
    }
}

pub(super) fn preferred_default_candidate_id(
    candidates: &[ScriptVisualCandidate],
) -> Option<String> {
    candidates
        .iter()
        .filter(|candidate| is_gallery_displayable(candidate))
        .min_by_key(|candidate| candidate_display_priority(candidate))
        .or_else(|| candidates.first())
        .map(|candidate| candidate.candidate_id.clone())
}

fn visible_sorted_candidates(
    candidates: &[ScriptVisualCandidate],
    filter: GalleryFilter,
    query: &str,
) -> Vec<ScriptVisualCandidate> {
    let mut visible = candidates
        .iter()
        .filter(|candidate| filter_matches(candidate, filter))
        .filter(|candidate| {
            query.is_empty()
                || [
                    candidate.title.as_str(),
                    candidate.description.as_str(),
                    candidate.rationale.as_deref().unwrap_or_default(),
                    candidate.source_url.as_str(),
                    candidate.provider.as_str(),
                ]
                .iter()
                .any(|field| field.to_lowercase().contains(query))
        })
        .cloned()
        .collect::<Vec<_>>();
    visible.sort_by_key(candidate_display_priority);
    visible
}

fn classify_card_placeholder(
    candidate: &ScriptVisualCandidate,
    remote_reference: bool,
    remote_preview_pending: bool,
    remote_has_error: bool,
    local_has_error: bool,
) -> CardPlaceholder {
    let has_local_file = !candidate.media_path.trim().is_empty();
    let has_source_url = !candidate.source_url.trim().is_empty();
    if remote_reference {
        if remote_preview_pending {
            CardPlaceholder::RemotePending
        } else {
            let _ = remote_has_error;
            CardPlaceholder::RemoteUnavailable
        }
    } else if !has_local_file && has_source_url {
        CardPlaceholder::ExternalLink
    } else if has_local_file
        && !matches!(
            candidate.kind,
            VisualCandidateKind::Image | VisualCandidateKind::Video
        )
    {
        CardPlaceholder::LocalReferenceFile
    } else if local_has_error || !has_local_file {
        CardPlaceholder::LocalMediaUnavailable
    } else {
        CardPlaceholder::LocalMediaPending
    }
}

fn filter_matches(candidate: &ScriptVisualCandidate, filter: GalleryFilter) -> bool {
    if !is_gallery_displayable(candidate) {
        return false;
    }
    match filter {
        GalleryFilter::All => true,
        GalleryFilter::Media => is_local_visual_media(candidate),
        GalleryFilter::WebReferences => !is_local_visual_media(candidate),
        GalleryFilter::Agent => candidate.origin == ScriptVisualOrigin::Agent,
        GalleryFilter::UserSubmitted => candidate.origin == ScriptVisualOrigin::UserSubmitted,
    }
}

fn origin_label(origin: ScriptVisualOrigin) -> &'static str {
    match origin {
        ScriptVisualOrigin::Agent => "Agent",
        ScriptVisualOrigin::UserSubmitted => "Mes médias",
        ScriptVisualOrigin::Unknown => "Origine inconnue",
    }
}

fn role_label(role: ScriptVisualRecommendationRole) -> &'static str {
    match role {
        ScriptVisualRecommendationRole::Recommended => "Recommandé",
        ScriptVisualRecommendationRole::Alternative => "Alternative",
        ScriptVisualRecommendationRole::Unspecified => "Non spécifié",
    }
}

fn origin_color(origin: ScriptVisualOrigin) -> Color32 {
    match origin {
        ScriptVisualOrigin::Agent => ACCENT_HOVER(),
        ScriptVisualOrigin::UserSubmitted => STATUS_SUCCESS(),
        ScriptVisualOrigin::Unknown => TEXT_MUTED(),
    }
}

#[cfg(test)]
mod tests {
    use super::egui;
    use super::{
        CardPlaceholder, GalleryFilter, aspect_ratio_value, classify_card_placeholder,
        fit_rect_inside, preferred_default_candidate_id, preview_frame_height,
        validate_provenance_url, visible_sorted_candidates,
    };
    use crate::editing_studio::{
        CompositionAspectRatio, ScriptVisualCandidate, ScriptVisualOrigin,
        ScriptVisualRecommendationRole, VisualCandidateKind,
    };

    fn test_candidate(
        id: &str,
        kind: VisualCandidateKind,
        origin: ScriptVisualOrigin,
        media_path: &str,
        source_url: &str,
    ) -> ScriptVisualCandidate {
        ScriptVisualCandidate {
            candidate_id: id.into(),
            kind,
            title: id.into(),
            description: String::new(),
            rationale: None,
            origin,
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: source_url.into(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: media_path.into(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: Vec::new(),
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            linked_clip_id: None,
        }
    }

    #[test]
    fn gallery_previews_follow_the_selected_composition_orientation() {
        let landscape = aspect_ratio_value(Some(CompositionAspectRatio::Landscape16x9), 1080, 1920);
        let portrait = aspect_ratio_value(Some(CompositionAspectRatio::Portrait9x16), 1920, 1080);
        assert!((preview_frame_height(320.0, landscape) - 180.0).abs() < 0.01);
        assert!((preview_frame_height(180.0, portrait) - 320.0).abs() < 0.01);
        assert_eq!(aspect_ratio_value(None, 0, 0), landscape);
    }

    #[test]
    fn gallery_thumbnail_is_contained_without_distorting_media() {
        let frame = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(320.0, 180.0));
        let contained = fit_rect_inside(frame, 90.0, 160.0);
        assert!((contained.width() - 101.25).abs() < 0.01);
        assert!((contained.height() - 180.0).abs() < 0.01);
        assert_eq!(contained.center(), frame.center());
    }

    #[test]
    fn pasted_url_is_kept_as_safe_reference_without_credentials() {
        let url = validate_provenance_url("https://media.example/video.mp4").unwrap();
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("media.example"));
        assert!(validate_provenance_url("https://user:secret@media.example/video.mp4").is_none());
        assert!(validate_provenance_url("file:///etc/passwd").is_none());
    }

    #[test]
    fn gallery_excludes_empty_ideas_and_sorts_media_before_web_references() {
        let candidates = vec![
            test_candidate("idea-1", VisualCandidateKind::Idea, ScriptVisualOrigin::Agent, "", ""),
            test_candidate(
                "empty-ref",
                VisualCandidateKind::Reference,
                ScriptVisualOrigin::Agent,
                "",
                "",
            ),
            test_candidate(
                "ext-ref",
                VisualCandidateKind::Reference,
                ScriptVisualOrigin::Agent,
                "",
                "https://www.gendarmerie.interieur.gouv.fr/doc",
            ),
            test_candidate(
                "remote-ref",
                VisualCandidateKind::Reference,
                ScriptVisualOrigin::Agent,
                "",
                "https://commons.wikimedia.org/wiki/File:Example.jpg",
            ),
            test_candidate(
                "agent-video",
                VisualCandidateKind::Video,
                ScriptVisualOrigin::Agent,
                "C:\\medias\\clip.mp4",
                "",
            ),
            test_candidate(
                "user-image",
                VisualCandidateKind::Image,
                ScriptVisualOrigin::UserSubmitted,
                "C:\\medias\\photo.jpg",
                "",
            ),
        ];

        let sorted_all = visible_sorted_candidates(&candidates, GalleryFilter::All, "");
        let ids: Vec<&str> = sorted_all.iter().map(|c| c.candidate_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["agent-video", "user-image", "remote-ref", "ext-ref"]
        );
        assert_eq!(
            preferred_default_candidate_id(&candidates).as_deref(),
            Some("agent-video")
        );

        let media_only = visible_sorted_candidates(&candidates, GalleryFilter::Media, "");
        assert_eq!(media_only.len(), 2);

        let web_refs_only =
            visible_sorted_candidates(&candidates, GalleryFilter::WebReferences, "");
        assert_eq!(web_refs_only.len(), 2);

        let agent_only = visible_sorted_candidates(&candidates, GalleryFilter::Agent, "");
        assert_eq!(agent_only.len(), 3);
    }

    #[test]
    fn card_placeholders_separate_pending_external_and_local_references() {
        let remote = test_candidate(
            "remote",
            VisualCandidateKind::Reference,
            ScriptVisualOrigin::Agent,
            "",
            "https://commons.wikimedia.org/wiki/File:Example.jpg",
        );
        assert_eq!(
            classify_card_placeholder(&remote, true, true, false, false),
            CardPlaceholder::RemotePending
        );
        assert_eq!(
            classify_card_placeholder(&remote, true, false, true, false),
            CardPlaceholder::RemoteUnavailable
        );

        let external = test_candidate(
            "ext",
            VisualCandidateKind::Reference,
            ScriptVisualOrigin::Agent,
            "",
            "https://example.org/article",
        );
        assert_eq!(
            classify_card_placeholder(&external, false, false, false, false),
            CardPlaceholder::ExternalLink
        );

        let svg = test_candidate(
            "svg",
            VisualCandidateKind::Reference,
            ScriptVisualOrigin::UserSubmitted,
            "C:\\medias\\map.svg",
            "",
        );
        assert_eq!(
            classify_card_placeholder(&svg, false, false, false, false),
            CardPlaceholder::LocalReferenceFile
        );
    }
}
