use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;

#[derive(Default)]
pub(super) struct TimelineToolsState {
    snap_enabled: bool,
    pending_link_source: Option<String>,
    recording: Option<ActiveRecording>,
}

struct ActiveRecording {
    project_id: String,
    composition_id: String,
    start_us: i64,
    output_path: PathBuf,
    stop_tx: Sender<()>,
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
    pub fn snap_enabled(&self) -> bool {
        self.snap_enabled
    }

    pub fn toggle_snap(&mut self) -> bool {
        self.snap_enabled = !self.snap_enabled;
        self.snap_enabled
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
        let worker_output_path = output_path.clone();
        let worker_ctx = ctx.clone();
        thread::Builder::new()
            .name("studio-voiceover-recording".into())
            .spawn(move || {
                let result = capture_microphone(&ffmpeg, &worker_output_path, stop_rx, &tx);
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
            start_us,
            output_path,
            stop_tx,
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
            let _ = recording.stop_tx.send(());
        }
    }
}

fn capture_microphone(
    ffmpeg: &std::path::Path,
    output_path: &std::path::Path,
    stop_rx: Receiver<()>,
    tx: &Sender<RecorderMessage>,
) -> Result<CaptureResult, String> {
    #[cfg(not(windows))]
    {
        let _ = (ffmpeg, output_path, stop_rx, tx);
        return Err(
            "L’enregistrement direct nécessite FFmpeg avec l’entrée DirectShow de Windows.".into(),
        );
    }

    #[cfg(windows)]
    {
        if stop_rx.try_recv().is_ok() {
            return Ok(CaptureResult::Cancelled);
        }
        let listing = run_hidden_command(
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
        )
        .map_err(|error| format!("Impossible de détecter les micros avec FFmpeg : {error}"))?;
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
    let mut command = Command::new(ffmpeg);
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
    hide_console(&mut command);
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
fn run_hidden_command<const N: usize>(
    executable: &std::path::Path,
    args: [&str; N],
) -> std::io::Result<std::process::Output> {
    let mut command = Command::new(executable);
    command
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    hide_console(&mut command);
    command.output()
}

fn read_child_stderr(child: &mut Child) -> String {
    let Some(mut stderr) = child.stderr.take() else {
        return String::new();
    };
    let mut output = String::new();
    let _ = stderr.read_to_string(&mut output);
    output.lines().last().unwrap_or_default().trim().to_owned()
}

fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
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
    fn snap_mode_toggles_on_and_off_for_the_workspace_session() {
        let mut state = TimelineToolsState::default();
        assert!(!state.snap_enabled());
        assert!(state.toggle_snap());
        assert!(state.snap_enabled());
        assert!(!state.toggle_snap());
        assert!(!state.snap_enabled());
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
