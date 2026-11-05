//! Input is scoped to this egui window. Embedded browser documents use CDP.
use super::{TrackContentApp, egui};
use crate::agent_runtime::{
    Session, SnapshotControl, SnapshotSaveWorker, SnapshotWorkerOutcome, SnapshotWorkerResult,
    Workspace,
    contract::{InputEvent, Request},
};
use serde_json::json;
use std::time::Duration;

impl TrackContentApp {
    pub(super) fn queue_agent_input(
        &mut self,
        request: &Request,
        expected: &str,
        event: &InputEvent,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if expected != self.agent_destination() {
            return Err("La destination native a changé; entrée refusée.".into());
        }
        if self.workspaces.panel.agents.pending_input.is_some() {
            return Err("Une entrée native est déjà en cours.".into());
        }
        let rect = ctx.content_rect();
        let check_point = |x: f32, y: f32| {
            if rect.contains(egui::pos2(x, y)) {
                Ok(egui::pos2(x, y))
            } else {
                Err("Coordonnées hors de cette fenêtre native.".to_owned())
            }
        };
        let plain = egui::Modifiers::default();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: plain,
        };
        let mut frames = std::collections::VecDeque::new();
        match event {
            InputEvent::Click { x, y } => {
                let pos = check_point(*x, *y)?;
                frames.push_back(vec![egui::Event::PointerMoved(pos), button(pos, true)]);
                frames.push_back(vec![button(pos, false)]);
            }
            InputEvent::Pointer { x, y, phase } => {
                let pos = check_point(*x, *y)?;
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if phase != "move" {
                    events.push(button(pos, phase == "down"));
                }
                frames.push_back(events);
            }
            InputEvent::Text { text } => frames.push_back(vec![egui::Event::Text(text.clone())]),
            InputEvent::Key { key, modifiers } => {
                let key = egui::Key::from_name(key).ok_or("Touche egui inconnue.")?;
                let modifiers = egui::Modifiers {
                    ctrl: modifiers.ctrl,
                    shift: modifiers.shift,
                    alt: modifiers.alt,
                    command: modifiers.ctrl,
                    mac_cmd: false,
                };
                for pressed in [true, false] {
                    frames.push_back(vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    }]);
                }
            }
            InputEvent::Scroll {
                x,
                y,
                delta_x,
                delta_y,
            } => {
                let pos = check_point(*x, *y)?;
                frames.push_back(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(*delta_x, *delta_y),
                        modifiers: plain,
                    },
                ]);
            }
        }
        let agents = &mut self.workspaces.panel.agents;
        agents.input_frames = frames;
        agents.input_started = false;
        agents.pending_input = Some((request.clone(), u64::MAX));
        ctx.request_repaint();
        Ok(())
    }

    pub(super) fn inject_agent_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let destination = self.agent_destination();
        deliver_input_frame(&mut self.workspaces.panel.agents, &destination, ctx, raw);
    }

    pub(super) fn finish_agent_input(&mut self, session: &mut Session) -> Result<(), String> {
        let agents = &mut self.workspaces.panel.agents;
        let ready = agents
            .pending_input
            .as_ref()
            .is_some_and(|(_, frame)| *frame < agents.frame_serial);
        if !ready {
            return Ok(());
        }
        let (request, _) = agents.pending_input.take().expect("checked pending input");
        let result =
            Ok(json!({"disposition":"delivered_to_native_ui","state":self.agent_window_state()}));
        if let Err(error) = session.store.complete(&request, result.clone()) {
            self.workspaces.panel.agents.pending_completion = Some((request, result));
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn receive_agent_snapshot(&mut self, ctx: &egui::Context) {
        receive_snapshot(self, ctx);
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn agent_input_active(&self) -> bool {
        self.workspaces.panel.agents.injected_this_frame
    }
}

fn deliver_input_frame(
    agents: &mut crate::agent_runtime::Workspace,
    destination: &str,
    ctx: &egui::Context,
    raw: &mut egui::RawInput,
) {
    agents.frame_serial = agents.frame_serial.saturating_add(1);
    agents.injected_this_frame = false;
    if !agents.input_started
        && let Some((request, _)) = &agents.pending_input
    {
        if let crate::agent_runtime::contract::Command::Input {
            expected_destination,
            ..
        } = &request.command
        {
            if expected_destination != destination {
                let (request, _) = agents.pending_input.take().expect("checked pending input");
                agents.input_frames.clear();
                agents.pending_completion = Some((
                    request,
                    Err("La destination a changé avant l’entrée native.".into()),
                ));
                return;
            }
        }
    }
    if let Some(events) = agents.input_frames.pop_front() {
        agents.input_started = true;
        agents.injected_this_frame = true;
        if let Some(modifiers) = events.iter().rev().find_map(|event| match event {
            egui::Event::Key { modifiers, .. } => Some(*modifiers),
            _ => None,
        }) {
            raw.modifiers = modifiers;
        }
        raw.events.extend(events);
        if agents.input_frames.is_empty() {
            if let Some((_, applied_frame)) = &mut agents.pending_input {
                *applied_frame = agents.frame_serial;
            }
        }
        ctx.request_repaint();
    }
}

fn receive_snapshot(app: &mut TrackContentApp, ctx: &egui::Context) {
    let worker_result = app
        .workspaces
        .panel
        .agents
        .snapshot_worker
        .as_ref()
        .map(|worker| worker.receiver.try_recv());
    match worker_result {
        Some(Ok(result)) => {
            let agents = &mut app.workspaces.panel.agents;
            if agents
                .snapshot_worker
                .as_ref()
                .is_some_and(|worker| worker.timed_out)
            {
                finish_timed_out_snapshot(agents, Ok(result));
            } else if agents
                .pending_snapshot
                .as_ref()
                .is_some_and(|(request, _)| request.request_id == result.request_id)
                && matches!(&result.outcome, SnapshotWorkerOutcome::Cancelled { .. })
            {
                finish_snapshot(agents, Err(snapshot_timeout_error(&result.outcome)));
            } else {
                finish_snapshot(agents, Ok(result));
            }
            ctx.request_repaint();
            return;
        }
        Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
            let agents = &mut app.workspaces.panel.agents;
            if agents
                .snapshot_worker
                .as_ref()
                .is_some_and(|worker| worker.timed_out)
            {
                finish_timed_out_snapshot(
                    agents,
                    Err(
                        "Le worker s’est arrêté avant de confirmer le nettoyage après timeout."
                            .into(),
                    ),
                );
            } else {
                finish_snapshot(
                    agents,
                    Err("Le worker de capture s’est arrêté sans renvoyer de résultat.".into()),
                );
            }
            ctx.request_repaint();
            return;
        }
        Some(Err(std::sync::mpsc::TryRecvError::Empty)) => {
            let agents = &mut app.workspaces.panel.agents;
            if agents
                .snapshot_worker
                .as_ref()
                .is_some_and(|worker| worker.timed_out)
            {
                ctx.request_repaint_after(Duration::from_millis(50));
            } else if snapshot_deadline_passed(agents) {
                let may_cancel = agents
                    .snapshot_worker
                    .as_ref()
                    .is_none_or(|worker| worker.control.expire());
                if may_cancel {
                    mark_snapshot_timed_out(agents);
                    ctx.request_repaint();
                } else {
                    // The brief gate lock is busy or publication already
                    // completed before the deadline; retry without blocking UI.
                    ctx.request_repaint_after(Duration::from_millis(50));
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            return;
        }
        None => {}
    }

    if app.workspaces.panel.agents.pending_snapshot.is_some() {
        app.workspaces.panel.agents.snapshot_warning = None;
    }
    let Some((request, deadline)) = &app.workspaces.panel.agents.pending_snapshot else {
        return;
    };
    let request_id = request.request_id.clone();
    let screenshot = ctx.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::Screenshot {
                image, user_data, ..
            } if user_data
                .data
                .as_ref()
                .and_then(|data| data.downcast_ref::<String>())
                == Some(&request_id) =>
            {
                Some(image.clone())
            }
            _ => None,
        })
    });
    let Some(image) = screenshot else {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if !remaining.is_zero() {
            ctx.request_repaint_after(remaining.min(Duration::from_millis(50)));
            return;
        }
        let agents = &mut app.workspaces.panel.agents;
        finish_snapshot(
            agents,
            Err("Aucune capture native reçue dans le délai.".into()),
        );
        ctx.request_repaint();
        return;
    };

    let window_state = app.agent_window_state();
    let deadline = *deadline;
    let control = std::sync::Arc::new(SnapshotControl::new());
    let worker_control = control.clone();
    let (sender, receiver) = std::sync::mpsc::channel::<SnapshotWorkerResult>();
    let worker_request_id = request_id.clone();
    let spawn_result = std::thread::Builder::new()
        .name("agent-snapshot-save".to_owned())
        .spawn(move || {
            let outcome = catch_snapshot_worker_panic(&worker_control, || {
                save_snapshot(
                    &worker_request_id,
                    image,
                    &worker_control,
                    deadline,
                    window_state,
                )
            });
            let _ = sender.send(SnapshotWorkerResult {
                request_id: worker_request_id,
                outcome,
            });
        });
    match spawn_result {
        Ok(_) => {
            app.workspaces.panel.agents.snapshot_worker = Some(SnapshotSaveWorker {
                request_id: request_id.clone(),
                receiver,
                control,
                timed_out: false,
            });
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        Err(error) => {
            let agents = &mut app.workspaces.panel.agents;
            finish_snapshot(
                agents,
                Err(format!(
                    "Impossible de démarrer l’enregistrement de la capture : {error}"
                )),
            );
            ctx.request_repaint();
        }
    }
}

fn finish_snapshot(agents: &mut Workspace, worker_result: Result<SnapshotWorkerResult, String>) {
    agents.snapshot_worker = None;
    let Some((request, _)) = agents.pending_snapshot.take() else {
        return;
    };
    let result = match worker_result {
        Ok(worker_result) if request.request_id == worker_result.request_id => {
            match worker_result.outcome {
                SnapshotWorkerOutcome::Saved(value) => Ok(value),
                SnapshotWorkerOutcome::Failed(error) => Err(error),
                SnapshotWorkerOutcome::Cancelled { cleanup_error } => {
                    Err(snapshot_timeout_error_with_cleanup(cleanup_error))
                }
            }
        }
        Ok(_) => Err("La réponse de capture ne correspond plus à la requête en attente.".into()),
        Err(error) => Err(error),
    };
    agents.pending_completion = Some((request, result));
}

fn snapshot_deadline_passed(agents: &Workspace) -> bool {
    agents
        .pending_snapshot
        .as_ref()
        .is_some_and(|(_, deadline)| std::time::Instant::now() >= *deadline)
}

fn mark_snapshot_timed_out(agents: &mut Workspace) {
    if agents
        .snapshot_worker
        .as_ref()
        .is_some_and(|worker| worker.timed_out)
    {
        return;
    }
    debug_assert!(agents.pending_completion.is_none());
    if agents.pending_completion.is_some() {
        return;
    }
    let Some((request, _)) = agents.pending_snapshot.take() else {
        return;
    };
    agents.pending_completion = Some((request, Err(SNAPSHOT_TIMEOUT_MESSAGE.into())));
    if let Some(worker) = &mut agents.snapshot_worker {
        worker.timed_out = true;
    }
}

fn finish_timed_out_snapshot(
    agents: &mut Workspace,
    worker_result: Result<SnapshotWorkerResult, String>,
) {
    let request_id = agents
        .snapshot_worker
        .as_ref()
        .map(|worker| worker.request_id.clone())
        .unwrap_or_else(|| "capture inconnue".into());
    agents.snapshot_worker = None;
    agents.pending_snapshot = None;

    let diagnostic = match worker_result {
        Ok(result) if result.request_id == request_id => match result.outcome {
            SnapshotWorkerOutcome::Cancelled {
                cleanup_error: Some(error),
            } => Some(format!(
                "La capture {request_id} a expiré; le nettoyage après expiration est incomplet : {error}"
            )),
            SnapshotWorkerOutcome::Cancelled {
                cleanup_error: None,
            } => None,
            SnapshotWorkerOutcome::Failed(error) => Some(format!(
                "La capture {request_id} a expiré; le worker a ensuite signalé : {error}"
            )),
            SnapshotWorkerOutcome::Saved(_) => Some(format!(
                "La capture {request_id} a expiré alors que le worker a publié un fichier; vérifier le résultat avant une nouvelle demande."
            )),
        },
        Ok(_) => Some(format!(
            "La capture {request_id} a expiré; le worker tardif a renvoyé un autre request_id."
        )),
        Err(error) => Some(format!("Capture {request_id} expirée : {error}")),
    };
    if let Some(diagnostic) = diagnostic {
        agents.snapshot_warning = Some(diagnostic);
    }
}

const SNAPSHOT_TIMEOUT_MESSAGE: &str = "L’enregistrement de la capture a dépassé le délai.";

fn snapshot_timeout_error(outcome: &SnapshotWorkerOutcome) -> String {
    match outcome {
        SnapshotWorkerOutcome::Cancelled { cleanup_error } => {
            snapshot_timeout_error_with_cleanup(cleanup_error.clone())
        }
        _ => SNAPSHOT_TIMEOUT_MESSAGE.into(),
    }
}

fn snapshot_timeout_error_with_cleanup(cleanup_error: Option<String>) -> String {
    match cleanup_error {
        Some(error) => format!(
            "{SNAPSHOT_TIMEOUT_MESSAGE} Le nettoyage après expiration est incomplet : {error}"
        ),
        None => SNAPSHOT_TIMEOUT_MESSAGE.into(),
    }
}

fn save_snapshot(
    request_id: &str,
    image: std::sync::Arc<egui::ColorImage>,
    control: &SnapshotControl,
    deadline: std::time::Instant,
    state: serde_json::Value,
) -> SnapshotWorkerOutcome {
    let root = match crate::desktop_data::root() {
        Ok(root) => root,
        Err(error) => return SnapshotWorkerOutcome::Failed(error),
    };
    save_snapshot_at_with_control(&root, request_id, image, control, deadline, Some(state))
}

#[cfg(test)]
fn save_snapshot_at(
    root: &std::path::Path,
    request_id: &str,
    image: &egui::ColorImage,
) -> Result<serde_json::Value, String> {
    let control = SnapshotControl::new();
    match save_snapshot_at_with_control(
        root,
        request_id,
        std::sync::Arc::new(image.clone()),
        &control,
        std::time::Instant::now() + Duration::from_secs(60),
        None,
    ) {
        SnapshotWorkerOutcome::Saved(value) => Ok(value),
        SnapshotWorkerOutcome::Failed(error) => Err(error),
        SnapshotWorkerOutcome::Cancelled { cleanup_error } => {
            Err(snapshot_timeout_error_with_cleanup(cleanup_error))
        }
    }
}

fn save_snapshot_at_with_control(
    root: &std::path::Path,
    request_id: &str,
    image: std::sync::Arc<egui::ColorImage>,
    control: &SnapshotControl,
    deadline: std::time::Instant,
    state: Option<serde_json::Value>,
) -> SnapshotWorkerOutcome {
    use image::ImageEncoder;
    use sha2::{Digest, Sha256};
    use std::{fs::OpenOptions, io::Write};
    if image.pixels.len() > 16_777_216 {
        return SnapshotWorkerOutcome::Failed("Capture native supérieure à 16 Mpx.".into());
    }
    if control.is_cancelled() || std::time::Instant::now() >= deadline {
        let _ = control.cancel_before_publish();
        return SnapshotWorkerOutcome::Cancelled {
            cleanup_error: None,
        };
    }
    let directory = root.join("agent-snapshots");
    if let Err(error) = std::fs::create_dir_all(&directory) {
        return SnapshotWorkerOutcome::Failed(format!(
            "Impossible de préparer le dossier des captures {} : {error}",
            directory.display()
        ));
    }
    let output_stem = format!("{:x}", Sha256::digest(request_id.as_bytes()));
    let output = directory.join(format!("{output_stem}.png"));
    let temporary = directory.join(format!(".{output_stem}.{}.tmp", uuid::Uuid::new_v4()));
    control.record_artifact_paths(temporary.clone(), output.clone());
    let mut cleanup_guard = SnapshotArtifactCleanupGuard::new(&temporary, &output, control);
    let pixels = image
        .pixels
        .iter()
        .flat_map(|pixel| pixel.to_array())
        .collect::<Vec<_>>();
    let mut png = Vec::new();
    let size = image.size;
    let encode_result = image::codecs::png::PngEncoder::new(&mut png).write_image(
        &pixels,
        size[0] as u32,
        size[1] as u32,
        image::ExtendedColorType::Rgba8,
    );
    drop(pixels);
    drop(image);
    if let Err(error) = encode_result {
        return SnapshotWorkerOutcome::Failed(format!(
            "Impossible d’encoder la capture en PNG : {error}"
        ));
    }
    if control.is_cancelled() || std::time::Instant::now() >= deadline {
        let _ = control.cancel_before_publish();
        return SnapshotWorkerOutcome::Cancelled {
            cleanup_error: None,
        };
    }
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
    {
        Ok(file) => file,
        Err(error) => {
            return SnapshotWorkerOutcome::Failed(format!(
                "Impossible de créer le fichier temporaire de capture {} : {error}",
                temporary.display()
            ));
        }
    };
    cleanup_guard.temporary_created = true;
    if control.is_cancelled() || std::time::Instant::now() >= deadline {
        let _ = control.cancel_before_publish();
        drop(file);
        return SnapshotWorkerOutcome::Cancelled {
            cleanup_error: remove_snapshot_temporary(&temporary),
        };
    }
    if let Err(error) = file.write_all(&png).and_then(|_| file.sync_all()) {
        drop(file);
        let primary = format!(
            "Impossible d’écrire ou de synchroniser la capture {} : {error}",
            output.display()
        );
        return match remove_snapshot_temporary(&temporary) {
            Some(cleanup) => SnapshotWorkerOutcome::Failed(format!("{primary}; {cleanup}")),
            None => SnapshotWorkerOutcome::Failed(primary),
        };
    }
    drop(file);

    let cleanup_warning = match publish_snapshot_temporary(
        &temporary,
        &output,
        control,
        deadline,
        &mut cleanup_guard.output_published,
    ) {
        Ok(cleanup_warning) => cleanup_warning,
        Err(outcome) => return outcome,
    };
    let mut result = json!({"path":output,"sha256":format!("{:x}",Sha256::digest(&png)),"width":size[0],"height":size[1],"scope":"egui_framebuffer","embedded_pages":"capture separately with CDP"});
    if let Some(cleanup_warning) = cleanup_warning {
        result["cleanup_warning"] = cleanup_warning.into();
    }
    if let Some(state) = state {
        result["state"] = state;
    }
    cleanup_guard.keep_output = true;
    SnapshotWorkerOutcome::Saved(result)
}

fn catch_snapshot_worker_panic(
    control: &SnapshotControl,
    worker: impl FnOnce() -> SnapshotWorkerOutcome,
) -> SnapshotWorkerOutcome {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(worker)) {
        Ok(outcome) => outcome,
        Err(payload) => {
            let cause = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| {
                    payload
                        .downcast_ref::<&'static str>()
                        .map(|message| (*message).to_owned())
                })
                .unwrap_or_else(|| "panique sans message textuel".into());
            let paths = control.artifact_paths().map(|(temporary, output)| {
                format!(
                    "chemins vérifiés par le nettoyage : temporaire {}, sortie {}",
                    temporary.display(),
                    output.display()
                )
            });
            let cleanup_error = control.take_cleanup_error();
            SnapshotWorkerOutcome::Failed(match paths {
                Some(paths) => match cleanup_error {
                    Some(error) => format!(
                        "Le worker de capture a paniqué : {cause}; {paths}; nettoyage incomplet : {error}"
                    ),
                    None => format!("Le worker de capture a paniqué : {cause}; {paths}"),
                },
                None => match cleanup_error {
                    Some(error) => format!(
                        "Le worker de capture a paniqué : {cause}; nettoyage incomplet : {error}"
                    ),
                    None => format!("Le worker de capture a paniqué : {cause}"),
                },
            })
        }
    }
}

struct SnapshotArtifactCleanupGuard<'a> {
    temporary: std::path::PathBuf,
    output: std::path::PathBuf,
    control: &'a SnapshotControl,
    temporary_created: bool,
    output_published: bool,
    keep_output: bool,
}

impl<'a> SnapshotArtifactCleanupGuard<'a> {
    fn new(
        temporary: &std::path::Path,
        output: &std::path::Path,
        control: &'a SnapshotControl,
    ) -> Self {
        Self {
            temporary: temporary.to_path_buf(),
            output: output.to_path_buf(),
            control,
            temporary_created: false,
            output_published: false,
            keep_output: false,
        }
    }
}

impl Drop for SnapshotArtifactCleanupGuard<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        let temporary_error = if self.temporary_created {
            remove_snapshot_temporary(&self.temporary)
        } else {
            None
        };
        let output_error = if self.output_published && !self.keep_output {
            remove_snapshot_output(&self.output)
        } else {
            None
        };
        if let Some(error) = combine_cleanup_errors(temporary_error, output_error) {
            self.control.record_cleanup_error(error);
        }
    }
}

fn publish_snapshot_temporary(
    temporary: &std::path::Path,
    output: &std::path::Path,
    control: &SnapshotControl,
    deadline: std::time::Instant,
    output_published: &mut bool,
) -> Result<Option<String>, SnapshotWorkerOutcome> {
    publish_snapshot_temporary_with(
        temporary,
        output,
        control,
        deadline,
        output_published,
        |temporary, output| std::fs::hard_link(temporary, output),
    )
}

fn publish_snapshot_temporary_with(
    temporary: &std::path::Path,
    output: &std::path::Path,
    control: &SnapshotControl,
    deadline: std::time::Instant,
    output_published: &mut bool,
    publish: impl FnOnce(&std::path::Path, &std::path::Path) -> std::io::Result<()>,
) -> Result<Option<String>, SnapshotWorkerOutcome> {
    if !control.begin_publish_before(deadline) {
        return Err(SnapshotWorkerOutcome::Cancelled {
            cleanup_error: remove_snapshot_temporary(temporary),
        });
    }
    if let Err(error) = publish(temporary, output) {
        let primary = format!(
            "Impossible de publier la capture {} : {error}",
            output.display()
        );
        return Err(match remove_snapshot_temporary(temporary) {
            Some(cleanup) => SnapshotWorkerOutcome::Failed(format!("{primary}; {cleanup}")),
            None => SnapshotWorkerOutcome::Failed(primary),
        });
    }
    *output_published = true;
    finish_snapshot_publication(temporary, output, control, deadline)
}

fn finish_snapshot_publication(
    temporary: &std::path::Path,
    output: &std::path::Path,
    control: &SnapshotControl,
    deadline: std::time::Instant,
) -> Result<Option<String>, SnapshotWorkerOutcome> {
    let temporary_cleanup = remove_snapshot_temporary(temporary);
    if control.finish_publish_before(deadline) {
        return Ok(temporary_cleanup);
    }

    let output_cleanup = remove_snapshot_output(output);
    Err(SnapshotWorkerOutcome::Cancelled {
        cleanup_error: combine_cleanup_errors(temporary_cleanup, output_cleanup),
    })
}

fn remove_snapshot_temporary(path: &std::path::Path) -> Option<String> {
    match std::fs::remove_file(path) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!(
            "nettoyage du fichier temporaire {} impossible : {error}",
            path.display()
        )),
    }
}

fn remove_snapshot_output(path: &std::path::Path) -> Option<String> {
    match std::fs::remove_file(path) {
        Ok(()) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!(
            "retrait du fichier publié {} impossible : {error}",
            path.display()
        )),
    }
}

fn combine_cleanup_errors(first: Option<String>, second: Option<String>) -> Option<String> {
    match (first, second) {
        (Some(first), Some(second)) => Some(format!("{first}; {second}")),
        (Some(error), None) | (None, Some(error)) => Some(error),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_runtime::{
        Workspace,
        contract::{Command, Modifiers},
    };
    use sha2::Digest;

    fn snapshot_request(request_id: &str) -> Request {
        Request {
            schema_version: 1,
            request_id: request_id.into(),
            session_id: "session".into(),
            agent_id: "test".into(),
            expected_project_id: None,
            timeout_ms: 15_000,
            command: Command::Snapshot,
        }
    }

    fn sample_snapshot_image() -> egui::ColorImage {
        egui::ColorImage::new([2, 1], vec![egui::Color32::RED, egui::Color32::BLUE])
    }

    fn sequence() -> Workspace {
        let mut workspace = Workspace::default();
        workspace.pending_input = Some((
            Request {
                schema_version: 1,
                request_id: "key".into(),
                session_id: "session".into(),
                agent_id: "test".into(),
                expected_project_id: None,
                timeout_ms: 15000,
                command: Command::Input {
                    expected_destination: "home".into(),
                    event: InputEvent::Key {
                        key: "Enter".into(),
                        modifiers: Modifiers::default(),
                    },
                },
            },
            u64::MAX,
        ));
        for pressed in [true, false] {
            workspace.input_frames.push_back(vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::default(),
            }]);
        }
        workspace
    }
    #[test]
    fn a_navigation_triggered_by_key_down_still_receives_key_up() {
        let mut workspace = sequence();
        let ctx = egui::Context::default();
        let mut press = egui::RawInput::default();
        deliver_input_frame(&mut workspace, "home", &ctx, &mut press);
        assert!(matches!(
            press.events.first(),
            Some(egui::Event::Key { pressed: true, .. })
        ));
        let mut release = egui::RawInput::default();
        deliver_input_frame(&mut workspace, "projects", &ctx, &mut release);
        assert!(matches!(
            release.events.first(),
            Some(egui::Event::Key { pressed: false, .. })
        ));
        assert!(workspace.input_frames.is_empty());
        assert!(workspace.pending_completion.is_none());
    }
    #[test]
    fn a_destination_changed_before_the_first_input_frame_receives_no_keys() {
        let mut workspace = sequence();
        let mut raw = egui::RawInput::default();
        deliver_input_frame(
            &mut workspace,
            "projects",
            &egui::Context::default(),
            &mut raw,
        );
        assert!(raw.events.is_empty());
        assert!(workspace.pending_input.is_none());
        assert!(workspace.pending_completion.as_ref().unwrap().1.is_err());
    }

    #[test]
    fn matching_snapshot_reply_keeps_the_request_and_captured_state() {
        let mut agents = Workspace::default();
        agents.pending_snapshot = Some((snapshot_request("request-a"), std::time::Instant::now()));

        finish_snapshot(
            &mut agents,
            Ok(SnapshotWorkerResult {
                request_id: "request-a".into(),
                outcome: SnapshotWorkerOutcome::Saved(
                    json!({"path":"capture.png","state":{"screen":"home"}}),
                ),
            }),
        );

        let (request, result) = agents.pending_completion.take().unwrap();
        assert_eq!(request.request_id, "request-a");
        assert_eq!(result.unwrap()["state"]["screen"], "home");
        assert!(agents.pending_snapshot.is_none());
        assert!(agents.snapshot_worker.is_none());
    }

    #[test]
    fn mismatched_snapshot_reply_fails_the_original_request() {
        let mut agents = Workspace::default();
        agents.pending_snapshot = Some((snapshot_request("request-a"), std::time::Instant::now()));

        finish_snapshot(
            &mut agents,
            Ok(SnapshotWorkerResult {
                request_id: "request-b".into(),
                outcome: SnapshotWorkerOutcome::Saved(json!({"path":"stale.png"})),
            }),
        );

        let (request, result) = agents.pending_completion.take().unwrap();
        assert_eq!(request.request_id, "request-a");
        assert!(
            result
                .unwrap_err()
                .contains("ne correspond plus à la requête en attente")
        );
    }

    #[test]
    fn snapshot_failures_complete_the_original_request() {
        for message in [
            "Aucune capture native reçue dans le délai.",
            "Le worker de capture s’est arrêté sans renvoyer de résultat.",
            "Impossible de démarrer l’enregistrement de la capture : test",
        ] {
            let mut agents = Workspace::default();
            agents.pending_snapshot =
                Some((snapshot_request("request-a"), std::time::Instant::now()));

            finish_snapshot(&mut agents, Err(message.into()));

            let (request, result) = agents.pending_completion.take().unwrap();
            assert_eq!(request.request_id, "request-a");
            assert_eq!(result.unwrap_err(), message);
            assert!(agents.pending_snapshot.is_none());
        }
    }

    #[test]
    fn snapshot_timeout_completes_once_and_keeps_the_worker_tracked() {
        let mut agents = Workspace::default();
        let request = snapshot_request("request-a");
        agents.pending_snapshot = Some((
            request.clone(),
            std::time::Instant::now() - Duration::from_millis(1),
        ));
        let (sender, receiver) = std::sync::mpsc::channel();
        let control = std::sync::Arc::new(SnapshotControl::new());
        agents.snapshot_worker = Some(SnapshotSaveWorker {
            request_id: request.request_id.clone(),
            receiver,
            control: control.clone(),
            timed_out: false,
        });

        assert!(snapshot_deadline_passed(&agents));
        assert!(agents.blocks_agent_queue());
        assert!(control.expire());
        mark_snapshot_timed_out(&mut agents);

        assert!(agents.pending_snapshot.is_none());
        assert!(!agents.blocks_agent_queue());
        assert!(agents.snapshot_in_flight());
        assert!(
            agents
                .snapshot_worker
                .as_ref()
                .is_some_and(|worker| worker.timed_out && worker.request_id == request.request_id)
        );
        let (completed_request, result) = agents.pending_completion.as_ref().unwrap();
        assert_eq!(completed_request.request_id, request.request_id);
        assert_eq!(
            result.as_ref().unwrap_err().as_str(),
            SNAPSHOT_TIMEOUT_MESSAGE
        );

        assert!(
            sender
                .send(SnapshotWorkerResult {
                    request_id: request.request_id.clone(),
                    outcome: SnapshotWorkerOutcome::Cancelled {
                        cleanup_error: Some("simulated cleanup failure".into()),
                    },
                })
                .is_ok()
        );
        let late_result = agents
            .snapshot_worker
            .as_ref()
            .unwrap()
            .receiver
            .try_recv()
            .unwrap();
        finish_timed_out_snapshot(&mut agents, Ok(late_result));

        assert!(agents.pending_snapshot.is_none());
        assert!(agents.snapshot_worker.is_none());
        assert!(!agents.snapshot_in_flight());
        let (completed_request, result) = agents.pending_completion.take().unwrap();
        assert_eq!(completed_request.request_id, request.request_id);
        assert_eq!(result.unwrap_err(), SNAPSHOT_TIMEOUT_MESSAGE);
        assert_eq!(
            agents.snapshot_warning.as_deref(),
            Some(
                "La capture request-a a expiré; le nettoyage après expiration est incomplet : simulated cleanup failure"
            )
        );
        assert!(agents.error.is_none());
    }

    #[test]
    fn snapshot_timeout_and_publication_have_one_terminal_winner() {
        let cancel_wins = SnapshotControl::new();
        assert!(cancel_wins.cancel_before_publish());
        assert!(cancel_wins.cancel_before_publish());
        assert!(
            !cancel_wins.begin_publish_before(std::time::Instant::now() + Duration::from_secs(1))
        );

        let publish_wins = SnapshotControl::new();
        assert!(
            publish_wins.begin_publish_before(std::time::Instant::now() + Duration::from_secs(1))
        );
        assert!(!publish_wins.cancel_before_publish());

        let publication_completes = SnapshotControl::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        assert!(publication_completes.begin_publish_before(deadline));
        assert!(publication_completes.finish_publish_before(deadline));
        assert!(!publication_completes.expire());

        let expired = SnapshotControl::new();
        assert!(
            !expired.begin_publish_before(std::time::Instant::now() - Duration::from_millis(1))
        );
        assert!(expired.is_cancelled());
    }

    #[test]
    fn snapshot_expiration_during_slow_publication_releases_queue_and_worker_removes_output() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-expired-publish-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let temporary = root.join("capture.tmp");
        let output = root.join("capture.png");
        std::fs::write(&temporary, b"complete staged PNG").unwrap();

        let control = std::sync::Arc::new(SnapshotControl::new());
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        let mut agents = Workspace::default();
        let request = snapshot_request("request-a");
        agents.pending_snapshot = Some((request.clone(), deadline));
        let (sender, receiver) = std::sync::mpsc::channel();
        agents.snapshot_worker = Some(SnapshotSaveWorker {
            request_id: request.request_id.clone(),
            receiver,
            control: control.clone(),
            timed_out: false,
        });
        let entered_publish = std::sync::Arc::new(std::sync::Barrier::new(2));
        let continue_publish = std::sync::Arc::new(std::sync::Barrier::new(2));
        let worker_entered_publish = entered_publish.clone();
        let worker_continue_publish = continue_publish.clone();
        let worker_control = control.clone();
        let worker_temporary = temporary.clone();
        let worker_output = output.clone();
        let worker_request_id = request.request_id.clone();
        let worker = std::thread::Builder::new()
            .name("agent-snapshot-slow-publish-test".into())
            .spawn(move || {
                let mut output_published = false;
                let outcome = publish_snapshot_temporary_with(
                    &worker_temporary,
                    &worker_output,
                    &worker_control,
                    deadline,
                    &mut output_published,
                    move |temporary, output| {
                        worker_entered_publish.wait();
                        worker_continue_publish.wait();
                        std::fs::hard_link(temporary, output)
                    },
                )
                .unwrap_err();
                assert!(
                    sender
                        .send(SnapshotWorkerResult {
                            request_id: worker_request_id,
                            outcome,
                        })
                        .is_ok()
                );
            })
            .unwrap();

        assert!(agents.blocks_agent_queue());
        entered_publish.wait();
        assert!(control.expire());
        mark_snapshot_timed_out(&mut agents);
        assert!(!agents.blocks_agent_queue());
        assert!(agents.snapshot_in_flight());

        continue_publish.wait();
        worker.join().unwrap();
        let late_result = agents
            .snapshot_worker
            .as_ref()
            .unwrap()
            .receiver
            .try_recv()
            .unwrap();
        finish_timed_out_snapshot(&mut agents, Ok(late_result));
        let temporary_remains = temporary.exists();
        let output_exists = output.exists();
        std::fs::remove_dir_all(&root).unwrap();

        assert!(agents.pending_completion.is_some());
        assert!(agents.snapshot_worker.is_none());
        assert!(!temporary_remains);
        assert!(!output_exists);
        assert!(!agents.snapshot_in_flight());
    }

    #[test]
    fn snapshot_worker_panic_cleans_artifacts_and_reports_cause_and_paths() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-panic-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let temporary = root.join("capture.tmp");
        let output = root.join("capture.png");
        std::fs::write(&temporary, b"staged snapshot").unwrap();
        std::fs::write(&output, b"published snapshot").unwrap();

        let control = SnapshotControl::new();
        control.record_artifact_paths(temporary.clone(), output.clone());
        let outcome = catch_snapshot_worker_panic(&control, || {
            let mut cleanup_guard =
                SnapshotArtifactCleanupGuard::new(&temporary, &output, &control);
            cleanup_guard.temporary_created = true;
            cleanup_guard.output_published = true;
            panic!("synthetic publication panic");
        });
        let temporary_remains = temporary.exists();
        let output_remains = output.exists();
        std::fs::remove_dir_all(&root).unwrap();

        let SnapshotWorkerOutcome::Failed(error) = outcome else {
            panic!("worker panics must become a failed result");
        };
        assert!(error.contains("synthetic publication panic"));
        assert!(error.contains(&temporary.display().to_string()));
        assert!(error.contains(&output.display().to_string()));
        assert!(!temporary_remains);
        assert!(!output_remains);
    }

    #[test]
    fn snapshot_worker_panic_preserves_preexisting_output() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-panic-existing-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let temporary = root.join("capture.tmp");
        let output = root.join("capture.png");
        let existing = b"preexisting snapshot";
        std::fs::write(&temporary, b"staged snapshot").unwrap();
        std::fs::write(&output, existing).unwrap();

        let control = SnapshotControl::new();
        control.record_artifact_paths(temporary.clone(), output.clone());
        let _outcome = catch_snapshot_worker_panic(&control, || {
            let mut cleanup_guard =
                SnapshotArtifactCleanupGuard::new(&temporary, &output, &control);
            cleanup_guard.temporary_created = true;
            panic!("synthetic pre-publication panic");
        });
        let temporary_remains = temporary.exists();
        let output_bytes = std::fs::read(&output).unwrap();
        std::fs::remove_dir_all(&root).unwrap();

        assert!(!temporary_remains);
        assert_eq!(output_bytes, existing);
    }

    #[test]
    fn snapshot_worker_panic_reports_cleanup_failure() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-panic-cleanup-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let temporary = root.join("capture.tmp");
        let output = root.join("capture.png");
        std::fs::write(&temporary, b"staged snapshot").unwrap();
        std::fs::create_dir(&output).unwrap();

        let control = SnapshotControl::new();
        control.record_artifact_paths(temporary.clone(), output.clone());
        let outcome = catch_snapshot_worker_panic(&control, || {
            let mut cleanup_guard =
                SnapshotArtifactCleanupGuard::new(&temporary, &output, &control);
            cleanup_guard.temporary_created = true;
            cleanup_guard.output_published = true;
            panic!("synthetic cleanup panic");
        });
        let temporary_remains = temporary.exists();
        let output_remains = output.exists();
        std::fs::remove_dir_all(&root).unwrap();

        let SnapshotWorkerOutcome::Failed(error) = outcome else {
            panic!("worker panics must become a failed result");
        };
        assert!(error.contains("nettoyage incomplet"));
        assert!(error.contains(&output.display().to_string()));
        assert!(!temporary_remains);
        assert!(output_remains);
    }

    #[test]
    fn concurrent_snapshot_timeout_and_publish_have_one_winner() {
        let control = std::sync::Arc::new(SnapshotControl::new());
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));

        let cancel_control = control.clone();
        let cancel_barrier = barrier.clone();
        let cancel = std::thread::spawn(move || {
            cancel_barrier.wait();
            cancel_control.cancel_before_publish()
        });

        let publish_control = control.clone();
        let publish_barrier = barrier.clone();
        let publish = std::thread::spawn(move || {
            publish_barrier.wait();
            publish_control
                .begin_publish_before(std::time::Instant::now() + Duration::from_secs(60))
        });

        barrier.wait();
        let cancelled = cancel.join().unwrap();
        let published = publish.join().unwrap();

        assert_ne!(cancelled, published);
    }

    #[test]
    fn cancelled_snapshot_publication_removes_the_temporary_file() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-cancel-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let temporary = root.join("capture.tmp");
        let output = root.join("capture.png");
        std::fs::write(&temporary, b"complete staged PNG").unwrap();
        let control = SnapshotControl::new();
        assert!(control.cancel_before_publish());

        let mut output_published = false;
        let result = publish_snapshot_temporary(
            &temporary,
            &output,
            &control,
            std::time::Instant::now() + Duration::from_secs(1),
            &mut output_published,
        );
        let temporary_remains = temporary.exists();
        let output_exists = output.exists();
        std::fs::remove_dir_all(&root).unwrap();

        assert!(matches!(
            result,
            Err(SnapshotWorkerOutcome::Cancelled {
                cleanup_error: None
            })
        ));
        assert!(!temporary_remains);
        assert!(!output_exists);
    }

    #[test]
    fn snapshot_writer_saves_a_valid_png_under_the_supplied_root() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-{}",
            uuid::Uuid::new_v4()
        ));
        let image = sample_snapshot_image();
        let result = save_snapshot_at(&root, "request-a", &image).unwrap();
        let output = std::path::PathBuf::from(result["path"].as_str().unwrap());
        let bytes = std::fs::read(&output).unwrap();
        let decoded = ::image::load_from_memory(&bytes).unwrap();
        let dimensions = (decoded.width(), decoded.height());
        let sha256 = result["sha256"].as_str().unwrap().to_owned();
        let reported_size = (
            result["width"].as_u64().unwrap(),
            result["height"].as_u64().unwrap(),
        );
        let output_parent = output.parent().map(std::path::Path::to_path_buf);
        std::fs::remove_dir_all(&root).unwrap();

        assert_eq!(dimensions, (2, 1));
        assert_eq!(reported_size, (2, 1));
        assert_eq!(output_parent, Some(root.join("agent-snapshots")));
        assert_eq!(sha256, format!("{:x}", sha2::Sha256::digest(&bytes)));
    }

    #[test]
    fn snapshot_writer_preserves_an_existing_file_and_reports_its_path() {
        let root = std::env::temp_dir().join(format!(
            "track-content-agent-snapshot-existing-{}",
            uuid::Uuid::new_v4()
        ));
        let request_id = "request-a";
        let directory = root.join("agent-snapshots");
        std::fs::create_dir_all(&directory).unwrap();
        let output = directory.join(format!(
            "{:x}.png",
            sha2::Sha256::digest(request_id.as_bytes())
        ));
        std::fs::write(&output, b"existing snapshot").unwrap();

        let result = save_snapshot_at(&root, request_id, &sample_snapshot_image());
        let existing_bytes = std::fs::read(&output).unwrap();
        std::fs::remove_dir_all(&root).unwrap();

        assert!(result.unwrap_err().contains(&output.display().to_string()));
        assert_eq!(existing_bytes, b"existing snapshot");
    }
}
