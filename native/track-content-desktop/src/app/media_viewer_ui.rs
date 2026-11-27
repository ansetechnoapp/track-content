//! Read-only image and video viewing for user-selected local files.

use super::{Duration, Path, PathBuf, RightPanelTab, TrackContentApp, TryRecvError, egui};
use std::future::Future;
use std::io::Read;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, mpsc};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;

#[derive(Default)]
pub(super) struct MediaViewerIoState {
    pub(super) generation: u64,
    project_id: String,
    dialog_rx: Option<Receiver<Option<PathBuf>>>,
    dialog_context: Option<MediaViewerIoContext>,
    image_rx: Option<Receiver<Result<egui::ColorImage, String>>>,
    image_context: Option<(MediaViewerIoContext, PathBuf)>,
    retry_image: Option<(MediaViewerIoContext, PathBuf)>,
    video_context: Option<MediaViewerIoContext>,
    duration_cancel: Option<Arc<AtomicBool>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MediaViewerIoContext {
    project_id: String,
    generation: u64,
}

struct ThreadWake {
    thread: thread::Thread,
    context: egui::Context,
}

impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.thread.unpark();
        self.context.request_repaint();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.thread.unpark();
        self.context.request_repaint();
    }
}

fn block_on_ui_future<F: Future>(future: F, context: egui::Context) -> F::Output {
    let waker = Waker::from(Arc::new(ThreadWake {
        thread: thread::current(),
        context,
    }));
    let mut task_context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut task_context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

pub(super) fn spawn_ui_worker<T, F>(
    context: egui::Context,
    name: &'static str,
    work: F,
) -> Result<Receiver<T>, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            let result = work();
            let _ = sender.send(result);
            context.request_repaint();
        })
        .map_err(|error| format!("Impossible de démarrer l’opération en arrière-plan : {error}"))?;
    Ok(receiver)
}

pub(super) fn spawn_ui_future<T, F>(
    context: egui::Context,
    name: &'static str,
    future: F,
) -> Result<Receiver<T>, String>
where
    T: Send + 'static,
    F: Future<Output = T> + Send + 'static,
{
    let wake_context = context.clone();
    spawn_ui_worker(context, name, move || {
        block_on_ui_future(future, wake_context)
    })
}

const MEDIA_VIEWER_IMAGE_MAX_BYTES: u64 = 32 * 1024 * 1024;
const MEDIA_VIEWER_IMAGE_MAX_PIXELS: u64 = 24_000_000;
const MEDIA_VIEWER_MAX_DURATION_MS: u64 = 86_400_000;
const MEDIA_VIEWER_FALLBACK_DURATION_MS: u64 = 300_000;
const MEDIA_VIEWER_FFPROBE_MAX_STDOUT_BYTES: usize = 1024 * 1024;
const MEDIA_VIEWER_FFPROBE_MAX_STDERR_BYTES: usize = 32 * 1024;
const MEDIA_VIEWER_FFPROBE_TIMEOUT: Duration = Duration::from_secs(30);

impl TrackContentApp {
    pub(super) fn open_media_viewer(&mut self, ctx: &egui::Context) {
        self.choose_right_panel_tab(RightPanelTab::MediaViewer, ctx);
        self.pick_media_viewer_file(ctx);
    }

    pub(super) fn show_project_media_in_viewer(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.choose_right_panel_tab(RightPanelTab::MediaViewer, ctx);
        self.load_media_viewer_file(path, ctx);
    }

    pub(super) fn render_media_viewer(&mut self, ui: &mut egui::Ui) {
        self.poll_media_viewer_io(ui.ctx());
        self.poll_media_viewer_duration(ui.ctx());

        let mut pick_file = false;
        let mut close_viewer = false;
        ui.horizontal(|ui| {
            ui.heading("Visionneuse média");
            if ui.button("Ouvrir…").clicked() {
                pick_file = true;
            }
            if ui
                .small_button("×")
                .on_hover_text("Fermer l’onglet Média")
                .clicked()
            {
                close_viewer = true;
            }
        });

        if let Some(error) = &self.media_viewer.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if self.media_viewer.io.dialog_rx.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Sélection du fichier en cours…");
            });
        }

        let Some(path) = self.media_viewer.path.clone() else {
            ui.label("Choisis une image ou une vidéo à afficher dans cette fenêtre.");
            if ui.button("Choisir un fichier…").clicked() {
                pick_file = true;
            }
            if pick_file {
                self.pick_media_viewer_file(ui.ctx());
            }
            if close_viewer {
                self.close_media_viewer(ui.ctx());
            }
            return;
        };

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        ui.small(path.display().to_string());

        if is_video_path(&path) {
            if self.media_viewer.video_duration_rx.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Lecture des informations de la vidéo…");
                });
            }
            if let Some(error) = self.media_viewer.video_duration_error.clone() {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    format!("{error} La durée est estimée à cinq minutes."),
                );
                if self.media_viewer.video_duration_rx.is_none()
                    && ui
                        .button("Réessayer la lecture des informations vidéo")
                        .clicked()
                {
                    self.media_viewer.video_duration_error = None;
                    let io_context = self.begin_media_viewer_io_request();
                    self.start_video_duration_probe(path.clone(), io_context, ui.ctx());
                }
            }
            if self.media_viewer.video_duration_limited {
                ui.small("La durée dépasse la limite de lecture de 24 heures.");
            }
            let duration_ms = self
                .media_viewer
                .video_duration_ms
                .unwrap_or(MEDIA_VIEWER_FALLBACK_DURATION_MS);
            ui.add_enabled_ui(self.media_viewer.video_duration_rx.is_none(), |ui| {
                self.media_video_preview_controls(
                    ui,
                    &format!("Lecture vidéo intégrée · {name}"),
                    duration_ms,
                );
            });
        } else if let Some((texture_path, texture)) = &self.media_viewer.image_texture {
            if texture_path == &path {
                let image_size = texture.size_vec2();
                let fit_width = ui.available_width().max(1.0);
                let fit_height = 620.0;
                let scale = (fit_width / image_size.x)
                    .min(fit_height / image_size.y)
                    .min(1.0);
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Image::new((texture.id(), image_size))
                            .fit_to_exact_size(image_size * scale),
                    );
                });
            }
            if self.media_viewer.io.image_rx.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Lecture et décodage de l’image en arrière-plan…");
                });
            }
        } else if self.media_viewer.io.image_rx.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Lecture et décodage de l’image en arrière-plan…");
            });
        }
        if self.media_viewer.error.is_some()
            && self
                .media_viewer
                .io
                .retry_image
                .as_ref()
                .is_some_and(|(_, retry_path)| self.media_viewer.path.as_ref() == Some(retry_path))
            && ui.button("Réessayer la lecture de l’image").clicked()
        {
            self.retry_media_viewer_image(ui.ctx());
        }

        if pick_file {
            self.pick_media_viewer_file(ui.ctx());
        }
        if close_viewer {
            self.close_media_viewer(ui.ctx());
        }
    }

    pub(super) fn close_media_viewer(&mut self, ctx: &egui::Context) {
        self.cancel_media_viewer_duration_probe();
        self.media_viewer.io.generation = self.media_viewer.io.generation.wrapping_add(1);
        self.media_viewer.io.dialog_rx = None;
        self.media_viewer.io.dialog_context = None;
        self.media_viewer.io.image_rx = None;
        self.media_viewer.io.image_context = None;
        self.media_viewer.io.retry_image = None;
        self.media_viewer.io.video_context = None;
        self.stop_media_viewer_playback();
        self.media_viewer.open = false;
        self.media_viewer.path = None;
        self.media_viewer.image_texture = None;
        self.media_viewer.player.external_video_path = None;
        self.media_viewer.player.external_duration_ms = None;
        self.media_viewer.player.duration_limit_ms = None;
        self.media_viewer.player.texture = None;
        self.media_viewer.player.playhead_ms = 0;
        self.media_viewer.player.error = None;
        self.media_viewer.video_duration_ms = None;
        self.media_viewer.video_duration_rx = None;
        self.media_viewer.video_duration_error = None;
        self.media_viewer.video_duration_limited = false;
        self.media_viewer.error = None;
        self.workspaces.panel.close_tab(RightPanelTab::MediaViewer);
        ctx.request_repaint();
    }

    pub(super) fn stop_media_viewer_playback(&mut self) {
        if self.media_viewer.path.as_deref().is_some_and(is_video_path) {
            self.stop_media_viewer_player();
        }
    }

    fn pick_media_viewer_file(&mut self, ctx: &egui::Context) {
        if self.media_viewer.io.dialog_rx.is_some() {
            return;
        }
        let io_context = self.begin_media_viewer_io_request();
        let picker = rfd::AsyncFileDialog::new()
            .set_title("Ouvrir une image ou une vidéo")
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
            .add_filter(
                "Vidéos",
                &["mp4", "mov", "mkv", "avi", "webm", "m4v", "mpeg", "mpg"],
            );
        let future = async move {
            picker
                .pick_file()
                .await
                .map(|file| file.path().to_path_buf())
        };
        match spawn_ui_future(ctx.clone(), "media-viewer-file-dialog", future) {
            Ok(receiver) => {
                self.media_viewer.io.dialog_context = Some(io_context);
                self.media_viewer.io.dialog_rx = Some(receiver);
                self.media_viewer.error = None;
            }
            Err(error) => self.media_viewer.error = Some(error),
        }
        ctx.request_repaint();
    }

    fn load_media_viewer_file(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.cancel_media_viewer_duration_probe();
        let io_context = self.begin_media_viewer_io_request();
        self.stop_media_viewer_player();
        self.media_viewer.open = true;
        self.media_viewer.path = Some(path.clone());
        self.media_viewer.video_duration_ms = None;
        self.media_viewer.video_duration_rx = None;
        self.media_viewer.io.video_context = None;
        self.media_viewer.video_duration_error = None;
        self.media_viewer.video_duration_limited = false;
        self.media_viewer.error = None;
        self.media_viewer.player.external_video_path = None;
        self.media_viewer.player.external_duration_ms = None;
        self.media_viewer.player.duration_limit_ms = Some(MEDIA_VIEWER_MAX_DURATION_MS);
        self.media_viewer.player.playhead_ms = 0;
        self.media_viewer.player.texture = None;
        self.media_viewer.player.error = None;

        if is_video_path(&path) {
            self.media_viewer.player.external_video_path = Some(path.clone());
            self.media_viewer.player.external_duration_ms = Some(MEDIA_VIEWER_FALLBACK_DURATION_MS);
            self.start_video_duration_probe(path, io_context, ctx);
        } else if is_image_path(&path) {
            self.media_viewer.io.retry_image = Some((io_context.clone(), path.clone()));
            self.start_media_viewer_image_load(path, io_context, ctx);
        } else {
            self.media_viewer.error = Some(
                "Ce format n’est pas pris en charge. Choisis une image ou une vidéo courante."
                    .to_owned(),
            );
        }
        ctx.request_repaint();
    }

    fn start_video_duration_probe(
        &mut self,
        path: PathBuf,
        io_context: MediaViewerIoContext,
        ctx: &egui::Context,
    ) {
        let probe_path = path.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let result = spawn_ui_worker(ctx.clone(), "desktop-media-duration-probe", move || {
            let executable = ffprobe_executable();
            probe_video_duration(&executable, &probe_path, &worker_cancelled)
        });
        match result {
            Ok(receiver) => {
                self.media_viewer.io.video_context = Some(io_context);
                self.media_viewer.io.duration_cancel = Some(cancelled);
                self.media_viewer.video_duration_rx = Some(receiver);
            }
            Err(error) => {
                self.media_viewer.io.video_context = None;
                self.media_viewer.io.duration_cancel = None;
                self.media_viewer.video_duration_rx = None;
                self.media_viewer.video_duration_error = Some(format!(
                    "Impossible de démarrer la lecture des informations vidéo : {error}."
                ));
            }
        }
    }

    fn begin_media_viewer_io_request(&mut self) -> MediaViewerIoContext {
        let project_id = self.shell.project_id.clone();
        let io = &mut self.media_viewer.io;
        io.generation = io.generation.wrapping_add(1).max(1);
        io.project_id = project_id.clone();
        MediaViewerIoContext {
            project_id,
            generation: io.generation,
        }
    }

    fn media_viewer_io_context_is_current(&self, context: &MediaViewerIoContext) -> bool {
        media_viewer_context_is_current(
            context,
            &self.shell.project_id,
            &self.media_viewer.io.project_id,
            self.media_viewer.io.generation,
        )
    }

    fn cancel_media_viewer_duration_probe(&mut self) {
        if let Some(cancelled) = self.media_viewer.io.duration_cancel.take() {
            cancelled.store(true, Ordering::Release);
        }
        self.media_viewer.io.video_context = None;
        self.media_viewer.video_duration_rx = None;
    }

    fn start_media_viewer_image_load(
        &mut self,
        path: PathBuf,
        io_context: MediaViewerIoContext,
        ctx: &egui::Context,
    ) {
        let worker_path = path.clone();
        match spawn_ui_worker(ctx.clone(), "media-viewer-image-decode", move || {
            decode_image_file(&worker_path)
        }) {
            Ok(receiver) => {
                self.media_viewer.io.image_context = Some((io_context, path));
                self.media_viewer.io.image_rx = Some(receiver);
                self.media_viewer.error = None;
            }
            Err(error) => self.media_viewer.error = Some(error),
        }
    }

    fn retry_media_viewer_image(&mut self, ctx: &egui::Context) {
        let Some((io_context, path)) = self.media_viewer.io.retry_image.clone() else {
            return;
        };
        if self.media_viewer.io.image_rx.is_some()
            || !self.media_viewer_io_context_is_current(&io_context)
            || self.media_viewer.path.as_ref() != Some(&path)
        {
            return;
        }
        self.start_media_viewer_image_load(path, io_context, ctx);
    }

    pub(super) fn poll_media_viewer_project_context(&mut self, ctx: &egui::Context) {
        if self.media_viewer.io.project_id != self.shell.project_id {
            let had_pending = self.media_viewer.io.dialog_rx.is_some()
                || self.media_viewer.io.image_rx.is_some()
                || self.media_viewer.io.video_context.is_some();
            let had_loaded_media = self.media_viewer.open
                || self.media_viewer.path.is_some()
                || self.media_viewer.image_texture.is_some()
                || self.media_viewer.player.external_video_path.is_some();
            self.close_media_viewer(ctx);
            self.media_viewer.io.project_id = self.shell.project_id.clone();
            if had_pending || had_loaded_media {
                self.media_viewer.error =
                    Some("La lecture a été écartée parce que le projet actif a changé.".to_owned());
            }
        }
    }

    fn poll_media_viewer_io(&mut self, ctx: &egui::Context) {
        let dialog_result = self
            .media_viewer
            .io
            .dialog_rx
            .as_ref()
            .map(Receiver::try_recv);
        match dialog_result {
            Some(Ok(path)) => {
                let context = self.media_viewer.io.dialog_context.take();
                self.media_viewer.io.dialog_rx = None;
                if let Some(context) = context
                    && self.media_viewer_io_context_is_current(&context)
                    && let Some(path) = path
                {
                    self.load_media_viewer_file(path, ctx);
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.media_viewer.io.dialog_context = None;
                self.media_viewer.io.dialog_rx = None;
                self.media_viewer.error =
                    Some("La boîte de dialogue s’est arrêtée sans résultat.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let image_result = self
            .media_viewer
            .io
            .image_rx
            .as_ref()
            .map(Receiver::try_recv);
        match image_result {
            Some(Ok(decoded)) => {
                self.media_viewer.io.image_rx = None;
                let context = self.media_viewer.io.image_context.take();
                if let Some((context, path)) = context
                    && self.media_viewer_io_context_is_current(&context)
                    && self.media_viewer.path.as_ref() == Some(&path)
                {
                    match decoded {
                        Ok(image) => {
                            let texture = ctx.load_texture(
                                format!("media-viewer-{}", uuid::Uuid::new_v4()),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.media_viewer.image_texture = Some((path, texture));
                            self.media_viewer.io.retry_image = None;
                            self.media_viewer.error = None;
                        }
                        Err(error) => self.media_viewer.error = Some(error),
                    }
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.media_viewer.io.image_rx = None;
                self.media_viewer.io.image_context = None;
                self.media_viewer.error =
                    Some("La lecture de l’image s’est arrêtée sans résultat.".to_owned());
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn poll_media_viewer_duration(&mut self, ctx: &egui::Context) {
        let result = match self.media_viewer.video_duration_rx.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    None
                }
                Err(TryRecvError::Disconnected) => Some(Err(
                    "La lecture des informations vidéo s’est arrêtée sans résultat.".to_owned(),
                )),
            },
            None => None,
        };
        let Some(result) = result else {
            return;
        };
        self.media_viewer.video_duration_rx = None;
        self.media_viewer.io.duration_cancel = None;
        let context = self.media_viewer.io.video_context.take();
        if !context
            .as_ref()
            .is_some_and(|context| self.media_viewer_io_context_is_current(context))
        {
            return;
        }
        match result {
            Ok(duration_ms) => {
                let limited = duration_ms > MEDIA_VIEWER_MAX_DURATION_MS;
                let duration_ms = duration_ms.clamp(1_000, MEDIA_VIEWER_MAX_DURATION_MS);
                self.media_viewer.video_duration_ms = Some(duration_ms);
                self.media_viewer.video_duration_limited = limited;
                self.media_viewer.player.external_duration_ms = Some(duration_ms);
                self.media_viewer.player.playhead_ms =
                    self.media_viewer.player.playhead_ms.min(duration_ms);
            }
            Err(error) => self.media_viewer.video_duration_error = Some(error),
        }
        ctx.request_repaint();
    }
}

pub(super) fn media_viewer_supports_path(path: &Path) -> bool {
    is_image_path(path) || is_video_path(path)
}

fn is_image_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp")
    )
}

fn media_viewer_context_is_current(
    context: &MediaViewerIoContext,
    active_project_id: &str,
    io_project_id: &str,
    generation: u64,
) -> bool {
    context.project_id == active_project_id
        && context.project_id == io_project_id
        && context.generation == generation
}

fn is_video_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "mpeg" | "mpg")
    )
}

fn decode_image_file(path: &Path) -> Result<egui::ColorImage, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("Impossible de lire l’image : {error}"))?;
    if !metadata.is_file() {
        return Err("Le chemin choisi ne désigne pas un fichier image.".to_owned());
    }
    if metadata.len() > MEDIA_VIEWER_IMAGE_MAX_BYTES {
        return Err("L’image dépasse la limite de lecture de 32 Mio.".to_owned());
    }
    let dimensions = image::ImageReader::open(path)
        .map_err(|error| format!("Impossible d’ouvrir l’image : {error}"))?
        .into_dimensions()
        .map_err(|error| format!("Les dimensions de l’image sont illisibles : {error}"))?;
    let pixels = u64::from(dimensions.0).saturating_mul(u64::from(dimensions.1));
    if pixels == 0 || pixels > MEDIA_VIEWER_IMAGE_MAX_PIXELS {
        return Err("L’image dépasse la limite de 24 millions de pixels.".to_owned());
    }
    let mut reader = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir les données de l’image : {error}"))?
        .take(MEDIA_VIEWER_IMAGE_MAX_BYTES.saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len().min(MEDIA_VIEWER_IMAGE_MAX_BYTES) as usize);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de lire les données de l’image : {error}"))?;
    if bytes.len() as u64 > MEDIA_VIEWER_IMAGE_MAX_BYTES {
        return Err("L’image dépasse la limite de lecture de 32 Mio.".to_owned());
    }
    let decoded = image::load_from_memory(&bytes)
        .map_err(|error| format!("Le format de l’image n’est pas lisible : {error}"))?
        .to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        decoded.as_raw(),
    ))
}

fn ffprobe_executable() -> PathBuf {
    if let Ok(ffmpeg) = TrackContentApp::ffmpeg_executable()
        && let Some(directory) = ffmpeg.parent()
    {
        let sibling = directory.join(if cfg!(windows) {
            "ffprobe.exe"
        } else {
            "ffprobe"
        });
        if sibling.is_file() {
            return sibling;
        }
    }
    PathBuf::from(if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    })
}

fn probe_video_duration(
    executable: &Path,
    path: &Path,
    cancelled: &AtomicBool,
) -> Result<u64, String> {
    let mut command = crate::system_command::background_command(executable);
    command
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = crate::worker::run_media_command_cancellable(
        &mut command,
        MEDIA_VIEWER_FFPROBE_MAX_STDOUT_BYTES,
        MEDIA_VIEWER_FFPROBE_MAX_STDERR_BYTES,
        MEDIA_VIEWER_FFPROBE_TIMEOUT,
        Some(cancelled),
    )
    .map_err(|error| format!("La durée de la vidéo n’a pas pu être lue : {error}."))?;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if details.is_empty() {
            format!("FFprobe a terminé avec le code {}.", output.status)
        } else {
            format!("FFprobe n’a pas lu la vidéo : {details}")
        });
    }
    let seconds = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .map_err(|error| format!("La durée de la vidéo est illisible : {error}."))?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err("La durée de la vidéo est absente ou invalide.".to_owned());
    }
    Ok((seconds * 1000.0).round() as u64)
}

#[cfg(test)]
mod media_viewer_context_tests {
    use super::{MediaViewerIoContext, media_viewer_context_is_current, media_viewer_supports_path};
    use std::path::Path;

    #[test]
    fn viewer_accepts_only_supported_image_and_video_extensions() {
        for path in ["source.PNG", "photo.jpeg", "clip.mp4", "movie.WEBM"] {
            assert!(media_viewer_supports_path(Path::new(path)), "{path}");
        }
        for path in ["notes.md", "source.svg", "audio.mp3", "clip.exe"] {
            assert!(!media_viewer_supports_path(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn old_request_stays_stale_when_the_same_project_becomes_active_again() {
        let first = MediaViewerIoContext {
            project_id: "project-a".into(),
            generation: 1,
        };
        assert!(!media_viewer_context_is_current(
            &first,
            "project-a",
            "project-a",
            3,
        ));
    }
}
