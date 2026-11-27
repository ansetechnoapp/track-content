use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TimelineShareTarget {
    Range {
        start_us: i64,
        end_us: i64,
        #[serde(default)]
        track_ids: Option<Vec<String>>,
    },
    Clip {
        clip_id: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineShareContext {
    pub project_id: String,
    pub composition_id: String,
    pub composition_revision: u64,
    pub edit_revision: u64,
    pub fps_num: u32,
    pub fps_den: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelineShareSnapshot {
    pub context: TimelineShareContext,
    pub targets: Vec<TimelineShareTarget>,
}

pub fn timeline_share_target_label(index: usize) -> String {
    let mut value = index.saturating_add(1);
    let mut label = Vec::new();
    while value > 0 {
        value -= 1;
        label.push((b'A' + (value % 26) as u8) as char);
        value /= 26;
    }
    label.iter().rev().collect()
}

#[derive(Default)]
pub struct TimelineShareSelection {
    enabled: bool,
    context: Option<TimelineShareContext>,
    targets: Vec<TimelineShareTarget>,
    drag_start_us: Option<i64>,
    drag_end_us: Option<i64>,
    notice: Option<String>,
    persistent_notice: Option<String>,
}

impl TimelineShareSelection {
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.drag_start_us = None;
            self.drag_end_us = None;
        }
    }

    pub fn targets(&self) -> &[TimelineShareTarget] {
        &self.targets
    }

    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    pub fn persistent_notice(&self) -> Option<&str> {
        self.persistent_notice.as_deref()
    }

    pub fn clear_notice(&mut self) {
        self.notice = None;
        self.persistent_notice = None;
    }

    pub fn range_preview(&self) -> Option<(i64, i64)> {
        self.drag_start_us.zip(self.drag_end_us)
    }

    pub fn set_context(&mut self, context: TimelineShareContext) -> bool {
        let changed = self.context.as_ref().is_some_and(|current| {
            current.project_id != context.project_id
                || current.composition_id != context.composition_id
                || current.edit_revision != context.edit_revision
                || current.fps_num != context.fps_num
                || current.fps_den != context.fps_den
        });
        if changed {
            self.invalidate(
                "Le projet ou le montage a changé : la sélection à partager a été effacée.",
            );
        }
        self.context = Some(context);
        changed
    }

    pub fn begin_range(&mut self, time_us: i64) {
        self.clear_notice();
        self.drag_start_us = Some(time_us.max(0));
        self.drag_end_us = Some(time_us.max(0));
    }

    pub fn update_range(&mut self, time_us: i64) {
        if self.drag_start_us.is_some() {
            self.drag_end_us = Some(time_us.max(0));
        }
    }

    pub fn cancel_range(&mut self) {
        self.drag_start_us = None;
        self.drag_end_us = None;
    }

    pub fn finish_range(&mut self, max_end_us: i64) -> bool {
        let Some((start, end)) = self.range_preview() else {
            return false;
        };
        self.drag_start_us = None;
        self.drag_end_us = None;
        let Some(context) = self.context.as_ref() else {
            return false;
        };
        let max_end_us = max_end_us.max(0);
        let fps_num = context.fps_num.max(1);
        let fps_den = context.fps_den.max(1);
        let frame_denominator = 1_000_000_i128 * i128::from(fps_den);
        let max_frame_numerator = i128::from(max_end_us) * i128::from(fps_num);
        let max_frame = ((max_frame_numerator + frame_denominator - 1) / frame_denominator)
            .clamp(0, i128::from(u32::MAX));
        if max_frame == 0 {
            return false;
        }

        let frame_index = |time_us: i64| {
            ((i128::from(time_us.max(0)) * i128::from(fps_num) + frame_denominator / 2)
                / frame_denominator)
                .clamp(0, max_frame)
        };
        let frame_time = |frame: i128| {
            ((frame * frame_denominator + i128::from(fps_num) / 2) / i128::from(fps_num))
                .min(i128::from(i64::MAX)) as i64
        };

        let mut start_frame = frame_index(start.min(end));
        let mut end_frame = frame_index(start.max(end));
        if end_frame <= start_frame {
            if start_frame >= max_frame {
                start_frame = max_frame - 1;
                end_frame = max_frame;
            } else {
                end_frame = start_frame + 1;
            }
        }
        let start_us = frame_time(start_frame);
        let end_us = frame_time(end_frame);
        if end_us <= start_us {
            return false;
        }
        self.targets.push(TimelineShareTarget::Range {
            start_us,
            end_us,
            track_ids: None,
        });
        true
    }

    pub fn toggle_clip(&mut self, clip_id: &str) -> bool {
        if self.context.is_none() || clip_id.is_empty() {
            return false;
        }
        self.clear_notice();
        if let Some(index) = self.targets.iter().position(|target| {
            matches!(target, TimelineShareTarget::Clip { clip_id: selected } if selected == clip_id)
        }) {
            self.targets.remove(index);
        } else {
            self.targets.push(TimelineShareTarget::Clip {
                clip_id: clip_id.to_owned(),
            });
        }
        true
    }

    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.targets.len() {
            return false;
        }
        self.targets.remove(index);
        true
    }

    pub fn clear(&mut self) -> bool {
        let had_targets = !self.targets.is_empty();
        self.targets.clear();
        self.drag_start_us = None;
        self.drag_end_us = None;
        self.clear_notice();
        had_targets
    }

    pub fn toggle_range_track(
        &mut self,
        target_index: usize,
        track_id: &str,
        all_track_ids: &[String],
    ) -> bool {
        let Some(TimelineShareTarget::Range { track_ids, .. }) = self.targets.get_mut(target_index)
        else {
            return false;
        };
        if all_track_ids.len() < 2 || !all_track_ids.iter().any(|id| id == track_id) {
            return false;
        }
        let selected = track_ids.get_or_insert_with(|| all_track_ids.to_vec());
        if selected.iter().any(|id| id == track_id) {
            if selected.len() == 1 {
                return false;
            }
            selected.retain(|id| id != track_id);
        } else {
            selected.push(track_id.to_owned());
            selected.sort();
            selected.dedup();
        }
        if selected.len() == all_track_ids.len()
            && all_track_ids.iter().all(|id| selected.contains(id))
        {
            *track_ids = None;
        }
        true
    }

    pub fn set_range_track_scope(
        &mut self,
        target_index: usize,
        track_ids: Option<Vec<String>>,
        all_track_ids: &[String],
    ) -> bool {
        let Some(TimelineShareTarget::Range {
            track_ids: current, ..
        }) = self.targets.get_mut(target_index)
        else {
            return false;
        };
        let normalized = track_ids.map(|mut ids| {
            ids.retain(|id| all_track_ids.iter().any(|track_id| track_id == id));
            ids.sort();
            ids.dedup();
            ids
        });
        if normalized.as_ref().is_some_and(Vec::is_empty) {
            return false;
        }
        *current = normalized.filter(|ids| {
            ids.len() < all_track_ids.len() || !all_track_ids.iter().all(|id| ids.contains(id))
        });
        true
    }

    pub fn snapshot(&self) -> Option<TimelineShareSnapshot> {
        if self.targets.is_empty() {
            return None;
        }
        Some(TimelineShareSnapshot {
            context: self.context.clone()?,
            targets: self.targets.clone(),
        })
    }

    pub fn invalidate_for_edit(&mut self) {
        self.invalidate("Le montage a été modifié : la sélection à partager a été effacée.");
    }

    pub fn invalidate_for_context_change(&mut self) {
        self.invalidate(
            "Le projet ou le montage a changé : la sélection à partager a été effacée.",
        );
    }

    fn invalidate(&mut self, message: &'static str) {
        let had_selection = !self.targets.is_empty() || self.drag_start_us.is_some();
        self.targets.clear();
        self.drag_start_us = None;
        self.drag_end_us = None;
        self.context = None;
        if had_selection {
            self.notice = Some(message.to_owned());
            self.persistent_notice = Some(message.to_owned());
        }
    }
}

pub(super) struct TimelineToolsState {
    snap_enabled: bool,
    main_track_magnet_enabled: bool,
    pending_link_source: Option<String>,
    recording: Option<ActiveRecording>,
    share_selection: TimelineShareSelection,
}

impl Default for TimelineToolsState {
    fn default() -> Self {
        Self {
            snap_enabled: true,
            main_track_magnet_enabled: true,
            pending_link_source: None,
            recording: None,
            share_selection: TimelineShareSelection::default(),
        }
    }
}

struct ActiveRecording {
    project_id: String,
    composition_id: String,
    track_id: String,
    start_us: i64,
    output_path: PathBuf,
    stop_tx: Sender<()>,
    cancelled: Arc<AtomicBool>,
    receiver: Receiver<RecorderMessage>,
    state: RecorderUiState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecorderUiState {
    Starting,
    Recording,
    Finishing,
}

enum RecorderMessage {
    Started(String),
    Finished(Result<PathBuf, String>),
}

pub(super) enum RecordingEvent {
    Started(String),
    Finished {
        project_id: String,
        composition_id: String,
        track_id: String,
        start_us: i64,
        result: Result<Option<PathBuf>, String>,
    },
}

enum CaptureResult {
    Complete(PathBuf),
    Cancelled,
}

enum CaptureInput {
    #[cfg(windows)]
    DirectShow(String),
    #[cfg(test)]
    Lavfi(&'static str),
}

impl TimelineToolsState {
    pub fn share_selection(&self) -> &TimelineShareSelection {
        &self.share_selection
    }

    pub fn share_selection_mut(&mut self) -> &mut TimelineShareSelection {
        &mut self.share_selection
    }

    pub fn snap_enabled(&self) -> bool {
        self.snap_enabled
    }

    pub fn toggle_snap(&mut self) -> bool {
        self.snap_enabled = !self.snap_enabled;
        self.snap_enabled
    }

    pub fn set_snap_enabled(&mut self, enabled: bool) -> bool {
        self.snap_enabled = enabled;
        self.snap_enabled
    }

    pub fn main_track_magnet_enabled(&self) -> bool {
        self.main_track_magnet_enabled
    }

    pub fn set_main_track_magnet_enabled(&mut self, enabled: bool) -> bool {
        self.main_track_magnet_enabled = enabled;
        self.main_track_magnet_enabled
    }

    pub fn toggle_main_track_magnet(&mut self) -> bool {
        self.main_track_magnet_enabled = !self.main_track_magnet_enabled;
        self.main_track_magnet_enabled
    }

    pub fn pending_link_source(&self) -> Option<&str> {
        self.pending_link_source.as_deref()
    }

    pub fn set_pending_link_source(&mut self, clip_id: Option<String>) {
        self.pending_link_source = clip_id;
    }

    pub fn cancel_link(&mut self) {
        self.pending_link_source = None;
    }

    pub fn recording_active(&self) -> bool {
        self.recording.is_some()
    }

    pub fn recording_is_capturing(&self) -> bool {
        self.recording
            .as_ref()
            .is_some_and(|recording| recording.state == RecorderUiState::Recording)
    }

    pub fn start_recording(
        &mut self,
        ffmpeg: PathBuf,
        project_id: String,
        composition_id: String,
        track_id: String,
        start_us: i64,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if self.recording.is_some() {
            return Err("Un enregistrement est déjà en cours.".into());
        }
        let output_path = std::env::temp_dir().join(format!(
            "track-content-voiceover-{}.wav",
            uuid::Uuid::new_v4()
        ));
        let (stop_tx, stop_rx) = mpsc::channel();
        let (tx, receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let worker_output_path = output_path.clone();
        let worker_ctx = ctx.clone();
        thread::Builder::new()
            .name("studio-voiceover-recording".into())
            .spawn(move || {
                let result = capture_microphone(
                    &ffmpeg,
                    &worker_output_path,
                    stop_rx,
                    &tx,
                    &worker_cancelled,
                );
                let message = match result {
                    Ok(CaptureResult::Complete(path)) => RecorderMessage::Finished(Ok(path)),
                    Ok(CaptureResult::Cancelled) => {
                        RecorderMessage::Finished(Err("__cancelled__".into()))
                    }
                    Err(error) => RecorderMessage::Finished(Err(error)),
                };
                if tx.send(message).is_err() {
                    let _ = std::fs::remove_file(&worker_output_path);
                }
                worker_ctx.request_repaint();
            })
            .map_err(|error| format!("Impossible de démarrer l’enregistrement : {error}"))?;
        self.recording = Some(ActiveRecording {
            project_id,
            composition_id,
            track_id,
            start_us,
            output_path,
            stop_tx,
            cancelled,
            receiver,
            state: RecorderUiState::Starting,
        });
        Ok(())
    }

    pub fn stop_recording(&mut self) -> Result<(), String> {
        let Some(recording) = &mut self.recording else {
            return Err("Aucun enregistrement n’est en cours.".into());
        };
        if recording.state != RecorderUiState::Finishing {
            recording.state = RecorderUiState::Finishing;
            recording.cancelled.store(true, Ordering::Release);
            let _ = recording.stop_tx.send(());
        }
        Ok(())
    }

    pub fn poll_recording(&mut self, ctx: &egui::Context) -> Option<RecordingEvent> {
        let recording = self.recording.as_mut()?;
        match recording.receiver.try_recv() {
            Ok(RecorderMessage::Started(device)) => {
                recording.state = RecorderUiState::Recording;
                ctx.request_repaint();
                Some(RecordingEvent::Started(device))
            }
            Ok(RecorderMessage::Finished(result)) => {
                let recording = self.recording.take()?;
                ctx.request_repaint();
                Some(RecordingEvent::Finished {
                    project_id: recording.project_id,
                    composition_id: recording.composition_id,
                    track_id: recording.track_id,
                    start_us: recording.start_us,
                    result: match result {
                        Ok(path) => Ok(Some(path)),
                        Err(message) if message == "__cancelled__" => Ok(None),
                        Err(error) => Err(error),
                    },
                })
            }
            Err(TryRecvError::Disconnected) => {
                let recording = self.recording.take()?;
                let _ = std::fs::remove_file(&recording.output_path);
                Some(RecordingEvent::Finished {
                    project_id: recording.project_id,
                    composition_id: recording.composition_id,
                    track_id: recording.track_id,
                    start_us: recording.start_us,
                    result: Err("Le processus d’enregistrement s’est interrompu.".into()),
                })
            }
            Err(TryRecvError::Empty) => {
                if recording.state != RecorderUiState::Finishing {
                    ctx.request_repaint_after(Duration::from_millis(120));
                }
                None
            }
        }
    }
}

impl Drop for TimelineToolsState {
    fn drop(&mut self) {
        if let Some(recording) = &self.recording {
            recording.cancelled.store(true, Ordering::Release);
            let _ = recording.stop_tx.send(());
        }
    }
}

fn capture_microphone(
    ffmpeg: &std::path::Path,
    output_path: &std::path::Path,
    stop_rx: Receiver<()>,
    tx: &Sender<RecorderMessage>,
    cancelled: &AtomicBool,
) -> Result<CaptureResult, String> {
    #[cfg(not(windows))]
    {
        let _ = (ffmpeg, output_path, stop_rx, tx, cancelled);
        return Err(
            "L’enregistrement direct nécessite FFmpeg avec l’entrée DirectShow de Windows.".into(),
        );
    }

    #[cfg(windows)]
    {
        if cancellation_requested(&stop_rx, cancelled) {
            return Ok(CaptureResult::Cancelled);
        }
        let listing = match run_hidden_command_cancellable(
            ffmpeg,
            [
                "-hide_banner",
                "-list_devices",
                "true",
                "-f",
                "dshow",
                "-i",
                "dummy",
            ],
            cancelled,
        ) {
            Ok(output) => output,
            Err(error) if cancelled.load(Ordering::Acquire) => {
                let _ = error;
                return Ok(CaptureResult::Cancelled);
            }
            Err(error) => {
                return Err(format!(
                    "Impossible de détecter les micros avec FFmpeg : {error}"
                ));
            }
        };
        if cancellation_requested(&stop_rx, cancelled) {
            return Ok(CaptureResult::Cancelled);
        }
        let stderr = String::from_utf8_lossy(&listing.stderr);
        let devices = audio_device_names(&stderr);
        let device = preferred_microphone(&devices).ok_or_else(|| {
            "Aucun micro DirectShow n’est disponible sur cet ordinateur.".to_owned()
        })?;
        capture_audio_input(
            ffmpeg,
            output_path,
            CaptureInput::DirectShow(device),
            stop_rx,
            tx,
        )
    }
}

#[cfg(any(windows, test))]
fn capture_audio_input(
    ffmpeg: &std::path::Path,
    output_path: &std::path::Path,
    input: CaptureInput,
    stop_rx: Receiver<()>,
    tx: &Sender<RecorderMessage>,
) -> Result<CaptureResult, String> {
    if stop_rx.try_recv().is_ok() {
        return Ok(CaptureResult::Cancelled);
    }
    let mut command = crate::system_command::background_command(ffmpeg);
    command.args(["-hide_banner", "-loglevel", "error", "-nostats", "-y"]);
    let label = match input {
        #[cfg(windows)]
        CaptureInput::DirectShow(device) => {
            command
                .args(["-thread_queue_size", "1024", "-f", "dshow", "-i"])
                .arg(format!("audio={device}"));
            device
        }
        #[cfg(test)]
        CaptureInput::Lavfi(filter) => {
            command.args(["-re", "-f", "lavfi", "-i", filter]);
            "source synthétique".to_owned()
        }
    };
    command
        .args(["-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le", "-f", "wav"])
        .arg(output_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("Impossible d’ouvrir la source audio « {label} » : {error}"))?;
    thread::sleep(Duration::from_millis(350));
    if let Some(status) = child
        .try_wait()
        .map_err(|error| format!("Impossible de démarrer l’enregistrement : {error}"))?
    {
        let detail = read_child_stderr(&mut child);
        let _ = std::fs::remove_file(output_path);
        return Err(if detail.is_empty() {
            format!("FFmpeg a fermé la source « {label} » avec le code {status}.")
        } else {
            format!("Impossible d’enregistrer avec « {label} » : {detail}")
        });
    }
    let _ = tx.send(RecorderMessage::Started(label));

    loop {
        match stop_rx.recv_timeout(Duration::from_millis(150)) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                if let Some(status) = child
                    .try_wait()
                    .map_err(|error| format!("Erreur pendant l’enregistrement : {error}"))?
                {
                    let detail = read_child_stderr(&mut child);
                    let _ = std::fs::remove_file(output_path);
                    return Err(if detail.is_empty() {
                        format!("L’enregistrement s’est arrêté de façon inattendue ({status}).")
                    } else {
                        format!("L’enregistrement s’est arrêté : {detail}")
                    });
                }
            }
        }
    }

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"q\n");
        let _ = stdin.flush();
    }
    let deadline = Instant::now() + Duration::from_secs(8);
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| format!("Impossible de fermer l’enregistrement : {error}"))?
        {
            break Some(status);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        thread::sleep(Duration::from_millis(100));
    };
    let detail = read_child_stderr(&mut child);
    if status.is_none() {
        let _ = std::fs::remove_file(output_path);
        return Err("FFmpeg n’a pas terminé la voix off après la demande d’arrêt.".into());
    }
    if !status.is_some_and(|status| status.success()) {
        let _ = std::fs::remove_file(output_path);
        return Err(if detail.is_empty() {
            "FFmpeg n’a pas pu finaliser la voix off.".into()
        } else {
            format!("FFmpeg n’a pas pu finaliser la voix off : {detail}")
        });
    }
    let metadata = std::fs::metadata(output_path)
        .map_err(|error| format!("Le fichier de voix off est absent : {error}"))?;
    if metadata.len() <= 44 {
        let _ = std::fs::remove_file(output_path);
        return Err(
            "La voix off ne contient aucun son. Garde le micro actif un peu plus longtemps.".into(),
        );
    }
    Ok(CaptureResult::Complete(output_path.to_owned()))
}

#[cfg(windows)]
fn run_hidden_command_cancellable<const N: usize>(
    executable: &std::path::Path,
    args: [&str; N],
    cancelled: &AtomicBool,
) -> Result<std::process::Output, String> {
    let mut command = crate::system_command::background_command(executable);
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::worker::run_media_command_cancellable(
        &mut command,
        8 * 1024,
        256 * 1024,
        Duration::from_secs(12),
        Some(cancelled),
    )
}

#[cfg(any(windows, test))]
fn cancellation_requested(stop_rx: &Receiver<()>, cancelled: &AtomicBool) -> bool {
    cancelled.load(Ordering::Acquire)
        || matches!(stop_rx.try_recv(), Ok(()) | Err(TryRecvError::Disconnected))
}

fn read_child_stderr(child: &mut Child) -> String {
    let Some(mut stderr) = child.stderr.take() else {
        return String::new();
    };
    let mut output = String::new();
    let _ = stderr.read_to_string(&mut output);
    output.lines().last().unwrap_or_default().trim().to_owned()
}

fn audio_device_names(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| line.contains("(audio)"))
        .filter_map(|line| {
            let start = line.find('"')? + 1;
            let end = start + line[start..].find('"')?;
            let name = line[start..end].trim();
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}

fn preferred_microphone(devices: &[String]) -> Option<String> {
    devices
        .iter()
        .find(|device| {
            let device = device.to_ascii_lowercase();
            device.contains("microphone") || device.contains("micro") || device.contains("mic ")
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microphone_enumeration_observes_shared_cancel_token_before_start() {
        let (_stop_tx, stop_rx) = mpsc::channel();
        let cancelled = AtomicBool::new(true);
        assert!(cancellation_requested(&stop_rx, &cancelled));
    }

    #[test]
    fn microphone_enumeration_observes_stop_request_before_start() {
        let (stop_tx, stop_rx) = mpsc::channel();
        let cancelled = AtomicBool::new(false);
        stop_tx.send(()).unwrap();
        assert!(cancellation_requested(&stop_rx, &cancelled));
    }

    fn selection_with_context() -> TimelineShareSelection {
        let mut selection = TimelineShareSelection::default();
        selection.set_context(TimelineShareContext {
            project_id: "project-1".into(),
            composition_id: "composition-1".into(),
            composition_revision: 4,
            edit_revision: 7,
            fps_num: 30,
            fps_den: 1,
        });
        selection
    }

    #[test]
    fn share_selection_keeps_multiple_ranges_and_whole_clips_distinct() {
        let mut selection = selection_with_context();
        selection.begin_range(1_000_000);
        selection.update_range(2_000_000);
        assert!(selection.finish_range(10_000_000));
        selection.begin_range(1_500_000);
        selection.update_range(2_500_000);
        assert!(selection.finish_range(10_000_000));
        selection.begin_range(4_000_000);
        selection.update_range(5_000_000);
        assert!(selection.finish_range(10_000_000));
        assert!(selection.toggle_clip("clip-a"));
        assert_eq!(selection.targets().len(), 4);
        assert!(matches!(
            selection.targets()[0],
            TimelineShareTarget::Range { .. }
        ));
        assert!(matches!(
            selection.targets()[1],
            TimelineShareTarget::Range { .. }
        ));
        assert!(matches!(
            selection.targets()[2],
            TimelineShareTarget::Range { .. }
        ));
        assert!(matches!(
            selection.targets()[3],
            TimelineShareTarget::Clip { .. }
        ));
        assert_eq!(selection.snapshot().unwrap().targets.len(), 4);
    }

    #[test]
    fn single_frame_range_is_frame_aligned_and_empty_targets_do_not_export() {
        let mut selection = selection_with_context();
        selection.begin_range(2_000_000);
        selection.update_range(2_000_000);
        assert!(selection.finish_range(10_000_000));
        assert!(matches!(
            selection.targets().first(),
            Some(TimelineShareTarget::Range {
                start_us: 2_000_000,
                end_us: 2_033_333,
                ..
            })
        ));
        assert!(selection.remove(0));
        assert!(selection.snapshot().is_none());
    }

    #[test]
    fn single_frame_at_fractional_frame_rate_uses_the_next_exact_boundary() {
        let mut selection = TimelineShareSelection::default();
        selection.set_context(TimelineShareContext {
            project_id: "project-1".into(),
            composition_id: "composition-1".into(),
            composition_revision: 1,
            edit_revision: 0,
            fps_num: 30_000,
            fps_den: 1_001,
        });
        selection.begin_range(1_001_000);
        selection.update_range(1_001_000);
        assert!(selection.finish_range(10_000_000));
        assert!(matches!(
            selection.targets().first(),
            Some(TimelineShareTarget::Range {
                start_us: 1_001_000,
                end_us: 1_034_367,
                ..
            })
        ));
    }

    #[test]
    fn partial_final_frame_is_included_with_an_aligned_exclusive_end() {
        let mut selection = selection_with_context();
        selection.begin_range(9_966_667);
        selection.update_range(10_020_000);
        assert!(selection.finish_range(10_020_000));
        assert!(matches!(
            selection.targets().first(),
            Some(TimelineShareTarget::Range {
                start_us: 9_966_667,
                end_us: 10_033_333,
                ..
            })
        ));
    }

    #[test]
    fn single_frame_at_partial_timeline_end_selects_the_final_rendered_frame() {
        let mut selection = selection_with_context();
        selection.begin_range(10_020_000);
        selection.update_range(10_020_000);
        assert!(selection.finish_range(10_020_000));
        assert!(matches!(
            selection.targets().first(),
            Some(TimelineShareTarget::Range {
                start_us: 10_000_000,
                end_us: 10_033_333,
                ..
            })
        ));
    }

    #[test]
    fn range_track_filter_keeps_a_non_empty_subset_and_can_restore_all_tracks() {
        let mut selection = selection_with_context();
        selection.begin_range(0);
        selection.update_range(1_000_000);
        assert!(selection.finish_range(10_000_000));
        let tracks = vec!["video".to_owned(), "music".to_owned(), "titles".to_owned()];
        assert!(selection.toggle_range_track(0, "music", &tracks));
        assert!(matches!(
            selection.targets()[0],
            TimelineShareTarget::Range {
                track_ids: Some(_),
                ..
            }
        ));
        assert!(!selection.toggle_range_track(0, "video", &["video".to_owned()]));
        assert!(selection.toggle_range_track(0, "music", &tracks));
        assert!(matches!(
            selection.targets()[0],
            TimelineShareTarget::Range {
                track_ids: None,
                ..
            }
        ));
    }

    #[test]
    fn changed_context_clears_targets_and_explains_why() {
        let mut selection = selection_with_context();
        assert!(selection.toggle_clip("clip-a"));
        selection.invalidate_for_edit();
        assert!(selection.targets().is_empty());
        assert!(selection.snapshot().is_none());
        assert!(selection.take_notice().unwrap().contains("modifié"));
    }

    #[test]
    fn invalidation_notice_survives_consuming_the_transient_notice() {
        let mut selection = selection_with_context();
        assert!(selection.toggle_clip("clip-a"));
        selection.invalidate_for_edit();
        assert!(selection.take_notice().unwrap().contains("modifié"));
        assert!(selection.persistent_notice().unwrap().contains("modifié"));
        selection.clear_notice();
        assert!(selection.persistent_notice().is_none());
    }

    #[test]
    fn project_or_composition_context_change_clears_targets_with_notice() {
        let mut selection = selection_with_context();
        assert!(selection.toggle_clip("clip-a"));
        assert!(selection.set_context(TimelineShareContext {
            project_id: "project-2".into(),
            composition_id: "composition-2".into(),
            composition_revision: 1,
            edit_revision: 0,
            fps_num: 30,
            fps_den: 1,
        }));
        assert!(selection.targets().is_empty());
        assert!(
            selection
                .take_notice()
                .unwrap()
                .contains("projet ou le montage")
        );
    }

    #[test]
    fn clear_removes_every_target_and_discards_an_in_progress_range() {
        let mut selection = selection_with_context();
        assert!(selection.toggle_clip("clip-a"));
        selection.begin_range(1_000_000);
        selection.update_range(2_000_000);
        assert!(selection.clear());
        assert!(selection.targets().is_empty());
        assert!(selection.range_preview().is_none());
        assert!(!selection.clear());
    }

    #[test]
    fn saving_the_same_edit_revision_updates_the_saved_revision_without_clearing_targets() {
        let mut selection = selection_with_context();
        assert!(selection.toggle_clip("clip-a"));
        assert!(!selection.set_context(TimelineShareContext {
            project_id: "project-1".into(),
            composition_id: "composition-1".into(),
            composition_revision: 5,
            edit_revision: 7,
            fps_num: 30,
            fps_den: 1,
        }));
        let snapshot = selection.snapshot().unwrap();
        assert_eq!(snapshot.context.composition_revision, 5);
        assert_eq!(snapshot.targets.len(), 1);
    }

    #[test]
    fn share_target_labels_continue_after_z() {
        assert_eq!(timeline_share_target_label(0), "A");
        assert_eq!(timeline_share_target_label(25), "Z");
        assert_eq!(timeline_share_target_label(26), "AA");
        assert_eq!(timeline_share_target_label(27), "AB");
    }

    #[test]
    fn snap_mode_toggles_on_and_off_for_the_workspace_session() {
        let mut state = TimelineToolsState::default();
        assert!(state.snap_enabled());
        assert!(!state.toggle_snap());
        assert!(!state.snap_enabled());
        assert!(state.toggle_snap());
        assert!(state.snap_enabled());
    }

    #[test]
    fn pointer_cancellation_clears_a_pending_link_source() {
        let mut state = TimelineToolsState::default();
        state.set_pending_link_source(Some("clip-a".into()));
        assert_eq!(state.pending_link_source(), Some("clip-a"));
        state.cancel_link();
        assert_eq!(state.pending_link_source(), None);
    }

    #[test]
    fn parses_only_audio_inputs_reported_by_directshow() {
        let listing = r#"
[dshow @ 0000000000000001]  "Integrated Camera" (video)
[dshow @ 0000000000000001]  "Speakers (Realtek Audio)" (audio)
[dshow @ 0000000000000001]  "Microphone (Realtek Audio)" (audio)
"#;
        assert_eq!(
            audio_device_names(listing),
            vec![
                "Speakers (Realtek Audio)".to_owned(),
                "Microphone (Realtek Audio)".to_owned()
            ]
        );
    }

    #[test]
    fn prefers_a_microphone_over_other_audio_inputs() {
        let devices = vec!["Stereo Mix".into(), "Microphone (Realtek Audio)".into()];
        assert_eq!(
            preferred_microphone(&devices).as_deref(),
            Some("Microphone (Realtek Audio)")
        );
    }

    #[test]
    fn does_not_record_speakers_or_loopback_as_a_voiceover_microphone() {
        let devices = vec!["Speakers (Realtek Audio)".into(), "Stereo Mix".into()];
        assert_eq!(preferred_microphone(&devices), None);
    }

    #[test]
    #[ignore = "requires FFmpeg on PATH; uses synthetic audio, not a physical microphone"]
    fn synthetic_recording_stops_and_produces_a_finalized_wav() {
        let ffmpeg = PathBuf::from("ffmpeg");
        let output_path = std::env::temp_dir().join(format!(
            "track-content-voiceover-test-{}.wav",
            uuid::Uuid::new_v4()
        ));
        let (stop_tx, stop_rx) = mpsc::channel();
        let (tx, rx) = mpsc::channel();
        let worker_path = output_path.clone();
        let worker = thread::spawn(move || {
            capture_audio_input(
                &ffmpeg,
                &worker_path,
                CaptureInput::Lavfi("sine=frequency=440:sample_rate=48000"),
                stop_rx,
                &tx,
            )
        });
        thread::sleep(Duration::from_millis(900));
        let _ = stop_tx.send(());

        let result = worker.join().unwrap().unwrap();
        assert!(matches!(rx.try_recv(), Ok(RecorderMessage::Started(_))));
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Disconnected)));
        assert!(matches!(result, CaptureResult::Complete(_)));
        assert!(std::fs::metadata(&output_path).unwrap().len() > 44);
        let _ = std::fs::remove_file(output_path);
    }
}
