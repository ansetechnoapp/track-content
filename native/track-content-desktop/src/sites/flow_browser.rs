//! Sites uses a sandboxed CEF Chrome component; local Tools keeps WebView2.
#[path = "flow_browser/cdp.rs"]
mod cdp;
#[path = "flow_browser/controller.rs"]
mod controller;
#[path = "flow_browser/embed.rs"]
mod embed;
#[path = "flow_browser/media_import.rs"]
mod media_import;
#[path = "flow_browser/status.rs"]
mod status;
#[path = "flow_browser/ui.rs"]
mod ui;
#[path = "flow_browser/windows.rs"]
mod windows;
use eframe::{Frame, egui};
use embed::{
    Component,
    protocol::{Bounds, Command},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
pub(super) fn cdp_status() -> serde_json::Value {
    status::status()
}
pub(super) fn runtime_status() -> serde_json::Value {
    match embed::executable() {
        Ok(executable) => {
            serde_json::json!({"available":true,"engine":"CEF Chrome style","cef":"154.0.34","chromium":"154.0.8037.98","executable":executable,"sandbox":"cef_bootstrap","live_verified":false})
        }
        Err(message) => {
            serde_json::json!({"available":false,"engine":"CEF Chrome style","message":message,"live_verified":false})
        }
    }
}

pub(super) fn destination(input: &str) -> Option<String> {
    if matches!(input.trim(), "chrome://extensions" | "chrome://extensions/") {
        return Some("chrome://extensions/".to_owned());
    }
    let url = super::normalize_navigation_url(input).ok()?;
    if url.host_str() == Some("accounts.google.com")
        && url.path().contains("/signin/rejected")
        && url.query_pairs().any(|(key, value)| {
            key == "continue"
                && url::Url::parse(&value).ok().is_some_and(|target| {
                    target.scheme() == "https" && target.host_str() == Some("flow.google.com")
                })
        })
    {
        return Some("https://flow.google.com/".to_owned());
    }
    Some(url.to_string())
}

fn profile() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?.join("cef-browser/profile"))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRecord {
    schema_version: u32,
    executable: PathBuf,
    process_id: u32,
    process_created_at: u64,
    window: Option<u64>,
    parent_window: u64,
    controlled: bool,
    #[serde(default)]
    requested_bounds: Option<Bounds>,
}

fn read_record(path: &Path) -> Result<Option<SessionRecord>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Session navigateur inaccessible : {e}")),
    };
    let mut bytes = Vec::new();
    file.take(8193)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 8192 {
        return Err("Session navigateur trop grande; fichier conservé.".into());
    }
    let record: SessionRecord = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Session navigateur illisible; fichier conservé : {e}"))?;
    if record.schema_version != 4 || record.process_id == 0 || record.process_created_at == 0 {
        return Err("Version de session navigateur inconnue; fichier conservé.".into());
    }
    Ok(Some(record))
}

fn write_record(path: &Path, record: &SessionRecord) -> Result<(), String> {
    let temporary = path.with_file_name(format!("session-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        serde_json::to_writer(&mut file, record)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok::<_, std::io::Error>(())
    })();
    if let Err(e) = result {
        let cleanup = fs::remove_file(&temporary);
        return Err(format!(
            "Enregistrement de la session échoué : {e}{}",
            match cleanup {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound =>
                    format!("; nettoyage échoué : {e}"),
                _ => String::new(),
            }
        ));
    }
    Ok(())
}

struct FlowSession {
    component: Component,
    record: SessionRecord,
    record_path: PathBuf,
    _profile_lock: File,
    started_at: Instant,
}

#[derive(Default)]
pub(super) struct FlowBrowser {
    session: Option<FlowSession>,
    status: String,
    controller: Option<controller::Controller>,
    requested_url: String,
    pending_open: bool,
    controlled: bool,
    closing_started: Option<Instant>,
    project: Option<media_import::Project>,
    last_project_poll: Option<Instant>,
    imported_project: Option<String>,
    resume_picker_after_mode_switch: bool,
}

impl FlowBrowser {
    #[cfg(feature = "gui-diagnostics")]
    pub fn diagnostic_placement(&self) -> Result<Option<serde_json::Value>, String> {
        let Some(session) = &self.session else {
            return Ok(None);
        };
        let component = &session.component;
        let Some(child) = component.window else {
            return Ok(None);
        };
        let actual = windows::child_placement(component.parent, child)?;
        Ok(Some(serde_json::json!({
            "requested": component.requested_bounds(),
            "actual": {"x":actual.x,"y":actual.y,"width":actual.width,"height":actual.height,"dpi":actual.dpi},
            "pid":component.process.pid,
            "parent":component.parent as u64,
            "child":child as u64,
        })))
    }

    pub fn status(&self) -> &str {
        &self.status
    }
    pub fn poll(&mut self, project_id: &str) -> Result<(), String> {
        if let Some(controller) = self.controller.as_mut() {
            controller.poll();
            if let Some(project) = controller.state.imported_project.take() {
                self.imported_project = Some(project);
            }
        }
        if self
            .last_project_poll
            .is_some_and(|last| last.elapsed() < Duration::from_millis(800))
        {
            return Ok(());
        }
        self.last_project_poll = Some(Instant::now());
        let next = if project_id.trim().is_empty() {
            None
        } else {
            match media_import::project(project_id) {
                Ok(project) => Some(project),
                Err(e) => {
                    self.project = None;
                    if let Some(controller) = &self.controller {
                        controller.send(controller::Command::Project(None))?;
                    }
                    return Err(e);
                }
            }
        };
        let changed = self.project.as_ref().map(|p| (&p.project_id, p.revision))
            != next.as_ref().map(|p| (&p.project_id, p.revision));
        if changed {
            if let Some(controller) = &self.controller {
                controller.send(controller::Command::Project(next.clone()))?;
            }
            self.project = next;
        }
        Ok(())
    }

    pub fn take_imported_project(&mut self) -> Option<String> {
        self.imported_project.take()
    }
    pub fn current_page(&self) -> Option<&str> {
        self.session
            .as_ref()
            .map(|s| s.component.page.as_str())
            .filter(|s| !s.is_empty())
    }
    pub fn controls_ready(&self) -> bool {
        self.closing_started.is_none()
            && self
                .controller
                .as_ref()
                .is_some_and(|c| c.state.connected && !c.state.busy)
    }
    pub fn navigation_ready(&self) -> bool {
        self.closing_started.is_none()
            && self
                .session
                .as_ref()
                .is_some_and(|s| s.component.window.is_some())
            && !self.controller.as_ref().is_some_and(|c| c.state.busy)
    }
    pub fn navigation(&self, action: &str) -> Result<(), String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Ouvre d’abord le navigateur.")?;
        session.component.send(match action {
            "back" => Command::Back,
            "forward" => Command::Forward,
            _ => Command::Reload,
        })
    }

    fn switch_mode(&mut self, controlled: bool) -> Result<(), String> {
        if self.controller.as_ref().is_some_and(|c| c.state.busy) {
            return Err("Attends la fin de l’import avant de changer de mode.".into());
        }
        if self.closing_started.is_some() {
            return Ok(());
        }
        if let Some(page) = self
            .current_page()
            .filter(|p| super::normalize_navigation_url(p).is_ok())
        {
            self.requested_url = page.to_owned();
        }
        self.controlled = controlled;
        if let Some(session) = &self.session {
            session.component.send(Command::Close)?;
            self.controller.take();
            self.closing_started = Some(Instant::now());
            self.status = "Changement de mode · fermeture du navigateur…".into();
        } else {
            self.pending_open = true;
        }
        Ok(())
    }

    pub fn open(&mut self, input: &str) -> Result<(), String> {
        let url = destination(input).ok_or("L’adresse doit être un site HTTP ou HTTPS valide.")?;
        embed::executable()?;
        self.requested_url = url.clone();
        if self.closing_started.is_some() {
            return Ok(());
        }
        if let Some(session) = &self.session {
            if session.component.process.is_alive()? {
                return session.component.send(Command::Navigate { url });
            }
            self.controller.take();
            self.session.take();
        }
        self.pending_open = true;
        self.status = "Ouverture du navigateur intégré…".into();
        Ok(())
    }

    fn start(
        &mut self,
        frame: &Frame,
        rect: egui::Rect,
        pixels_per_point: f32,
    ) -> Result<(), String> {
        let profile = profile()?;
        fs::create_dir_all(&profile).map_err(|e| e.to_string())?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(profile.join("session.lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock().map_err(|_| {
            "Le profil navigateur est déjà utilisé par une autre fenêtre Track Content.".to_owned()
        })?;
        let record_path = profile.join("session.json");
        if let Some(record) = read_record(&record_path)?
            && let Some(process) =
                windows::BrowserProcess::open(record.process_id, &record.executable)?
            && process.created_at == record.process_created_at
        {
            return Err("Le précédent composant navigateur ferme encore son profil; réessaie dans un instant.".into());
        }
        match fs::remove_file(profile.join("DevToolsActivePort")) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        let parent = windows::owner_window(frame)?;
        let component = Component::start(
            parent,
            rect,
            pixels_per_point,
            profile,
            self.requested_url.clone(),
            self.controlled,
        )?;
        let record = SessionRecord {
            schema_version: 4,
            executable: component.executable.clone(),
            process_id: component.process.pid,
            process_created_at: component.process.created_at,
            window: None,
            parent_window: parent as u64,
            controlled: self.controlled,
            requested_bounds: Some(component.requested_bounds()),
        };
        write_record(&record_path, &record)?;
        self.session = Some(FlowSession {
            component,
            record,
            record_path,
            _profile_lock: lock,
            started_at: Instant::now(),
        });
        self.pending_open = false;
        Ok(())
    }

    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        frame: &Frame,
        visible: bool,
        rect: Option<egui::Rect>,
    ) -> Result<(), String> {
        let result = self.sync_session(ctx, frame, visible, rect);
        if let Err(error) = &result {
            self.status = error.clone();
            self.controller.take();
            self.session.take();
            self.pending_open = false;
            self.closing_started = None;
            self.resume_picker_after_mode_switch = false;
        }
        result
    }

    fn sync_session(
        &mut self,
        ctx: &egui::Context,
        frame: &Frame,
        visible: bool,
        rect: Option<egui::Rect>,
    ) -> Result<(), String> {
        if let Some(started) = self.closing_started {
            let alive = self
                .session
                .as_ref()
                .map(|s| s.component.process.is_alive())
                .transpose()?
                .unwrap_or(false);
            if !alive {
                self.session.take();
                self.closing_started = None;
                self.pending_open = true;
            } else if started.elapsed() > STARTUP_TIMEOUT {
                self.status = "Le navigateur attend sa fermeture. Termine ses téléchargements ou son dialogue ouvert.".into();
            }
        }
        if self.pending_open
            && visible
            && let Some(rect) = rect
        {
            self.start(frame, rect, ctx.pixels_per_point())?;
        }
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        if !session.component.process.is_alive()? {
            if self.closing_started.is_some() {
                ctx.request_repaint();
                return Ok(());
            }
            return Err(
                "Le navigateur s’est fermé. Clique sur Ouvrir pour retrouver son profil.".into(),
            );
        }
        session.component.poll()?;
        if session.record.window != session.component.window.map(|w| w as u64) {
            session.record.window = session.component.window.map(|w| w as u64);
            write_record(&session.record_path, &session.record)?;
            if session.record.window.is_some() && self.closing_started.is_none() {
                self.status = if self.controlled {
                    "Navigateur intégré · sélection et import des médias disponibles."
                } else {
                    "Navigateur intégré · connecte-toi puis clique sur Commencer la sélection."
                }
                .into();
                if self.controlled && self.controller.is_none() {
                    let controller = controller::Controller::start(profile()?);
                    controller.send(controller::Command::Project(self.project.clone()))?;
                    self.controller = Some(controller);
                }
            }
        }
        if session.record.window.is_none()
            && session.started_at.elapsed() > STARTUP_TIMEOUT
            && self.closing_started.is_none()
        {
            return Err("Le composant Chromium n’a pas créé sa vue dans le délai prévu.".into());
        }
        if session.component.page.contains("accounts.google.com/")
            && session.component.page.contains("/signin/rejected")
        {
            self.status =
                "Google refuse la connexion dans ce navigateur. Cette connexion n’est pas validée."
                    .into();
        }
        session
            .component
            .sync(visible, rect, ctx.pixels_per_point())?;
        let requested_bounds = Some(session.component.requested_bounds());
        if session.record.requested_bounds != requested_bounds {
            session.record.requested_bounds = requested_bounds;
            write_record(&session.record_path, &session.record)?;
        }
        if self.resume_picker_after_mode_switch && self.controls_ready() {
            match self
                .controller
                .as_ref()
                .map(|controller| controller.send(controller::Command::Picker(true)))
            {
                Some(Ok(())) => self.resume_picker_after_mode_switch = false,
                Some(Err(error)) => self.status = error,
                None => {}
            }
        }
        ctx.request_repaint_after(Duration::from_millis(150));
        Ok(())
    }
}
