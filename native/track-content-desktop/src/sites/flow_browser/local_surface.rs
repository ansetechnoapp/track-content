//! Isolated CEF child for local application pages; never borrows a user browser session.
use super::embed::{self, Component};
use eframe::egui;
use std::fs::{self, OpenOptions, TryLockError};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
};
use std::thread;
use std::time::Duration;

pub(crate) struct CefLocalSurface {
    profile: Option<PathBuf>,
    policy: Option<embed::protocol::SurfacePolicy>,
    offscreen_renderer_enabled: bool,
    component: Option<Component>,
    start_receiver: Option<Receiver<Result<Component, String>>>,
    start_cancel: Option<Arc<AtomicBool>>,
    exit_receiver: Option<Receiver<String>>,
    events: Vec<embed::protocol::Event>,
    bridge: Option<CdpBridge>,
    error: Option<String>,
    restart_blocked: bool,
    closing: bool,
    pending_open: Option<PendingOpen>,
}

struct PendingOpen {
    parent: u64,
    bounds: embed::protocol::Bounds,
    profile: PathBuf,
    url: String,
    policy: embed::protocol::SurfacePolicy,
    offscreen_renderer_enabled: bool,
}

impl Default for CefLocalSurface {
    fn default() -> Self {
        Self {
            profile: None,
            policy: None,
            offscreen_renderer_enabled: false,
            component: None,
            start_receiver: None,
            start_cancel: None,
            exit_receiver: None,
            events: Vec::new(),
            bridge: None,
            error: None,
            restart_blocked: false,
            closing: false,
            pending_open: None,
        }
    }
}

impl CefLocalSurface {
    pub fn open(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        rect: egui::Rect,
        pixels_per_point: f32,
        profile_name: &'static str,
        offscreen_renderer_enabled: bool,
        url: String,
        policy: embed::protocol::SurfacePolicy,
    ) -> Result<(), String> {
        // Never send the optional field to an older helper that rejects unknown config keys.
        // Verifying libcef.dll can take tens of seconds on slower disks; keep
        // that first SHA-256 pass off the UI thread so egui and agent heartbeats
        // remain responsive while the renderer waits for a verified runtime.
        if offscreen_renderer_enabled {
            let Some(runtime) = embed::verified_runtime_identity() else {
                if embed::runtime_identity_validation() == "failed" {
                    return Err(embed::runtime_identity().err().unwrap_or_else(|| {
                        "Le runtime CEF installé ne fournit pas la surface windowless requise par le rendu natif.".into()
                    }));
                }
                embed::request_runtime_validation();
                ctx.request_repaint_after(Duration::from_millis(200));
                return Ok(());
            };
            if !runtime.offscreen_renderer {
                return Err(
                    "Le runtime CEF installé ne fournit pas la surface windowless requise par le rendu natif.".into(),
                );
            }
        }
        let profile = crate::desktop_data::root()?.join(profile_name);
        let parent = super::windows::owner_window(frame)?;
        let bounds = embed::initial_bounds(parent, rect, pixels_per_point)?;
        self.poll(ctx)?;
        if self
            .profile
            .as_ref()
            .is_some_and(|current| current != &profile)
            || self
                .policy
                .as_ref()
                .is_some_and(|current| current != &policy)
            || (self.profile.is_some()
                && self.offscreen_renderer_enabled != offscreen_renderer_enabled)
        {
            self.pending_open = Some(PendingOpen {
                parent: parent as u64,
                bounds,
                profile,
                url,
                policy,
                offscreen_renderer_enabled,
            });
            self.close();
            return Ok(());
        }
        if self.closing {
            self.pending_open = Some(PendingOpen {
                parent: parent as u64,
                bounds,
                profile,
                url,
                policy,
                offscreen_renderer_enabled,
            });
            ctx.request_repaint_after(Duration::from_millis(100));
            return Ok(());
        }
        if self.component.is_some() || self.start_receiver.is_some() {
            return Ok(());
        }
        // An automatically prepared surface is polled every frame. A failed
        // child must remain stopped until an explicit close/retry or new context.
        if self.restart_blocked {
            return Err(self.error.clone().unwrap_or_else(|| {
                "Le navigateur CEF local est arrêté après un échec.".to_owned()
            }));
        }
        self.launch(
            ctx,
            parent as u64,
            bounds,
            profile,
            url,
            policy,
            offscreen_renderer_enabled,
        )
    }

    fn launch(
        &mut self,
        ctx: &egui::Context,
        parent: u64,
        bounds: embed::protocol::Bounds,
        profile: PathBuf,
        url: String,
        policy: embed::protocol::SurfacePolicy,
        offscreen_renderer_enabled: bool,
    ) -> Result<(), String> {
        let (started, receiver) = mpsc::sync_channel(1);
        let (exited, exit_receiver) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let worker_profile = profile.clone();
        let worker_policy = policy.clone();
        let worker_offscreen_renderer_enabled = offscreen_renderer_enabled;
        let worker_name = profile
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("application")
            .to_owned();
        let spawn = thread::Builder::new()
            .name(format!("cef-local-{worker_name}"))
            .spawn(move || {
                let result = (|| {
                    if worker_cancel.load(Ordering::Acquire) {
                        return Err("Démarrage CEF local annulé.".to_owned());
                    }
                    fs::create_dir_all(&worker_profile).map_err(|error| {
                        format!("Profil CEF local indisponible : {error}")
                    })?;
                    let lock = OpenOptions::new()
                        .read(true)
                        .write(true)
                        .create(true)
                        .truncate(false)
                        .open(worker_profile.join("surface.lock"))
                        .map_err(|error| error.to_string())?;
                    match lock.try_lock() {
                        Ok(()) => {}
                        Err(TryLockError::WouldBlock) => {
                            return Err("Le profil CEF local est encore utilisé par sa fermeture précédente.".into());
                        }
                        Err(TryLockError::Error(error)) => return Err(error.to_string()),
                    }
                    if worker_cancel.load(Ordering::Acquire) {
                        drop(lock);
                        return Err("Démarrage CEF local annulé.".to_owned());
                    }
                    match fs::remove_file(worker_profile.join("DevToolsActivePort")) {
                        Ok(()) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                        Err(error) => {
                            drop(lock);
                            return Err(format!("Ancien point CDP du profil CEF local inaccessible : {error}"));
                        }
                    }
                    let (component, mut child, _executable, config_file) =
                        embed::Component::start_for_surface(
                            parent,
                            bounds,
                            worker_profile.clone(),
                            url,
                            worker_policy,
                            worker_offscreen_renderer_enabled,
                        )?;
                    let alive = Arc::clone(&component.alive);
                    let sent = started.send(Ok(component)).is_ok();
                    if !sent {
                        // Dropping the receiver also drops the component and queues Close.
                    }
                    let mut wait_error = None;
                    let exit_detail = loop {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                let code = status
                                    .code()
                                    .map(|code| code.to_string())
                                    .unwrap_or_else(|| "aucun (arrêt par signal)".to_owned());
                                break match wait_error {
                                    Some(error) => format!(
                                        "code de sortie {code}; erreur d’attente précédente: {error}"
                                    ),
                                    None => format!("code de sortie {code}"),
                                };
                            }
                            Ok(None) => thread::sleep(Duration::from_millis(120)),
                            Err(error) => {
                                wait_error.get_or_insert_with(|| error.to_string());
                                thread::sleep(Duration::from_millis(120));
                            }
                        }
                    };
                    drop(lock);
                    drop(config_file);
                    alive.store(false, Ordering::Release);
                    let _ = exited.send(exit_detail);
                    return Ok(());
                })();
                if let Err(error) = result {
                    let _ = started.send(Err(error));
                    let _ = exited.send("échec pendant le démarrage CEF".into());
                }
            });
        if let Err(error) = spawn {
            return Err(format!(
                "Impossible de démarrer la vue CEF locale : {error}"
            ));
        }
        self.profile = Some(profile);
        self.policy = Some(policy);
        self.offscreen_renderer_enabled = offscreen_renderer_enabled;
        self.start_receiver = Some(receiver);
        self.start_cancel = Some(cancel);
        self.exit_receiver = Some(exit_receiver);
        self.error = None;
        ctx.request_repaint_after(Duration::from_millis(100));
        Ok(())
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if let Some(receiver) = self.start_receiver.as_ref() {
            match receiver.try_recv() {
                Ok(Ok(component)) => {
                    self.start_receiver = None;
                    self.start_cancel = None;
                    if self.closing {
                        let _ = component.send(embed::protocol::Command::Close);
                    } else {
                        self.component = Some(component);
                    }
                }
                Ok(Err(error)) => {
                    self.start_receiver = None;
                    self.start_cancel = None;
                    if !self.closing {
                        self.error = Some(error.clone());
                        self.restart_blocked = true;
                        return Err(error);
                    }
                    // Cancellation during startup still owns the exit receiver.
                    // Let the common close path consume it and resume pending work.
                }
                Err(TryRecvError::Disconnected) => {
                    self.start_receiver = None;
                    self.start_cancel = None;
                    if !self.closing {
                        let error =
                            "Le démarrage CEF local s’est arrêté avant sa réponse.".to_owned();
                        self.error = Some(error.clone());
                        self.restart_blocked = true;
                        return Err(error);
                    }
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
        }

        if let Some(component) = self.component.as_mut() {
            if component.process_is_alive() {
                if let Err(error) = component.poll() {
                    self.error = Some(error.clone());
                    return Err(error);
                }
                self.events.extend(component.take_surface_events());
                if self.events.len() > 64 {
                    let excess = self.events.len() - 64;
                    self.events.drain(..excess);
                }
            }
        }

        if let Some(exit_detail) = self.poll_exit() {
            let unexpected_exit = !self.closing;
            self.finish_close();
            if unexpected_exit {
                self.restart_blocked = true;
                self.pending_open = None;
                let error = self.error.get_or_insert_with(|| {
                    format!("Le processus CEF local s’est arrêté de façon inattendue ({exit_detail}). La relance automatique est suspendue.")
                }).clone();
                return Err(error);
            }
            if let Some(pending) = self.pending_open.take() {
                self.launch(
                    ctx,
                    pending.parent,
                    pending.bounds,
                    pending.profile,
                    pending.url,
                    pending.policy,
                    pending.offscreen_renderer_enabled,
                )?;
            }
        } else if self.component.is_some() || self.exit_receiver.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        Ok(())
    }

    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        visible: bool,
        rect: Option<egui::Rect>,
        pixels_per_point: f32,
    ) -> Result<(), String> {
        self.poll(ctx)?;
        let Some(component) = self.component.as_mut() else {
            return Ok(());
        };
        component.sync(
            visible && !self.closing,
            rect,
            pixels_per_point,
            false,
            None,
            None,
        )
    }

    pub fn has_view(&self) -> bool {
        !self.closing && (self.component.is_some() || self.start_receiver.is_some())
    }

    pub fn url(&self) -> Option<&str> {
        let component = self.component.as_ref()?;
        let active = component.active_page_id()?;
        component
            .pages()
            .iter()
            .find(|page| page.id == active)
            .map(|page| page.url.as_str())
    }

    pub fn target_id(&self) -> Option<&str> {
        self.component.as_ref()?.active_target_id()
    }

    pub fn profile(&self) -> Option<&std::path::Path> {
        self.profile.as_deref()
    }

    pub fn failure(&self) -> Option<&str> {
        self.restart_blocked
            .then(|| self.error.as_deref())
            .flatten()
    }

    pub fn ensure_ipc_bridge(&mut self, origin: &str, script: &str) -> Result<(), String> {
        if self.closing {
            return Ok(());
        }
        let (Some(profile), Some(target_id)) =
            (self.profile.clone(), self.target_id().map(str::to_owned))
        else {
            return Ok(());
        };
        if self.bridge.as_ref().is_some_and(|bridge| {
            bridge.target_id == target_id && bridge.origin == origin && bridge.script == script
        }) {
            return Ok(());
        }
        if let Some(bridge) = self.bridge.take() {
            bridge.stop();
        }
        self.bridge = Some(CdpBridge::start(
            profile,
            target_id,
            origin.to_owned(),
            script.to_owned(),
        )?);
        Ok(())
    }

    pub fn take_bridge_events(&mut self) -> Vec<CefBridgeEvent> {
        let events = self
            .bridge
            .as_mut()
            .map(CdpBridge::take_events)
            .unwrap_or_default();
        if events
            .iter()
            .any(|event| matches!(event, CefBridgeEvent::Failed(_)))
        {
            if let Some(bridge) = self.bridge.take() {
                bridge.stop();
            }
        }
        events
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn can_go_back(&self) -> bool {
        self.component
            .as_ref()
            .and_then(|component| {
                component
                    .active_page_id()
                    .and_then(|id| component.navigation_state(id))
            })
            .is_some_and(|(_, can_go_back, _)| can_go_back)
    }

    pub fn can_go_forward(&self) -> bool {
        self.component
            .as_ref()
            .and_then(|component| {
                component
                    .active_page_id()
                    .and_then(|id| component.navigation_state(id))
            })
            .is_some_and(|(_, _, can_go_forward)| can_go_forward)
    }

    pub fn take_events(&mut self) -> Vec<embed::protocol::Event> {
        std::mem::take(&mut self.events)
    }

    pub fn reload(&mut self) -> Result<(), String> {
        let (Some(component), Some(page_id)) = (
            self.component.as_ref(),
            self.component.as_ref().and_then(Component::active_page_id),
        ) else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        component.send(embed::protocol::Command::Reload { page_id })
    }

    pub fn back(&mut self) -> Result<(), String> {
        self.navigate_history(true)
    }

    pub fn forward(&mut self) -> Result<(), String> {
        self.navigate_history(false)
    }

    fn navigate_history(&mut self, back: bool) -> Result<(), String> {
        let Some(component) = self.component.as_ref() else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        let Some(page_id) = component.active_page_id() else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        component.send(if back {
            embed::protocol::Command::Back { page_id }
        } else {
            embed::protocol::Command::Forward { page_id }
        })
    }

    pub fn execute_javascript(&mut self, script: &str) -> Result<(), String> {
        let Some(component) = self.component.as_ref() else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        let Some(page_id) = component.active_page_id() else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        if script.is_empty() || script.len() > embed::protocol::MAX_MESSAGE / 2 {
            return Err("Le script CEF local est trop volumineux.".into());
        }
        component.send(embed::protocol::Command::ExecuteJavaScript {
            page_id,
            script: script.to_owned(),
        })
    }

    pub fn set_offscreen_renderer_authorization(
        &self,
        request_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        url: Option<String>,
    ) -> Result<(), String> {
        if !self.offscreen_renderer_enabled {
            return Err("Cette surface CEF n’est pas le moteur windowless CanvasRenderer.".into());
        }
        let component = self
            .component
            .as_ref()
            .ok_or("La surface CEF CanvasRenderer n’est pas encore prête.")?;
        component.send(embed::protocol::Command::SetOffscreenRendererAuthorization {
            request_id: request_id.to_owned(),
            lease_id: lease_id.to_owned(),
            owner_run_id: owner_run_id.to_owned(),
            url,
        })
    }

    pub fn close(&mut self) {
        // Explicit teardown (project change or retry) releases the failure latch.
        self.restart_blocked = false;
        self.error = None;
        if self.component.is_none() && self.start_receiver.is_none() && self.exit_receiver.is_none()
        {
            self.finish_close();
            return;
        }
        self.closing = true;
        if let Some(bridge) = self.bridge.take() {
            bridge.stop();
        }
        if let Some(cancel) = &self.start_cancel {
            cancel.store(true, Ordering::Release);
        }
        if let Some(component) = &self.component {
            let _ = component.send(embed::protocol::Command::Close);
        }
    }

    fn poll_exit(&mut self) -> Option<String> {
        let receiver = self.exit_receiver.as_ref()?;
        match receiver.try_recv() {
            Ok(detail) => Some(detail),
            Err(TryRecvError::Disconnected) => Some("statut de sortie indisponible".to_owned()),
            Err(TryRecvError::Empty) => None,
        }
    }

    pub fn hide(&mut self) {
        if let Some(component) = self.component.as_mut() {
            let _ = component.sync(false, None, 1.0, false, None, None);
        }
    }

    fn finish_close(&mut self) {
        if let Some(bridge) = self.bridge.take() {
            bridge.stop();
        }
        self.component = None;
        self.start_receiver = None;
        self.start_cancel = None;
        self.exit_receiver = None;
        self.profile = None;
        self.policy = None;
        self.offscreen_renderer_enabled = false;
        self.closing = false;
    }
}

impl Drop for CefLocalSurface {
    fn drop(&mut self) {
        self.close();
    }
}

#[derive(Clone, Debug)]
pub(crate) enum CefBridgeEvent {
    Connected,
    Message { url: String, body: String },
    Failed(String),
}

struct CdpBridge {
    target_id: String,
    origin: String,
    script: String,
    cancel: Arc<AtomicBool>,
    receiver: Receiver<CefBridgeEvent>,
}

impl CdpBridge {
    fn start(
        profile: PathBuf,
        target_id: String,
        origin: String,
        script: String,
    ) -> Result<Self, String> {
        let (sender, receiver) = mpsc::sync_channel(64);
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let worker_profile = profile;
        let worker_target = target_id.clone();
        let worker_origin = origin.clone();
        let worker_script = script.clone();
        thread::Builder::new()
            .name("cef-tools-ipc".to_owned())
            .spawn(move || {
                if let Err(error) = run_cdp_bridge(
                    &worker_profile,
                    &worker_target,
                    &worker_origin,
                    &worker_script,
                    &worker_cancel,
                    &sender,
                ) {
                    if !worker_cancel.load(Ordering::Acquire) {
                        let _ = sender.try_send(CefBridgeEvent::Failed(error));
                    }
                }
            })
            .map_err(|error| format!("Impossible de démarrer le pont CDP Tools : {error}"))?;
        Ok(Self {
            target_id,
            origin,
            script,
            cancel,
            receiver,
        })
    }

    fn take_events(&mut self) -> Vec<CefBridgeEvent> {
        self.receiver.try_iter().take(64).collect()
    }

    fn stop(self) {
        self.cancel.store(true, Ordering::Release);
    }
}

fn run_cdp_bridge(
    profile: &std::path::Path,
    target_id: &str,
    expected_origin: &str,
    script: &str,
    cancel: &AtomicBool,
    sender: &SyncSender<CefBridgeEvent>,
) -> Result<(), String> {
    let started = std::time::Instant::now();
    let mut client = loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let connected = super::cdp::endpoint(profile)
            .and_then(|endpoint| super::cdp::Client::connect(&endpoint));
        match connected {
            Ok(client) => break client,
            Err(_) if started.elapsed() < Duration::from_secs(90) => {
                thread::sleep(Duration::from_millis(150));
            }
            Err(error) => return Err(error),
        }
    };

    let attached = loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        match client.call(
            "Target.getTargetInfo",
            serde_json::json!({"targetId": target_id}),
        ) {
            Ok(info) => {
                let url = info["targetInfo"]["url"]
                    .as_str()
                    .ok_or("La cible CEF Tools n’expose pas son origine.")?;
                let parsed = url::Url::parse(url)
                    .map_err(|_| "La cible CEF Tools expose une URL invalide.")?;
                if parsed.origin().ascii_serialization() != expected_origin
                    || !matches!(parsed.path(), "/tools" | "/tools/")
                {
                    return Err("Le pont CDP Tools a refusé une origine inattendue.".into());
                }
                let attached = client.call(
                    "Target.attachToTarget",
                    serde_json::json!({"targetId": target_id, "flatten": true}),
                )?;
                break attached["sessionId"]
                    .as_str()
                    .filter(|session| !session.is_empty() && session.len() <= 128)
                    .ok_or("La session CDP Tools est invalide.")?
                    .to_owned();
            }
            Err(_) if started.elapsed() < Duration::from_secs(90) => {
                thread::sleep(Duration::from_millis(150));
            }
            Err(error) => return Err(error),
        }
    };

    client.call_in_session("Runtime.enable", serde_json::json!({}), Some(&attached))?;
    client.call_in_session(
        "Runtime.addBinding",
        serde_json::json!({"name": "trackContentPostMessage"}),
        Some(&attached),
    )?;
    client.call_in_session("Page.enable", serde_json::json!({}), Some(&attached))?;
    let frame_tree =
        client.call_in_session("Page.getFrameTree", serde_json::json!({}), Some(&attached))?;
    let mut frame_urls = frame_urls_from_tree(&frame_tree);
    client.call_in_session(
        "Page.addScriptToEvaluateOnNewDocument",
        serde_json::json!({"source": script}),
        Some(&attached),
    )?;
    client.call_in_session(
        "Runtime.evaluate",
        serde_json::json!({"expression": script, "returnByValue": false}),
        Some(&attached),
    )?;
    let _ = sender.try_send(CefBridgeEvent::Connected);

    let mut execution_frames = std::collections::HashMap::<i64, String>::new();
    while !cancel.load(Ordering::Acquire) {
        let Some(event) = client.next_event()? else {
            continue;
        };
        if event["sessionId"].as_str() != Some(&attached) {
            continue;
        }
        match event["method"].as_str() {
            Some("Page.frameNavigated") => {
                if let (Some(id), Some(url)) = (
                    event["params"]["frame"]["id"].as_str(),
                    event["params"]["frame"]["url"].as_str(),
                ) {
                    frame_urls.insert(id.to_owned(), url.to_owned());
                }
            }
            Some("Page.frameDetached") => {
                if let Some(id) = event["params"]["frameId"].as_str() {
                    frame_urls.remove(id);
                    execution_frames.retain(|_, frame_id| frame_id != id);
                }
            }
            Some("Runtime.executionContextCreated") => {
                let context = &event["params"]["context"];
                if let (Some(id), Some(frame_id)) = (
                    context["id"].as_i64(),
                    context["auxData"]["frameId"].as_str(),
                ) {
                    execution_frames.insert(id, frame_id.to_owned());
                }
            }
            Some("Runtime.executionContextDestroyed") => {
                if let Some(id) = event["params"]["executionContextId"].as_i64() {
                    execution_frames.remove(&id);
                }
            }
            Some("Runtime.executionContextsCleared") => execution_frames.clear(),
            Some("Runtime.bindingCalled")
                if event["params"]["name"].as_str() == Some("trackContentPostMessage") =>
            {
                let Some(context_id) = event["params"]["executionContextId"].as_i64() else {
                    continue;
                };
                let Some(frame_id) = execution_frames.get(&context_id) else {
                    continue;
                };
                let Some(url) = frame_urls.get(frame_id) else {
                    continue;
                };
                let Ok(parsed_url) = url::Url::parse(url) else {
                    continue;
                };
                if parsed_url.origin().ascii_serialization() != expected_origin
                    || !matches!(parsed_url.path(), "/tools" | "/tools/")
                {
                    continue;
                }
                let Some(body) = event["params"]["payload"]
                    .as_str()
                    .filter(|body| body.len() <= 4096)
                else {
                    continue;
                };
                match sender.try_send(CefBridgeEvent::Message {
                    url: url.clone(),
                    body: body.to_owned(),
                }) {
                    Ok(()) | Err(TrySendError::Full(_)) => {}
                    Err(TrySendError::Disconnected(_)) => return Ok(()),
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn frame_urls_from_tree(tree: &serde_json::Value) -> std::collections::HashMap<String, String> {
    fn collect(
        node: &serde_json::Value,
        frame_urls: &mut std::collections::HashMap<String, String>,
    ) {
        if let (Some(id), Some(url)) = (
            node.pointer("/frame/id")
                .and_then(serde_json::Value::as_str),
            node.pointer("/frame/url")
                .and_then(serde_json::Value::as_str),
        ) {
            frame_urls.insert(id.to_owned(), url.to_owned());
        }
        if let Some(children) = node
            .get("childFrames")
            .and_then(serde_json::Value::as_array)
        {
            for child in children {
                collect(child, frame_urls);
            }
        }
    }

    let mut frame_urls = std::collections::HashMap::new();
    if let Some(frame_tree) = tree.get("frameTree") {
        collect(frame_tree, &mut frame_urls);
    }
    frame_urls
}

#[cfg(test)]
mod lifecycle_tests {
    use super::CefLocalSurface;
    use std::sync::mpsc;

    #[test]
    fn closing_an_unused_surface_does_not_wait_for_a_nonexistent_process() {
        let mut surface = CefLocalSurface::default();
        surface.close();
        assert!(!surface.closing);
        surface.close();
        assert!(!surface.closing);
        assert!(!surface.has_view());
    }

    #[test]
    fn unexpected_exit_stays_failed_across_frame_polls_until_explicit_teardown() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut surface = CefLocalSurface::default();
        surface.exit_receiver = Some(receiver);
        sender.send("code de test".into()).unwrap();
        let ctx = eframe::egui::Context::default();
        assert!(surface.poll(&ctx).is_err());
        for _ in 0..100 {
            surface.poll(&ctx).unwrap();
            assert!(surface.restart_blocked);
            assert!(surface.failure().is_some());
            assert!(!surface.has_view());
        }
        surface.close();
        assert!(!surface.restart_blocked);
        assert!(surface.failure().is_none());
    }

    #[test]
    fn requested_close_does_not_turn_into_a_crash_or_restart_block() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut surface = CefLocalSurface::default();
        surface.exit_receiver = Some(receiver);
        surface.close();
        sender.send("code de test".into()).unwrap();
        surface.poll(&eframe::egui::Context::default()).unwrap();
        assert!(!surface.closing);
        assert!(!surface.restart_blocked);
        assert!(surface.failure().is_none());
    }

    #[test]
    fn cancelled_startup_finishes_without_consuming_the_exit_signal_twice() {
        let (started, receiver) = mpsc::sync_channel(1);
        let (exited, exit_receiver) = mpsc::sync_channel(1);
        let mut surface = CefLocalSurface::default();
        surface.start_receiver = Some(receiver);
        surface.exit_receiver = Some(exit_receiver);
        surface.close();
        started.send(Err("Démarrage annulé".to_owned())).unwrap();
        exited.send("démarrage annulé".into()).unwrap();
        surface.poll(&eframe::egui::Context::default()).unwrap();
        assert!(!surface.closing);
        assert!(surface.exit_receiver.is_none());
        assert!(surface.failure().is_none());
    }
}

#[cfg(test)]
mod cdp_frame_tree_tests {
    use super::frame_urls_from_tree;
    use serde_json::json;

    #[test]
    fn frame_tree_seeds_main_and_nested_child_urls() {
        let tree = json!({
            "frameTree": {
                "frame": {"id": "main", "url": "http://127.0.0.1:3100/tools"},
                "childFrames": [{
                    "frame": {"id": "child", "url": "http://127.0.0.1:3100/tools/embed"},
                    "childFrames": [{
                        "frame": {"id": "nested", "url": "http://127.0.0.1:3100/tools/nested"}
                    }]
                }]
            }
        });

        let frame_urls = frame_urls_from_tree(&tree);
        assert_eq!(
            frame_urls.get("main").map(String::as_str),
            Some("http://127.0.0.1:3100/tools")
        );
        assert_eq!(
            frame_urls.get("child").map(String::as_str),
            Some("http://127.0.0.1:3100/tools/embed")
        );
        assert_eq!(
            frame_urls.get("nested").map(String::as_str),
            Some("http://127.0.0.1:3100/tools/nested")
        );
    }

    #[test]
    fn frame_tree_without_frame_tree_returns_an_empty_map() {
        assert!(frame_urls_from_tree(&json!({})).is_empty());
    }
}
