use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use super::super::PlayerEvent;
use super::*;

const MAX_PREVIEW_BYTES: usize = 48 * 1024 * 1024;

fn index_result_is_current(
    result_version_id: &str,
    result_generation: u64,
    current_version_id: &str,
    current_generation: u64,
) -> bool {
    result_version_id == current_version_id && result_generation == current_generation
}

impl Workspace {
    pub fn poll_workers(&mut self, ctx: &egui::Context, design_timeline_trim_active: bool) {
        self.poll_render_mutation(ctx);
        self.poll_design_workers(ctx);
        self.refresh_design_for_timeline();
        self.composition.poll_workers(ctx);
        self.poll_design_composition_sync(ctx, design_timeline_trim_active);
        self.poll_composition_speech(ctx);
        self.poll_composition_silence(ctx);
        if let Some(rx) = &self.index_rx {
            match rx.try_recv() {
                Ok(message) => {
                    let is_current = index_result_is_current(
                        &message.version_id,
                        message.generation,
                        &self.version_id,
                        self.index_generation,
                    );
                    if is_current {
                        self.index_cancel = None;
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
                    if let Some(cancelled) = self.index_cancel.take() {
                        cancelled.store(true, std::sync::atomic::Ordering::Release);
                    }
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
                    self.draft_save_error = None;
                    self.complete_draft_save();
                }
                Ok(Err(error)) => {
                    self.notice = Some(error.clone());
                    self.draft_save_error = Some(error);
                    self.draft_save_rx = None;
                    self.draft_saving_revision = None;
                    self.draft_dirty = true;
                    self.draft_save_at = None;
                }
                Err(TryRecvError::Disconnected) => {
                    let error = "La sauvegarde du brouillon s’est interrompue.".to_owned();
                    self.notice = Some(error.clone());
                    self.draft_save_error = Some(error);
                    self.draft_save_rx = None;
                    self.draft_saving_revision = None;
                    self.draft_dirty = true;
                    self.draft_save_at = None;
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

    /// Starts the background Design → Composition synchronization on demand,
    /// e.g. from the live `studio_design_review` control.
    pub fn start_design_composition_sync(
        &mut self,
        ctx: &egui::Context,
        design_timeline_trim_active: bool,
    ) {
        let mut sync = std::mem::take(&mut self.design_composition_sync);
        sync.start(self, ctx, design_timeline_trim_active);
        self.design_composition_sync = sync;
    }

    fn poll_design_composition_sync(
        &mut self,
        ctx: &egui::Context,
        design_timeline_trim_active: bool,
    ) {
        let mut sync = std::mem::take(&mut self.design_composition_sync);
        sync.poll(self, ctx, design_timeline_trim_active);
        sync.start(self, ctx, design_timeline_trim_active);
        self.design_composition_sync = sync;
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
    pub(super) fn complete_draft_save(&mut self) {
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
    pub(super) fn enqueue_thumbnail(&mut self, version: Version) {
        if self.thumbnail_attempted.insert(version.version_id.clone()) {
            self.thumbnail_queue.push_back(version);
            self.start_next_thumbnail();
        }
    }
    pub(super) fn start_next_thumbnail(&mut self) {
        if self.thumbnail_rx.is_some() {
            return;
        }
        let Some(version) = self.thumbnail_queue.pop_front() else {
            return;
        };
        let version_id = version.version_id.clone();
        let point = super::super::media::FramePoint {
            frame_index: 0,
            pts: 0,
            timestamp_us: 0,
        };
        let (tx, rx) = mpsc::channel();
        self.thumbnail_rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| {
                let store = StudioStore::open()?;
                let (path, sha) = super::super::media::save_frame_proof(&store, &version, point)?;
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
            if !self.player.is_current_event(&event) {
                continue;
            }
            match event {
                PlayerEvent::Presented { media_time, .. } => {
                    if !media_time.is_finite() {
                        continue;
                    }
                    self.player_error = None;
                    let media_time = media_time.max(0.0);
                    let timeline_time =
                        self.subrender_preview.as_ref().map_or(media_time, |asset| {
                            let duration = asset.duration_us().max(1) as f64 / 1_000_000.0;
                            let local_time = media_time.rem_euclid(duration);
                            asset.start_us as f64 / 1_000_000.0 + local_time
                        });
                    self.current_time_seconds = timeline_time;
                    if self.composition_preview_active {
                        self.composition
                            .set_playhead_us((timeline_time * 1_000_000.0).round() as i64);
                    }
                    if !self.editing_time_entry {
                        self.time_entry = format_timestamp(self.current_time_seconds)
                    }
                    if self.subrender_preview.is_none()
                        && let Some(point) = self
                            .frame_index
                            .as_ref()
                            .and_then(|index| index.nearest(timeline_time))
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
                    // A timed-out request can finish later. The current
                    // generation's metadata event confirms the source recovered.
                    self.player_error = None;
                    self.player_dimensions = Some((video_width, video_height));
                    if let Some((version_id, seconds)) = self.pending_seek_after_load.take() {
                        if version_id == self.version_id {
                            let _ = self.player.command("seek", Some(seconds.min(duration)));
                        }
                    }
                }
                PlayerEvent::Error { code, message, .. } => {
                    self.player_error = Some(
                        message
                            .filter(|value| !value.trim().is_empty())
                            .unwrap_or_else(|| {
                                format!(
                                    "Le lecteur n’a pas pu décoder cette version (code {code})."
                                )
                            }),
                    )
                }
                PlayerEvent::Ended { media_time, .. } => {
                    if let Some(asset) = self.subrender_preview.as_ref() {
                        let start_seconds = asset.start_us as f64 / 1_000_000.0;
                        self.current_time_seconds = start_seconds;
                        self.composition.set_playhead_us(asset.start_us.max(0));
                        let _ = self.player.command("seek", Some(0.0));
                        let _ = self.player.command("play", None);
                        self.is_playing = true;
                        continue;
                    }
                    self.current_time_seconds = media_time;
                    if self.composition_preview_active {
                        self.composition
                            .set_playhead_us((media_time.max(0.0) * 1_000_000.0).round() as i64);
                    }
                    self.is_playing = false;
                }
                PlayerEvent::Playing { .. } => self.is_playing = true,
                PlayerEvent::Paused { .. } => self.is_playing = false,
            }
        }
    }
}

#[cfg(test)]
mod index_result_tests {
    use super::index_result_is_current;

    #[test]
    fn same_version_result_from_previous_a_b_a_selection_is_stale() {
        assert!(!index_result_is_current("version-a", 1, "version-a", 3));
        assert!(index_result_is_current("version-a", 3, "version-a", 3));
        assert!(!index_result_is_current("version-a", 3, "version-b", 3));
    }
}

pub(super) fn read_proof_preview(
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

pub(super) fn decode_proof_preview(
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<egui::ColorImage, String> {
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
