use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use super::egui;
use crate::editing_studio::{ScriptVisualCandidate, VisualCandidateKind};

const MAX_WIDTH: u32 = 1280;
const MAX_HEIGHT: u32 = 720;
const MAX_FPS: u32 = 15;

#[derive(Clone, Debug, PartialEq, Eq)]
struct CandidateKey {
    project_id: String,
    document_generation: u64,
    candidate_id: String,
    path: String,
    sha256: String,
}

struct PreviewFrame {
    key: CandidateKey,
    generation: u64,
    index: usize,
    start_us: i64,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

enum DecodeResult {
    EndOfStream,
    Stopped,
    Failed(String),
}

struct PreviewCompletion {
    key: CandidateKey,
    generation: u64,
    result: DecodeResult,
}

struct PreviewWorker {
    stop_tx: mpsc::Sender<()>,
    frame_rx: Receiver<PreviewFrame>,
    completion_rx: Receiver<PreviewCompletion>,
    join: JoinHandle<()>,
}

pub(crate) struct CandidateVideoPreviewState {
    key: Option<CandidateKey>,
    generation: u64,
    worker: Option<PreviewWorker>,
    reapers: Vec<JoinHandle<()>>,
    texture: Option<egui::TextureHandle>,
    playhead_us: i64,
    duration_us: i64,
    looping: bool,
    playing: bool,
    autoplay_requested: bool,
    error: Option<String>,
}

impl Default for CandidateVideoPreviewState {
    fn default() -> Self {
        Self {
            key: None,
            generation: 0,
            worker: None,
            reapers: Vec::new(),
            texture: None,
            playhead_us: 0,
            duration_us: 0,
            looping: false,
            playing: false,
            autoplay_requested: false,
            error: None,
        }
    }
}

impl CandidateVideoPreviewState {
    pub(super) fn is_active(&self) -> bool {
        self.playing || self.worker.is_some()
    }
}

impl Drop for CandidateVideoPreviewState {
    fn drop(&mut self) {
        if let Some(worker) = &self.worker {
            let _ = worker.stop_tx.send(());
        }
    }
}

pub(super) fn render(
    ui: &mut egui::Ui,
    state: &mut super::ScriptVisualsUiState,
    candidate: &ScriptVisualCandidate,
    ctx: &egui::Context,
) {
    if candidate.kind != VisualCandidateKind::Video || candidate.media_path.is_empty() {
        state.candidate_video_preview.autoplay_requested = false;
        deactivate(state);
        ui.label("Aperçu animé disponible pour les fichiers vidéo locaux vérifiés.");
        return;
    }
    let autoplay_requested = std::mem::take(&mut state.candidate_video_preview.autoplay_requested);
    let document_generation = state
        .external_revision_generation
        .wrapping_add(state.candidate_import_generation);
    let key = CandidateKey {
        project_id: state.project_id.clone(),
        document_generation,
        candidate_id: candidate.candidate_id.clone(),
        path: candidate.media_path.clone(),
        sha256: candidate.media_sha256.clone(),
    };
    if state.candidate_video_preview.key.as_ref() != Some(&key) {
        stop(state);
        let player = &mut state.candidate_video_preview;
        player.key = Some(key.clone());
        player.playhead_us = 0;
        player.duration_us = candidate.media_duration_us.max(0);
        player.texture = None;
        player.error = None;
    }
    super::ensure_candidate_file_status(super::gallery::preview_key(candidate), state, ctx);
    poll(state, candidate, ctx);
    let dimensions = output_dimensions(candidate.media_width, candidate.media_height);
    let player = &state.candidate_video_preview;
    let texture = player.texture.clone();
    let duration_us = player.duration_us.max(1);
    let playing = player.playing;
    let error = player.error.clone();
    let frame_size = egui::vec2(
        ui.available_width().clamp(180.0, dimensions.0 as f32),
        (ui.available_width().clamp(180.0, dimensions.0 as f32) * dimensions.1 as f32
            / dimensions.0 as f32)
            .min(dimensions.1 as f32),
    );
    ui.group(|ui| {
        ui.label(egui::RichText::new("Aperçu vidéo local").strong());
        if let Some(texture) = texture {
            ui.add(
                egui::Image::new((texture.id(), texture.size_vec2())).fit_to_exact_size(frame_size),
            );
        } else {
            ui.allocate_ui(frame_size, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label("Préparation de la vidéo…");
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            if playing {
                if ui.button("Pause").clicked() {
                    stop(state);
                }
            } else if ui.button("Lire").clicked() {
                if state.candidate_video_preview.playhead_us >= duration_us {
                    state.candidate_video_preview.playhead_us = 0;
                }
                start(state, candidate, true, ctx);
            }
            if ui.button("Recommencer").clicked() {
                stop(state);
                state.candidate_video_preview.playhead_us = 0;
                start(state, candidate, true, ctx);
            }
            ui.checkbox(&mut state.candidate_video_preview.looping, "Boucle");
            ui.label(format!(
                "Sortie ≤ {}×{} · {} i/s",
                dimensions.0, dimensions.1, MAX_FPS
            ));
        });
        let seek_us = &mut state.candidate_video_preview.playhead_us;
        let response = ui.add_enabled(
            !playing,
            egui::Slider::new(seek_us, 0..=duration_us)
                .text("Position")
                .custom_formatter(|value, _| format!("{:.2} s", value / 1_000_000.0)),
        );
        if response.changed() && !playing {
            stop(state);
            start(state, candidate, false, ctx);
        }
        if let Some(error) = error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
    });
    if autoplay_requested {
        start(state, candidate, true, ctx);
    } else if state.candidate_video_preview.texture.is_none()
        && state.candidate_video_preview.worker.is_none()
        && state.candidate_video_preview.error.is_none()
    {
        start(state, candidate, false, ctx);
    }
    if state.candidate_video_preview.playing {
        ctx.request_repaint_after(Duration::from_millis(25));
    }
}

pub(super) fn request_play(state: &mut super::ScriptVisualsUiState) {
    state.candidate_video_preview.autoplay_requested = true;
}

fn start(
    state: &mut super::ScriptVisualsUiState,
    candidate: &ScriptVisualCandidate,
    playback: bool,
    ctx: &egui::Context,
) {
    stop(state);
    let Some(key) = state.candidate_video_preview.key.clone() else {
        return;
    };
    let duration_us = state.candidate_video_preview.duration_us.max(1);
    let start_us = state
        .candidate_video_preview
        .playhead_us
        .clamp(0, duration_us.saturating_sub(1));
    let dimensions = output_dimensions(candidate.media_width, candidate.media_height);
    let executable = match super::super::TrackContentApp::ffmpeg_executable() {
        Ok(path) => path,
        Err(error) => {
            state.candidate_video_preview.error = Some(error);
            return;
        }
    };
    let command = match ffmpeg_command(
        executable,
        &candidate.media_path,
        start_us,
        duration_us.saturating_sub(start_us),
        dimensions,
        playback,
    ) {
        Ok(command) => command,
        Err(error) => {
            state.candidate_video_preview.error = Some(error);
            return;
        }
    };
    let Some(generation) = state.candidate_video_preview.generation.checked_add(1) else {
        state.candidate_video_preview.error =
            Some("Le compteur de lecture vidéo est épuisé.".into());
        return;
    };
    state.candidate_video_preview.generation = generation;
    match spawn_worker(command, key, generation, start_us, dimensions) {
        Ok(worker) => {
            state.candidate_video_preview.worker = Some(worker);
            state.candidate_video_preview.playing = playback;
            state.candidate_video_preview.error = None;
        }
        Err(error) => state.candidate_video_preview.error = Some(error),
    }
    ctx.request_repaint();
}

fn poll(
    state: &mut super::ScriptVisualsUiState,
    candidate: &ScriptVisualCandidate,
    ctx: &egui::Context,
) {
    let (current_key, current_generation) = {
        let player = &state.candidate_video_preview;
        (player.key.clone(), player.generation)
    };
    let mut frames = Vec::new();
    let mut completion = None;
    if let Some(worker) = &state.candidate_video_preview.worker {
        loop {
            match worker.frame_rx.try_recv() {
                Ok(frame) => frames.push(frame),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        match worker.completion_rx.try_recv() {
            Ok(done) => completion = Some(done),
            Err(TryRecvError::Disconnected) => {
                completion = Some(PreviewCompletion {
                    key: current_key.clone().unwrap_or(CandidateKey {
                        project_id: String::new(),
                        document_generation: 0,
                        candidate_id: String::new(),
                        path: String::new(),
                        sha256: String::new(),
                    }),
                    generation: current_generation,
                    result: DecodeResult::Failed(
                        "Le décodeur vidéo s’est arrêté sans résultat.".into(),
                    ),
                });
            }
            Err(TryRecvError::Empty) => {}
        }
    }
    for frame in frames {
        if current_key.as_ref() == Some(&frame.key) && frame.generation == current_generation {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &frame.rgba,
            );
            state.candidate_video_preview.texture = Some(ctx.load_texture(
                format!(
                    "script-visual-video-{}-{}",
                    frame.key.candidate_id, frame.index
                ),
                image,
                egui::TextureOptions::LINEAR,
            ));
            state.candidate_video_preview.playhead_us = frame
                .index
                .saturating_mul(1_000_000)
                .checked_div(MAX_FPS as usize)
                .unwrap_or_default()
                .saturating_add(frame.start_us.max(0) as usize)
                .min(candidate.media_duration_us.max(0) as usize)
                as i64;
        }
    }
    if let Some(done) = completion {
        if current_key.as_ref() == Some(&done.key)
            && done.generation == current_generation
            && state.candidate_video_preview.worker.is_some()
        {
            let looping = state.candidate_video_preview.looping;
            let should_loop = matches!(&done.result, DecodeResult::EndOfStream)
                && looping
                && state.candidate_video_preview.playing;
            match done.result {
                DecodeResult::EndOfStream => {
                    if should_loop {
                        state.candidate_video_preview.playhead_us = 0;
                    } else {
                        state.candidate_video_preview.playhead_us =
                            state.candidate_video_preview.duration_us;
                        state.candidate_video_preview.playing = false;
                    }
                }
                DecodeResult::Stopped => state.candidate_video_preview.playing = false,
                DecodeResult::Failed(error) => {
                    state.candidate_video_preview.playing = false;
                    state.candidate_video_preview.error = Some(error);
                }
            }
            if let Some(worker) = state.candidate_video_preview.worker.take() {
                state.candidate_video_preview.reapers.push(worker.join);
            }
            if should_loop {
                start(state, candidate, true, ctx);
            }
        }
    }
    let player = &mut state.candidate_video_preview;
    let mut remaining = Vec::with_capacity(player.reapers.len());
    for join in std::mem::take(&mut player.reapers) {
        if join.is_finished() {
            let _ = join.join();
        } else {
            remaining.push(join);
        }
    }
    player.reapers = remaining;
    if player.worker.is_some() {
        ctx.request_repaint_after(Duration::from_millis(20));
    }
}

fn stop(state: &mut super::ScriptVisualsUiState) {
    let player = &mut state.candidate_video_preview;
    player.generation = player.generation.wrapping_add(1).max(1);
    if let Some(worker) = player.worker.take() {
        let _ = worker.stop_tx.send(());
        player.reapers.push(worker.join);
    }
    player.playing = false;
}

fn deactivate(state: &mut super::ScriptVisualsUiState) {
    let player = &mut state.candidate_video_preview;
    if player.key.is_some() || player.worker.is_some() {
        stop(state);
        let player = &mut state.candidate_video_preview;
        player.key = None;
        player.texture = None;
        player.error = None;
    }
}

fn spawn_worker(
    command: Command,
    key: CandidateKey,
    generation: u64,
    start_us: i64,
    dimensions: (u32, u32),
) -> Result<PreviewWorker, String> {
    let (frame_tx, frame_rx) = mpsc::sync_channel(2);
    let (completion_tx, completion_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = mpsc::channel();
    let worker_key = key.clone();
    let join = thread::Builder::new()
        .name("studio-script-visuals-video-preview".into())
        .spawn(move || {
            let result = run_decoder(
                command,
                worker_key.clone(),
                generation,
                start_us,
                dimensions,
                frame_tx,
                stop_rx,
            );
            let _ = completion_tx.send(PreviewCompletion {
                key: worker_key,
                generation,
                result,
            });
        })
        .map_err(|error| format!("Impossible de démarrer l’aperçu vidéo : {error}"))?;
    Ok(PreviewWorker {
        stop_tx,
        frame_rx,
        completion_rx,
        join,
    })
}

fn run_decoder(
    mut command: Command,
    key: CandidateKey,
    generation: u64,
    start_us: i64,
    dimensions: (u32, u32),
    frame_tx: SyncSender<PreviewFrame>,
    stop_rx: Receiver<()>,
) -> DecodeResult {
    if key.sha256.len() != 64 || !key.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return DecodeResult::Failed("L’empreinte du candidat vidéo est invalide.".into());
    }
    match crate::editing_studio::hash_file(PathBuf::from(&key.path).as_path()) {
        Ok(hash) if hash.eq_ignore_ascii_case(&key.sha256) => {}
        Ok(_) => {
            return DecodeResult::Failed("Le fichier vidéo a changé depuis son import.".into());
        }
        Err(error) => return DecodeResult::Failed(error),
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return DecodeResult::Failed(format!("FFmpeg n’a pas démarré : {error}")),
    };
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return DecodeResult::Failed("La sortie vidéo décodée est indisponible.".into());
    };
    let Some(mut stderr) = child.stderr.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return DecodeResult::Failed("La sortie de diagnostic FFmpeg est indisponible.".into());
    };
    let child_shared = Arc::new(Mutex::new(child));
    let stop_flag = Arc::new(AtomicBool::new(false));
    let monitor_child = Arc::clone(&child_shared);
    let monitor_stopped = Arc::clone(&stop_flag);
    let monitor = thread::spawn(move || {
        loop {
            match stop_rx.recv_timeout(Duration::from_millis(25)) {
                Ok(()) => {
                    monitor_stopped.store(true, Ordering::Release);
                    if let Ok(mut child) = monitor_child.lock() {
                        let _ = child.kill();
                    }
                    break;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let exited = monitor_child
                        .lock()
                        .ok()
                        .and_then(|mut child| child.try_wait().ok().flatten())
                        .is_some();
                    if exited {
                        break;
                    }
                }
            }
        }
    });
    let mut stderr_bytes = Vec::new();
    let stderr_reader =
        thread::spawn(move || stderr.read_to_end(&mut stderr_bytes).map(|_| stderr_bytes));
    let frame_bytes = dimensions.0 as usize * dimensions.1 as usize * 4;
    let mut frame_index = 0usize;
    let read_result = loop {
        if stop_flag.load(Ordering::Acquire) {
            break Ok(());
        }
        let mut rgba = vec![0u8; frame_bytes];
        match read_exact_frame(&mut stdout, &mut rgba) {
            Ok(false) => break Ok(()),
            Ok(true) => {
                let frame = PreviewFrame {
                    key: key.clone(),
                    generation,
                    index: frame_index,
                    start_us,
                    width: dimensions.0,
                    height: dimensions.1,
                    rgba,
                };
                match frame_tx.try_send(frame) {
                    Ok(()) | Err(TrySendError::Full(_)) => {
                        frame_index = frame_index.saturating_add(1)
                    }
                    Err(TrySendError::Disconnected(_)) => {
                        if let Ok(mut child) = child_shared.lock() {
                            let _ = child.kill();
                        }
                        break Ok(());
                    }
                }
            }
            Err(error) => break Err(error),
        }
    };
    let status = child_shared
        .lock()
        .map_err(|_| "Le décodeur vidéo est verrouillé.".to_owned())
        .and_then(|mut child| child.wait().map_err(|error| error.to_string()));
    let _ = monitor.join();
    let stderr_text = stderr_reader
        .join()
        .ok()
        .and_then(Result::ok)
        .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
        .unwrap_or_default();
    if stop_flag.load(Ordering::Acquire) {
        return DecodeResult::Stopped;
    }
    if let Err(error) = read_result {
        return DecodeResult::Failed(format!("Lecture vidéo impossible : {error}"));
    }
    match status {
        Ok(status) if status.success() => DecodeResult::EndOfStream,
        Ok(status) => DecodeResult::Failed(if stderr_text.is_empty() {
            format!("FFmpeg a terminé avec le code {status}.")
        } else {
            format!("FFmpeg : {stderr_text}")
        }),
        Err(error) => DecodeResult::Failed(format!("Impossible de terminer FFmpeg : {error}")),
    }
}

fn ffmpeg_command(
    executable: PathBuf,
    source: &str,
    start_us: i64,
    remaining_us: i64,
    dimensions: (u32, u32),
    playback: bool,
) -> Result<Command, String> {
    if source.trim().is_empty() || remaining_us <= 0 || dimensions.0 == 0 || dimensions.1 == 0 {
        return Err("La source ou la durée de l’aperçu vidéo est invalide.".into());
    }
    let start = format!("{:.6}", start_us.max(0) as f64 / 1_000_000.0);
    let remaining = format!("{:.6}", remaining_us as f64 / 1_000_000.0);
    let filter = format!(
        "fps={MAX_FPS},scale={}:{}:force_original_aspect_ratio=decrease:flags=bicubic,pad={}:{}:(ow-iw)/2:(oh-ih)/2,format=rgba",
        dimensions.0, dimensions.1, dimensions.0, dimensions.1
    );
    let mut command = crate::system_command::background_command(executable);
    command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    if playback {
        command.arg("-re");
    }
    command.args([
        "-ss", &start, "-i", source, "-an", "-t", &remaining, "-vf", &filter,
    ]);
    if !playback {
        command.args(["-frames:v", "1"]);
    }
    command.args(["-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    Ok(command)
}

fn read_exact_frame(reader: &mut impl Read, rgba: &mut [u8]) -> Result<bool, String> {
    let mut filled = 0;
    while filled < rgba.len() {
        match reader.read(&mut rgba[filled..]) {
            Ok(0) if filled == 0 => return Ok(false),
            Ok(0) => return Err("Le décodeur a renvoyé une image partielle.".into()),
            Ok(count) => filled += count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(true)
}

fn output_dimensions(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (MAX_WIDTH, MAX_HEIGHT);
    }
    let factor = (MAX_WIDTH as f64 / width as f64)
        .min(MAX_HEIGHT as f64 / height as f64)
        .min(1.0);
    (
        ((width as f64 * factor).floor() as u32).max(1),
        ((height as f64 * factor).floor() as u32).max(1),
    )
}

#[cfg(test)]
mod tests {
    use super::{MAX_FPS, MAX_HEIGHT, MAX_WIDTH, output_dimensions};

    #[test]
    fn candidate_preview_dimensions_keep_source_size_or_fit_hd_bounds() {
        assert_eq!(output_dimensions(640, 480), (640, 480));
        assert_eq!(output_dimensions(1920, 1080), (1280, 720));
        let portrait = output_dimensions(720, 1280);
        assert!(portrait.0 <= MAX_WIDTH && portrait.1 <= MAX_HEIGHT);
        assert_eq!(portrait, (405, 720));
        assert_eq!(MAX_FPS, 15);
    }
}
