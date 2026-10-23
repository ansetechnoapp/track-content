use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use eframe::egui;
use serde_json::{Value, json};

use super::Workspace;
use crate::editing_studio::{Composition, PlayerEvent, RenderUploadHandle, Version};

pub struct CompositionRenderState {
    pub status: Option<CompositionRenderStatus>,
    receiver: Option<Receiver<RenderWorkerEvent>>,
    command_sender: Option<Sender<Value>>,
    upload: Option<RenderUploadHandle>,
    manifest_path: Option<PathBuf>,
    raw_path: Option<PathBuf>,
    output_path: Option<PathBuf>,
    report_path: Option<PathBuf>,
    composition: Option<Composition>,
    cancelled: Option<Arc<AtomicBool>>,
    player_start_pending: bool,
    player_start_retry_at: Option<Instant>,
}

#[derive(Clone, Debug, Default)]
pub struct CompositionRenderStatus {
    pub run_id: String,
    pub running: bool,
    pub progress: f32,
    pub message: String,
    pub error: Option<String>,
    pub completed_version: Option<Version>,
    cancel_requested: bool,
}

enum RenderWorkerEvent {
    Ready,
    Progress(String),
    Finished(Result<Version, String>),
}

impl Default for CompositionRenderState {
    fn default() -> Self {
        Self {
            status: None,
            receiver: None,
            command_sender: None,
            upload: None,
            manifest_path: None,
            raw_path: None,
            output_path: None,
            report_path: None,
            composition: None,
            cancelled: None,
            player_start_pending: false,
            player_start_retry_at: None,
        }
    }
}

impl CompositionRenderState {
    pub fn running(&self) -> bool {
        self.status.as_ref().is_some_and(|status| status.running)
    }

    pub fn set_start_error(&mut self, error: String) {
        self.status = Some(CompositionRenderStatus {
            message: "Le rendu n’a pas démarré.".into(),
            error: Some(error),
            ..CompositionRenderStatus::default()
        });
    }

    pub fn start(&mut self, workspace: &mut Workspace) -> Result<(), String> {
        if self.running() {
            return Err("Un rendu est déjà en cours dans ce Studio.".into());
        }
        let composition = workspace
            .composition
            .active
            .clone()
            .ok_or("Crée ou sélectionne un montage avant de le rendre.")?;
        if composition.project_id != workspace.project_id || workspace.project_id.is_empty() {
            return Err("Le montage actif n’appartient pas au projet actuellement ouvert.".into());
        }
        if composition.revision == 0 || workspace.composition.dirty || workspace.composition.saving
        {
            return Err(
                "Enregistre le montage et attends la confirmation avant de lancer le rendu.".into(),
            );
        }
        if workspace.composition.loading {
            return Err("Attends la fin du chargement du montage avant de le rendre.".into());
        }
        if workspace.composition.media_import_pending() {
            return Err("Attends la fin de l’import du média avant de rendre le montage.".into());
        }
        composition.validate()?;
        validate_render_limits(&composition)?;
        if composition.video_clips.is_empty() && composition.text_clips.is_empty() {
            return Err("Ajoute une vidéo ou un titre avant de lancer le rendu.".into());
        }

        let run_id = uuid::Uuid::new_v4().to_string();
        let desktop = crate::desktop_data::root()?;
        let render_root = desktop.join("editing-studio");
        let composition_root = render_root
            .join(safe_component(&composition.project_id)?)
            .join("compositions")
            .join(safe_component(&composition.composition_id)?);
        let export_dir = composition_root.join("exports");
        std::fs::create_dir_all(&export_dir)
            .map_err(|error| format!("Impossible de préparer le dossier des rendus : {error}"))?;
        std::fs::create_dir_all(&composition_root)
            .map_err(|error| format!("Impossible de préparer le dossier du montage : {error}"))?;

        let stem = safe_file_stem(&composition.name);
        let suffix = &run_id[..8];
        let manifest_path = export_dir.join(format!(".{run_id}.manifest.json"));
        let raw_path = export_dir.join(format!(".{run_id}.h264"));
        let output_path = export_dir.join(format!("{stem}-{suffix}.mp4"));
        let report_path = export_dir.join(format!("{stem}-{suffix}.render.json"));
        let manifest = serde_json::to_vec(&composition)
            .map_err(|error| format!("Impossible de préparer le manifeste du rendu : {error}"))?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&manifest_path)
            .and_then(|mut file| file.write_all(&manifest))
            .map_err(|error| {
                format!("Impossible d’enregistrer le manifeste temporaire du rendu : {error}")
            })?;

        #[cfg(not(windows))]
        {
            let _ = std::fs::remove_file(&manifest_path);
            return Err("Le rendu WebGL 2/WebCodecs du lecteur intégré est disponible dans l’application Desktop Windows.".into());
        }

        #[cfg(windows)]
        {
            let upload = match workspace.player.begin_render_upload(&raw_path) {
                Ok(upload) => upload,
                Err(error) => {
                    let _ = std::fs::remove_file(&manifest_path);
                    return Err(error);
                }
            };
            let executable = match std::env::current_exe() {
                Ok(path) => path,
                Err(error) => {
                    workspace.player.remove_render_upload(&upload, true);
                    let _ = std::fs::remove_file(&manifest_path);
                    return Err(format!(
                        "Impossible de localiser l’application Desktop : {error}"
                    ));
                }
            };
            let root = match crate::script_bridge::distribution_root(&executable) {
                Ok(root) => root,
                Err(error) => {
                    workspace.player.remove_render_upload(&upload, true);
                    let _ = std::fs::remove_file(&manifest_path);
                    return Err(error);
                }
            };
            let runner = root.join("tools/studio-composition-render.mjs");
            if !runner.is_file() {
                workspace.player.remove_render_upload(&upload, true);
                let _ = std::fs::remove_file(&manifest_path);
                return Err(format!(
                    "Le moteur de rendu du Studio est absent : {}.",
                    runner.display()
                ));
            }
            let node = root.join("runtime/node.exe");
            let node = if node.is_file() {
                node
            } else if cfg!(debug_assertions) {
                PathBuf::from("node")
            } else {
                workspace.player.remove_render_upload(&upload, true);
                let _ = std::fs::remove_file(&manifest_path);
                return Err("Le runtime Node.js embarqué du Studio est absent du paquet.".into());
            };
            let (event_sender, receiver) = mpsc::channel();
            let (command_sender, command_receiver) = mpsc::channel();
            let cancelled = Arc::new(AtomicBool::new(false));
            let worker_cancelled = Arc::clone(&cancelled);
            let worker_upload = upload.clone();
            let worker_desktop = desktop.clone();
            let worker_root = root.clone();
            let worker_runner = runner.clone();
            let worker_node = node.clone();
            let worker_manifest = manifest_path.clone();
            let worker_raw = raw_path.clone();
            let worker_output = output_path.clone();
            let worker_report = report_path.clone();
            let worker_project = composition.project_id.clone();
            let worker_name = composition.name.clone();
            let worker_run_id = run_id.clone();
            let worker_executable = executable.clone();
            let spawn_result = thread::Builder::new()
                .name("studio-composition-render".into())
                .spawn(move || {
                    supervise_render(
                        worker_node,
                        worker_runner,
                        worker_root,
                        worker_desktop,
                        worker_executable,
                        worker_manifest,
                        worker_raw,
                        worker_output,
                        worker_report,
                        worker_run_id,
                        worker_project,
                        worker_name,
                        worker_upload,
                        worker_cancelled,
                        command_receiver,
                        event_sender,
                    );
                });
            if let Err(error) = spawn_result {
                workspace.player.remove_render_upload(&upload, true);
                let _ = std::fs::remove_file(&manifest_path);
                return Err(format!("Impossible de lancer le moteur de rendu : {error}"));
            }
            self.status = Some(CompositionRenderStatus {
                run_id,
                running: true,
                progress: 0.0,
                message: "Préparation du rendu et réservation des ressources…".into(),
                error: None,
                completed_version: None,
                cancel_requested: false,
            });
            self.receiver = Some(receiver);
            self.command_sender = Some(command_sender);
            self.upload = Some(upload);
            self.manifest_path = Some(manifest_path);
            self.raw_path = Some(raw_path);
            self.output_path = Some(output_path);
            self.report_path = Some(report_path);
            self.composition = Some(composition);
            self.cancelled = Some(cancelled);
            self.player_start_pending = false;
            self.player_start_retry_at = None;
            Ok(())
        }
    }

    pub fn cancel(&mut self, player: &mut crate::editing_studio::Player) {
        let Some(status) = self.status.as_mut().filter(|status| status.running) else {
            return;
        };
        if status.cancel_requested {
            return;
        }
        status.cancel_requested = true;
        status.message = "Annulation du rendu…".into();
        self.player_start_pending = false;
        self.player_start_retry_at = None;
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
        #[cfg(windows)]
        player.cancel_composition_render(&status.run_id);
        if let Some(sender) = &self.command_sender {
            let _ = sender.send(json!({"type":"cancel"}));
        }
    }

    pub fn handle_player_event(
        &mut self,
        player: &mut crate::editing_studio::Player,
        event: &PlayerEvent,
    ) {
        let Some(active_run_id) = self
            .status
            .as_ref()
            .filter(|status| status.running)
            .map(|status| status.run_id.clone())
        else {
            return;
        };
        match event {
            PlayerEvent::RenderProgress {
                run_id,
                frame,
                frames,
                ..
            } if run_id == &active_run_id && *frames > 0 => {
                if let Some(status) = self.status.as_mut() {
                    status.progress = (*frame as f32 / *frames as f32).clamp(0.0, 0.96);
                    status.message = format!("Encodage de l’image {frame} sur {frames}…");
                }
            }
            PlayerEvent::RenderComplete {
                run_id,
                frame_count,
                width,
                height,
                fps_num,
                fps_den,
                pixi_version,
                backend,
                encoder,
                hardware_acceleration_requested,
                hardware_acceleration_selected,
                ..
            } if run_id == &active_run_id => {
                let snapshot = self.upload.as_ref().map(RenderUploadHandle::snapshot);
                let error = snapshot
                    .and_then(|snapshot| {
                        if snapshot.completed && snapshot.bytes > 0 && snapshot.error.is_none() {
                            None
                        } else {
                            Some(snapshot.error.unwrap_or_else(|| {
                                "Le lecteur n’a pas confirmé le flux vidéo complet.".into()
                            }))
                        }
                    })
                    .or_else(|| Some("Le flux vidéo temporaire du rendu a disparu.".into()));
                if let Some(error) = error {
                    self.abort_with_error(player, error);
                    return;
                }
                if let Some(status) = self.status.as_mut() {
                    status.progress = 0.97;
                    status.message =
                        "Assemblage de la vidéo, mixage audio et vérification complète…".into();
                }
                let receipt = json!({
                    "type": "rendered",
                    "runId": run_id,
                    "renderer": {
                        "frameCount": frame_count,
                        "width": width,
                        "height": height,
                        "fpsNum": fps_num,
                        "fpsDen": fps_den,
                        "pixiVersion": pixi_version,
                        "backend": backend,
                        "encoder": encoder,
                        "hardwareAccelerationRequested": hardware_acceleration_requested,
                        "hardwareAccelerationSelected": hardware_acceleration_selected
                    }
                });
                if self
                    .command_sender
                    .as_ref()
                    .is_none_or(|sender| sender.send(receipt).is_err())
                {
                    self.abort_with_error(player, "Le superviseur du rendu ne répond plus.".into());
                }
            }
            PlayerEvent::RenderError {
                run_id, message, ..
            } if run_id == &active_run_id => {
                let is_cancelled = self
                    .status
                    .as_ref()
                    .is_some_and(|status| status.cancel_requested);
                if !is_cancelled {
                    self.abort_with_error(player, message.clone());
                }
            }
            _ => {}
        }
    }

    fn abort_with_error(&mut self, player: &mut crate::editing_studio::Player, error: String) {
        let Some(status) = self.status.as_mut().filter(|status| status.running) else {
            return;
        };
        status.error = Some(error);
        status.message = "Le rendu s’interrompt après une erreur…".into();
        self.player_start_pending = false;
        self.player_start_retry_at = None;
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
        #[cfg(windows)]
        player.cancel_composition_render(&status.run_id);
        if let Some(sender) = &self.command_sender {
            let _ = sender.send(json!({"type":"cancel"}));
        }
    }

    pub fn poll(&mut self, workspace: &mut Workspace, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.player_start_pending
            && self
                .player_start_retry_at
                .is_none_or(|deadline| Instant::now() >= deadline)
        {
            self.try_start_player(workspace, ctx);
        }
        if self.receiver.is_none() {
            return;
        }
        loop {
            let next = self.receiver.as_ref().map(Receiver::try_recv);
            match next {
                Some(Ok(RenderWorkerEvent::Ready)) => {
                    #[cfg(windows)]
                    {
                        self.player_start_pending = true;
                        self.player_start_retry_at = None;
                        self.try_start_player(workspace, ctx);
                    }
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Progress(message))) => {
                    if let Some(status) = self.status.as_mut() {
                        status.message = message;
                        status.progress = status.progress.max(0.97);
                    }
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Finished(result))) => {
                    self.receiver = None;
                    self.command_sender = None;
                    self.cancelled = None;
                    if let Some(upload) = self.upload.take() {
                        match &result {
                            Ok(_) => workspace.player.remove_render_upload(&upload, false),
                            Err(_) => workspace.player.remove_render_upload(&upload, true),
                        }
                    }
                    if let Some(path) = self.manifest_path.take() {
                        let _ = std::fs::remove_file(path);
                    }
                    if let Err(error) = &result {
                        if let Some(path) = self.raw_path.take() {
                            let _ = std::fs::remove_file(path);
                        }
                        if let Some(path) = self.output_path.as_ref() {
                            let _ = std::fs::remove_file(path);
                        }
                        if let Some(path) = self.report_path.as_ref() {
                            let _ = std::fs::remove_file(path);
                        }
                        if let Some(status) = self.status.as_mut() {
                            status.running = false;
                            if status.cancel_requested {
                                status.message = "Rendu annulé.".into();
                                status.error = None;
                            } else {
                                status.message = "Le rendu a échoué.".into();
                                status.error.get_or_insert_with(|| error.clone());
                            }
                        }
                    } else if let Ok(version) = result {
                        if let Some(status) = self.status.as_mut() {
                            status.running = false;
                            status.progress = 1.0;
                            status.message =
                                "Rendu vérifié et ajouté à la bibliothèque Rendus.".into();
                            status.error = None;
                            status.completed_version = Some(version.clone());
                        }
                        workspace.notice = Some(
                            "Le rendu a été vérifié et ajouté à la bibliothèque Rendus.".into(),
                        );
                        workspace.refresh(true);
                    }
                    self.output_path = None;
                    self.report_path = None;
                    self.raw_path = None;
                    self.composition = None;
                    self.player_start_pending = false;
                    self.player_start_retry_at = None;
                    ctx.request_repaint();
                    return;
                }
                Some(Err(TryRecvError::Disconnected)) | None => {
                    self.receiver = None;
                    if let Some(status) = self.status.as_mut().filter(|status| status.running) {
                        status.running = false;
                        status.message = "Le superviseur du rendu s’est interrompu.".into();
                        status.error = Some("Le superviseur du rendu s’est interrompu.".into());
                    }
                    ctx.request_repaint();
                    return;
                }
                Some(Err(TryRecvError::Empty)) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
            }
        }
    }

    #[cfg(windows)]
    fn try_start_player(&mut self, workspace: &mut Workspace, ctx: &egui::Context) {
        if !self.running()
            || self
                .status
                .as_ref()
                .is_some_and(|status| status.cancel_requested)
        {
            self.player_start_pending = false;
            return;
        }
        let (Some(composition), Some(upload), Some(status)) = (
            self.composition.as_ref(),
            self.upload.as_ref(),
            self.status.as_ref(),
        ) else {
            return;
        };
        match workspace
            .player
            .start_composition_render(composition, upload.url(), &status.run_id)
        {
            Ok(()) => {
                self.player_start_pending = false;
                self.player_start_retry_at = None;
                if let Some(status) = self.status.as_mut() {
                    status.message = "Le lecteur prépare les images WebGL 2…".into();
                }
            }
            Err(error)
                if error.contains("encore en préparation") || error.contains("n’est pas prêt") =>
            {
                self.player_start_retry_at = Some(Instant::now() + Duration::from_millis(250));
                if let Some(status) = self.status.as_mut() {
                    status.message = error;
                }
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            Err(error) => self.abort_with_error(&mut workspace.player, error),
        }
    }
}

impl Workspace {
    pub fn start_composition_render(&mut self) -> Result<(), String> {
        let mut state = std::mem::take(&mut self.composition_render);
        let result = state.start(self);
        if let Err(error) = &result {
            state.set_start_error(error.clone());
        }
        self.composition_render = state;
        result
    }

    pub fn cancel_composition_render(&mut self) {
        self.composition_render.cancel(&mut self.player);
    }

    pub(super) fn poll_composition_render(&mut self, ctx: &egui::Context) {
        let mut state = std::mem::take(&mut self.composition_render);
        state.poll(self, ctx);
        self.composition_render = state;
    }

    pub(super) fn handle_composition_render_player_event(&mut self, event: &PlayerEvent) {
        let mut state = std::mem::take(&mut self.composition_render);
        state.handle_player_event(&mut self.player, event);
        self.composition_render = state;
    }
}

struct WorkerPaths {
    manifest: PathBuf,
    raw: PathBuf,
    output: PathBuf,
    report: PathBuf,
}

#[allow(clippy::too_many_arguments)]
fn supervise_render(
    node: PathBuf,
    runner: PathBuf,
    root: PathBuf,
    desktop: PathBuf,
    executable: PathBuf,
    manifest: PathBuf,
    raw: PathBuf,
    output: PathBuf,
    report: PathBuf,
    run_id: String,
    project_id: String,
    name: String,
    upload: RenderUploadHandle,
    cancelled: Arc<AtomicBool>,
    commands: Receiver<Value>,
    events: Sender<RenderWorkerEvent>,
) {
    let paths = WorkerPaths {
        manifest,
        raw,
        output,
        report,
    };
    let result = supervise_render_process(
        &node,
        &runner,
        &root,
        &desktop,
        &executable,
        &paths,
        &run_id,
        &project_id,
        &name,
        &upload,
        &cancelled,
        commands,
        &events,
    );
    if let Err(error) = &result {
        let _ = std::fs::remove_file(&paths.raw);
        let _ = std::fs::remove_file(&paths.output);
        let _ = std::fs::remove_file(&paths.report);
        let _ = std::fs::remove_file(&paths.manifest);
        let _ = error;
    }
    let _ = events.send(RenderWorkerEvent::Finished(result));
}

#[allow(clippy::too_many_arguments)]
fn supervise_render_process(
    node: &Path,
    runner: &Path,
    root: &Path,
    desktop: &Path,
    executable: &Path,
    paths: &WorkerPaths,
    run_id: &str,
    project_id: &str,
    name: &str,
    _upload: &RenderUploadHandle,
    cancelled: &AtomicBool,
    commands: Receiver<Value>,
    events: &Sender<RenderWorkerEvent>,
) -> Result<Version, String> {
    let mut command = Command::new(node);
    command
        .arg(runner)
        .args([
            "--manifest",
            paths
                .manifest
                .to_str()
                .ok_or("Le chemin du manifeste n’est pas encodable.")?,
        ])
        .args([
            "--raw",
            paths
                .raw
                .to_str()
                .ok_or("Le chemin du flux H.264 n’est pas encodable.")?,
        ])
        .args([
            "--output",
            paths
                .output
                .to_str()
                .ok_or("Le chemin du MP4 n’est pas encodable.")?,
        ])
        .args([
            "--report",
            paths
                .report
                .to_str()
                .ok_or("Le chemin du reçu n’est pas encodable.")?,
        ])
        .args(["--run-id", run_id])
        .current_dir(root)
        .env("TRACK_CONTENT_DESKTOP_DATA_DIR", desktop)
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", root.join("runtime"))
        .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if root.join("runtime/node.exe").is_file() {
        let path = crate::script_bridge::runtime_search_path(root, std::env::var_os("PATH"))?;
        command.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|error| {
        format!("Impossible de démarrer le superviseur Node.js du rendu : {error}")
    })?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or("L’entrée du superviseur du rendu est inaccessible.")?;
    let stdout = child
        .stdout
        .take()
        .ok_or("La sortie du superviseur du rendu est inaccessible.")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Les diagnostics du superviseur du rendu sont inaccessibles.")?;
    let (line_sender, line_receiver) = mpsc::channel::<String>();
    let stdout_thread = match thread::Builder::new()
        .name("studio-render-supervisor-output".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if line_sender.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }) {
        Ok(thread) => thread,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Impossible de lire les événements du rendu : {error}"
            ));
        }
    };
    let stderr_thread = match thread::Builder::new()
        .name("studio-render-supervisor-diagnostics".into())
        .spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut buffer = [0u8; 4096];
            let mut tail = Vec::with_capacity(64 * 1024);
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        tail.extend_from_slice(&buffer[..read]);
                        if tail.len() > 64 * 1024 {
                            let excess = tail.len() - 64 * 1024;
                            tail.drain(..excess);
                        }
                    }
                }
            }
            String::from_utf8_lossy(&tail).trim().to_owned()
        }) {
        Ok(thread) => thread,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_thread.join();
            return Err(format!(
                "Impossible de lire les diagnostics du rendu : {error}"
            ));
        }
    };

    let mut ready_seen = false;
    let mut complete_seen = false;
    let mut runner_error = None;
    let mut command_disconnected = false;
    let mut cancel_sent = false;
    let child_status = loop {
        if cancelled.load(Ordering::Acquire) && !cancel_sent {
            let _ = writeln!(stdin, "{{\"type\":\"cancel\"}}");
            let _ = stdin.flush();
            cancel_sent = true;
        } else if !command_disconnected {
            loop {
                match commands.try_recv() {
                    Ok(value) => {
                        if value.get("type").and_then(Value::as_str) == Some("cancel") {
                            cancelled.store(true, Ordering::Release);
                            cancel_sent = true;
                        }
                        if serde_json::to_writer(&mut stdin, &value).is_err()
                            || stdin.write_all(b"\n").is_err()
                        {
                            runner_error.get_or_insert_with(|| {
                                "Le superviseur du rendu a fermé son entrée.".to_owned()
                            });
                            break;
                        }
                        let _ = stdin.flush();
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        command_disconnected = true;
                        let _ = writeln!(stdin, "{{\"type\":\"cancel\"}}");
                        let _ = stdin.flush();
                        break;
                    }
                }
            }
        }
        while let Ok(line) = line_receiver.try_recv() {
            match serde_json::from_str::<Value>(&line) {
                Ok(message) => {
                    let kind = message
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let message_run_id = message.get("runId").and_then(Value::as_str);
                    if message_run_id.is_some_and(|value| value != run_id) {
                        runner_error =
                            Some("Le superviseur a renvoyé un autre identifiant de rendu.".into());
                        continue;
                    }
                    match kind {
                        "ready" => {
                            ready_seen = true;
                            let _ = events.send(RenderWorkerEvent::Ready);
                        }
                        "progress" | "resource" | "waiting" => {
                            if let Some(message) = message
                                .get("progress")
                                .or_else(|| message.get("message"))
                                .and_then(Value::as_str)
                            {
                                let _ =
                                    events.send(RenderWorkerEvent::Progress(message.to_owned()));
                            }
                        }
                        "complete" => {
                            complete_seen = message
                                .get("output")
                                .and_then(Value::as_str)
                                .is_some_and(|path| PathBuf::from(path) == paths.output);
                            if !complete_seen {
                                runner_error = Some(
                                    "Le superviseur a confirmé un chemin MP4 inattendu.".into(),
                                );
                            }
                        }
                        "error" => {
                            runner_error = Some(
                                message
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Le rendu a échoué.")
                                    .to_owned(),
                            );
                        }
                        _ => {}
                    }
                }
                Err(_) => {
                    runner_error =
                        Some("Le superviseur du rendu a envoyé un événement illisible.".into())
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                break status;
            }
            Ok(None) => thread::sleep(Duration::from_millis(60)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "Impossible de suivre le superviseur du rendu : {error}"
                ));
            }
        }
    };
    drop(stdin);
    let _ = stdout_thread.join();
    let stderr_tail = stderr_thread.join().unwrap_or_default();
    while let Ok(line) = line_receiver.try_recv() {
        if let Ok(message) = serde_json::from_str::<Value>(&line) {
            if message.get("type").and_then(Value::as_str) == Some("complete")
                && message
                    .get("output")
                    .and_then(Value::as_str)
                    .is_some_and(|path| PathBuf::from(path) == paths.output)
            {
                complete_seen = true;
            }
            if message.get("type").and_then(Value::as_str) == Some("error") {
                runner_error = message
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or(runner_error);
            }
        }
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    if !child_status.success() {
        return Err(runner_error.unwrap_or_else(|| {
            if stderr_tail.is_empty() {
                "Le superviseur du rendu s’est terminé en erreur.".into()
            } else {
                format!(
                    "Le superviseur du rendu : {}",
                    stderr_tail
                        .chars()
                        .rev()
                        .take(1200)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>()
                )
            }
        }));
    }
    if !ready_seen || !complete_seen {
        return Err(runner_error
            .unwrap_or_else(|| "Le superviseur n’a pas terminé la vérification du MP4.".into()));
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    super::super::import_request(
        project_id.to_owned(),
        None,
        Some(name.to_owned()),
        None,
        paths.output.clone(),
    )
}

fn safe_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

fn validate_render_limits(composition: &Composition) -> Result<(), String> {
    let width = composition.width;
    let height = composition.height;
    if width < 360
        || height < 360
        || width > 3840
        || height > 3840
        || width % 2 != 0
        || height % 2 != 0
    {
        return Err(
            "La résolution du rendu doit être paire et comprise entre 360 et 3840 px.".into(),
        );
    }

    let fps_num = composition.fps_num;
    let fps_den = composition.fps_den;
    let fps = f64::from(fps_num) / f64::from(fps_den);
    if fps_num == 0 || fps_den == 0 || !fps.is_finite() || fps < 1.0 || fps > 60.0 {
        return Err(
            "La cadence du rendu doit être comprise entre 1 et 60 images par seconde.".into(),
        );
    }

    let duration_us = composition.duration_us().max(0) as u128;
    let denominator = 1_000_000_u128 * u128::from(fps_den);
    let numerator = duration_us * u128::from(fps_num);
    let frame_count = numerator.div_ceil(denominator);
    let duration_seconds = frame_count as f64 * f64::from(fps_den) / f64::from(fps_num);
    if frame_count == 0 || frame_count > 36_000 || duration_seconds > 600.0 {
        return Err("La durée du rendu doit être comprise entre une image et 10 minutes.".into());
    }

    let estimated_video_bytes =
        f64::from(width) * f64::from(height) * fps * 0.085 * duration_seconds / 8.0 * 1.25;
    if !estimated_video_bytes.is_finite() || estimated_video_bytes > 0.8 * 1024_f64.powi(3) {
        return Err("Le flux H.264 estimé dépasserait la limite temporaire de 1 Gio. Réduis la résolution ou la durée du montage.".into());
    }

    let mut video_clips = composition.video_clips.iter().collect::<Vec<_>>();
    video_clips.sort_by_key(|clip| (clip.start_us, clip.duration_us));
    for pair in video_clips.windows(2) {
        if pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us) {
            return Err(
                "Les clips vidéo se chevauchent sur la même piste; sépare-les avant le rendu."
                    .into(),
            );
        }
    }
    Ok(())
}

fn safe_file_stem(value: &str) -> String {
    let stem = value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(64)
        .collect::<String>();
    if stem.is_empty() {
        "montage".into()
    } else {
        stem
    }
}
