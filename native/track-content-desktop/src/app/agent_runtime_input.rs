//! Input is scoped to this egui window. Embedded browser documents use CDP.
use super::{TrackContentApp, egui};
use crate::agent_runtime::{
    Session, SnapshotWorkerResult,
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
        .snapshot_receiver
        .as_ref()
        .map(std::sync::mpsc::Receiver::try_recv);
    match worker_result {
        Some(Ok(result)) => {
            let agents = &mut app.workspaces.panel.agents;
            agents.snapshot_receiver = None;
            if let Some((request, _)) = agents.pending_snapshot.take() {
                let outcome = if request.request_id == result.request_id {
                    result.result
                } else {
                    Err("La réponse de capture ne correspond plus à la requête en attente.".into())
                };
                agents.pending_completion = Some((request, outcome));
            }
            ctx.request_repaint();
            return;
        }
        Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
            let agents = &mut app.workspaces.panel.agents;
            agents.snapshot_receiver = None;
            if let Some((request, _)) = agents.pending_snapshot.take() {
                agents.pending_completion = Some((
                    request,
                    Err("Le worker de capture s’est arrêté sans renvoyer de résultat.".into()),
                ));
            }
            ctx.request_repaint();
            return;
        }
        Some(Err(std::sync::mpsc::TryRecvError::Empty)) => {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        None => {}
    }

    let Some((request, started)) = &app.workspaces.panel.agents.pending_snapshot else {
        return;
    };
    let request_id = request.request_id.clone();
    let timeout = Duration::from_millis(request.timeout_ms as u64);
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
        let elapsed = started.elapsed();
        if elapsed < timeout {
            ctx.request_repaint_after((timeout - elapsed).min(Duration::from_millis(50)));
            return;
        }
        let agents = &mut app.workspaces.panel.agents;
        if let Some((request, _)) = agents.pending_snapshot.take() {
            agents.pending_completion = Some((
                request,
                Err("Aucune capture native reçue dans le délai.".into()),
            ));
        }
        ctx.request_repaint();
        return;
    };

    let window_state = app.agent_window_state();
    let (sender, receiver) = std::sync::mpsc::channel::<SnapshotWorkerResult>();
    let worker_request_id = request_id.clone();
    let spawn_result = std::thread::Builder::new()
        .name("agent-snapshot-save".to_owned())
        .spawn(move || {
            let result = save_snapshot(&worker_request_id, &image).map(|mut value| {
                value["state"] = window_state;
                value
            });
            let _ = sender.send(SnapshotWorkerResult {
                request_id: worker_request_id,
                result,
            });
        });
    match spawn_result {
        Ok(_) => {
            app.workspaces.panel.agents.snapshot_receiver = Some(receiver);
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        Err(error) => {
            let agents = &mut app.workspaces.panel.agents;
            if let Some((request, _)) = agents.pending_snapshot.take() {
                agents.pending_completion = Some((
                    request,
                    Err(format!(
                        "Impossible de démarrer l’enregistrement de la capture : {error}"
                    )),
                ));
            }
            ctx.request_repaint();
        }
    }
}

fn save_snapshot(request_id: &str, image: &egui::ColorImage) -> Result<serde_json::Value, String> {
    use image::ImageEncoder;
    use sha2::{Digest, Sha256};
    use std::{fs::OpenOptions, io::Write};
    if image.pixels.len() > 16_777_216 {
        return Err("Capture native supérieure à 16 Mpx.".into());
    }
    let directory = crate::desktop_data::root()?.join("agent-snapshots");
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let output = directory.join(format!("{:x}.png", Sha256::digest(request_id.as_bytes())));
    let pixels = image
        .pixels
        .iter()
        .flat_map(|pixel| pixel.to_array())
        .collect::<Vec<_>>();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(
            &pixels,
            image.size[0] as u32,
            image.size[1] as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)
        .map_err(|e| e.to_string())?;
    if let Err(error) = file.write_all(&png).and_then(|_| file.sync_all()) {
        drop(file);
        return Err(match std::fs::remove_file(&output) {
            Ok(()) => error.to_string(),
            Err(cleanup) => format!("{error}; nettoyage de {} : {cleanup}", output.display()),
        });
    }
    Ok(
        json!({"path":output,"sha256":format!("{:x}",Sha256::digest(&png)),"width":image.size[0],"height":image.size[1],"scope":"egui_framebuffer","embedded_pages":"capture separately with CDP"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_runtime::{
        Workspace,
        contract::{Command, Modifiers},
    };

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
}
