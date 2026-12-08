//! Embedded access to the user's local HyperFrames Studio server.

use eframe::egui;
#[cfg(windows)]
#[path = "hyperframes_studio/startup.rs"]
mod startup;
#[cfg(windows)]
use crate::terminal::{ManagedProcessHandle, Workspace as TerminalWorkspace};
#[cfg(windows)]
use std::collections::HashMap;

#[cfg(windows)]
#[derive(Clone)]
struct OwnedPreview {
    handle: ManagedProcessHandle,
    outcome: startup::StartOutcome,
}

#[cfg(windows)]
pub struct Workspace {
    project_id: String,
    endpoint: Option<startup::StartOutcome>,
    auto_open_pending: bool,
    create_requested: bool,
    overlay_open: bool,
    current_url: String,
    connected: bool,
    attempted: bool,
    checking: bool,
    error: Option<String>,
    notice: Option<String>,
    notice_is_error: bool,
    pending_browser_error_feedback: Vec<String>,
    refresh_requested: bool,
    start_requested: Option<String>,
    starting: bool,
    start_receiver: Option<std::sync::mpsc::Receiver<Result<startup::PreparedStart, String>>>,
    back_requested: bool,
    forward_requested: bool,
    can_go_back: bool,
    can_go_forward: bool,
    #[cfg(windows)]
    needs_probe: bool,
    #[cfg(windows)]
    retry_probe_until_ready: bool,
    #[cfg(windows)]
    refresh_after_probe: bool,
    #[cfg(windows)]
    probe_receiver: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    #[cfg(windows)]
    owned_previews: HashMap<(String, u16), OwnedPreview>,
    #[cfg(windows)]
    event_tx: std::sync::mpsc::Sender<BrowserEvent>,
    #[cfg(windows)]
    event_rx: std::sync::mpsc::Receiver<BrowserEvent>,
}

#[cfg(windows)]
impl Default for Workspace {
    fn default() -> Self {
        #[cfg(windows)]
        let (event_tx, event_rx) = std::sync::mpsc::channel();

        Self {
            project_id: String::new(),
            endpoint: None,
            auto_open_pending: false,
            create_requested: true,
            overlay_open: false,
            current_url: String::new(),
            connected: false,
            attempted: false,
            checking: false,
            error: None,
            notice: None,
            notice_is_error: false,
            pending_browser_error_feedback: Vec::new(),
            refresh_requested: false,
            start_requested: None,
            starting: false,
            start_receiver: None,
            back_requested: false,
            forward_requested: false,
            can_go_back: false,
            can_go_forward: false,
            #[cfg(windows)]
            needs_probe: true,
            #[cfg(windows)]
            retry_probe_until_ready: false,
            #[cfg(windows)]
            refresh_after_probe: false,
            #[cfg(windows)]
            probe_receiver: None,
            #[cfg(windows)]
            owned_previews: HashMap::new(),
            #[cfg(windows)]
            event_tx,
            #[cfg(windows)]
            event_rx,
        }
    }
}

#[cfg(windows)]
impl Workspace {
    pub fn is_ready_for_viewport(&self) -> bool {
        self.connected && self.error.is_none()
    }

    pub fn snapshot(&self) -> serde_json::Value {
        let status_badge = if self.starting {
            "starting"
        } else if self.checking {
            "checking"
        } else if self.connected && self.error.is_none() {
            "connected"
        } else if self.connected {
            "retry"
        } else if self.attempted {
            "offline"
        } else {
            "waiting"
        };
        serde_json::json!({
            "projectId": self.project_id,
            "starting": self.starting,
            "checking": self.checking,
            "connected": self.connected,
            "attempted": self.attempted,
            "currentUrl": self.current_url,
            "canGoBack": self.can_go_back,
            "canGoForward": self.can_go_forward,
            "notice": self.notice,
            "noticeIsError": self.notice_is_error,
            "error": self.error,
            "statusBadge": status_badge,
            "windowsSupported": cfg!(windows)
        })
    }

    pub fn execute_start(&mut self, project_id: &str) {
        if project_id.is_empty() || self.starting || self.checking {
            return;
        }
        self.start_requested = Some(project_id.to_owned());
        self.create_requested = true;
    }

    pub fn execute_reload(&mut self) {
        if !self.starting && !self.checking {
            self.refresh_requested = true;
        }
    }

    pub fn execute_back(&mut self) {
        if self.can_go_back && !self.starting && !self.checking {
            self.back_requested = true;
        }
    }

    pub fn execute_forward(&mut self) {
        if self.can_go_forward && !self.starting && !self.checking {
            self.forward_requested = true;
        }
    }

    pub fn readiness(&self) -> serde_json::Value {
        serde_json::json!({
            "project_id": self.project_id, "starting": self.starting,
            "checking": self.checking, "connected": self.connected,
            "url": self.current_url, "error": self.error
        })
    }

    fn set_error(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    fn set_notice(&mut self, message: impl Into<String>, is_error: bool) {
        let message = message.into();
        if is_error
            && (!self.notice_is_error || self.notice.as_deref() != Some(message.as_str()))
            && !self
                .pending_browser_error_feedback
                .iter()
                .any(|existing| existing == &message)
        {
            self.pending_browser_error_feedback.push(message.clone());
        }
        self.notice = Some(message);
        self.notice_is_error = is_error;
    }

    pub fn take_browser_error_feedback(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_browser_error_feedback)
    }

    /// Returns the active workspace error. Transient notices remain event feedback.
    pub fn current_browser_state_errors(&self) -> Vec<String> {
        self.error.iter().cloned().collect()
    }

    pub fn set_overlay_open(&mut self, open: bool) {
        self.overlay_open = open;
    }

    pub fn stop_owned_previews(&mut self) {
        for preview in self.owned_previews.values() {
            let _ = preview.handle.stop();
        }
        self.owned_previews.clear();
    }

    fn update_current_url(&mut self) {
        let Some(endpoint) = self.endpoint.as_ref() else {
            return;
        };
        let Some(project_name) = endpoint.project_name.as_deref() else {
            return;
        };
        let mut url = url::Url::parse(&format!("http://localhost:{}/", endpoint.port))
            .expect("A local URL with a u16 port is valid");
        url.set_fragment(Some(&format!("project/{project_name}")));
        self.current_url = url.to_string();
    }

    pub fn set_active_project(
        &mut self,
        project_id: &str,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        if self.project_id == project_id {
            return;
        }
        host.close_cef(crate::webview_host::Surface::HyperframesStudio);
        self.project_id = project_id.to_owned();
        self.endpoint = None;
        self.current_url.clear();
        self.connected = false;
        self.checking = false;
        self.starting = false;
        self.start_receiver = None;
        self.probe_receiver = None;
        self.start_requested = None;
        self.auto_open_pending = !project_id.is_empty();
        self.needs_probe = false;
        self.retry_probe_until_ready = false;
        self.error = None;
        if self.notice_is_error {
            self.notice = None;
            self.notice_is_error = false;
        }
        self.can_go_back = false;
        self.can_go_forward = false;
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        active_project_id: &str,
        use_shared_error_feedback: bool,
    ) -> Option<egui::Rect> {
        let mut refresh = false;
        let starting = self.starting;
        let busy = self.checking || starting;
        ui.horizontal_wrapped(|ui| {
            ui.heading("HyperFrames Studio");
            ui.add_space(8.0);
            let (label, color) = if starting {
                ("DÉMARRAGE…", egui::Color32::from_rgb(37, 99, 235))
            } else if self.checking {
                ("VÉRIFICATION…", egui::Color32::from_rgb(37, 99, 235))
            } else if self.connected && self.error.is_none() {
                ("CONNECTÉ", egui::Color32::from_rgb(34, 120, 72))
            } else if self.connected {
                ("À RÉESSAYER", egui::Color32::from_rgb(194, 65, 12))
            } else if self.attempted {
                ("HORS LIGNE", egui::Color32::from_rgb(194, 65, 12))
            } else {
                ("EN ATTENTE", egui::Color32::from_rgb(100, 116, 139))
            };
            egui::Frame::new()
                .fill(color.gamma_multiply(0.12))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(label).strong().color(color).size(11.0));
                });
            ui.add_space(10.0);
            ui.monospace(&self.current_url);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let start_label = if starting {
                    "Démarrage…"
                } else {
                    "Réessayer"
                };
                let start_enabled = !busy
                    && !active_project_id.trim().is_empty()
                    && !(self.connected && self.error.is_none());
                let start_hint = if active_project_id.trim().is_empty() {
                    "Sélectionne un projet actif avant de démarrer."
                } else if self.connected && self.error.is_none() {
                    "HyperFrames Studio répond déjà."
                } else {
                    "Créer l’espace HyperFrames manquant et lancer le service local."
                };
                if ui
                    .add_enabled(
                        start_enabled,
                        egui::Button::new(start_label).min_size(egui::vec2(120.0, 30.0)),
                    )
                    .on_hover_text(start_hint)
                    .clicked()
                {
                    self.start_requested = Some(active_project_id.to_owned());
                    self.create_requested = true;
                }

                let reload = ui
                    .add_enabled(
                        !busy,
                        egui::Button::new("↻").min_size(egui::vec2(34.0, 30.0)),
                    )
                    .on_hover_text("Rafraîchir la page");
                if reload.clicked() {
                    refresh = true;
                }

                ui.separator();

                let forward = ui
                    .add_enabled(
                        self.can_go_forward && !busy,
                        egui::Button::new("->").min_size(egui::vec2(38.0, 30.0)),
                    )
                    .on_hover_text("Suivant");
                if forward.clicked() {
                    self.forward_requested = true;
                }

                let back = ui
                    .add_enabled(
                        self.can_go_back && !busy,
                        egui::Button::new("<-").min_size(egui::vec2(38.0, 30.0)),
                    )
                    .on_hover_text("Précédent");
                if back.clicked() {
                    self.back_requested = true;
                }
            });
        });
        if refresh {
            self.refresh_requested = true;
        }
        ui.separator();
        if let Some(notice) = &self.notice
            && (!use_shared_error_feedback || !self.notice_is_error)
        {
            ui.small(notice);
        }

        let available = ui.available_size_before_wrap();
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(available.x.max(1.0), available.y.max(1.0)),
            egui::Sense::hover(),
        );
        if self.connected && self.error.is_none() {
            return Some(rect);
        }

        let painter = ui.painter_at(rect);
        let card_width = 440.0_f32.min((rect.width() - 32.0).max(260.0));
        let card_height = 272.0_f32.min((rect.height() - 32.0).max(220.0));
        let card = egui::Rect::from_center_size(rect.center(), egui::vec2(card_width, card_height));
        painter.rect_filled(card, egui::CornerRadius::same(12), ui.visuals().window_fill);
        painter.rect_stroke(
            card,
            egui::CornerRadius::same(12),
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let center = card.center();
        if self.checking {
            painter.circle_filled(
                egui::pos2(center.x, card.top() + 56.0),
                28.0,
                egui::Color32::from_rgb(219, 234, 254),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 56.0),
                egui::Align2::CENTER_CENTER,
                "…",
                egui::FontId::proportional(24.0),
                egui::Color32::from_rgb(37, 99, 235),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 112.0),
                egui::Align2::CENTER_CENTER,
                "Connexion à HyperFrames Studio",
                egui::FontId::proportional(18.0),
                ui.visuals().text_color(),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 148.0),
                egui::Align2::CENTER_CENTER,
                &self.current_url,
                egui::FontId::monospace(13.0),
                ui.visuals().weak_text_color(),
            );
        } else {
            let headline = if starting {
                "Préparation de l’espace HyperFrames Studio"
            } else if self.connected {
                "La vue CEF n’a pas pu s’ouvrir"
            } else if self.attempted {
                "HyperFrames Studio est hors ligne"
            } else {
                "HyperFrames Studio va s’ouvrir ici"
            };
            painter.circle_filled(
                egui::pos2(center.x, card.top() + 56.0),
                28.0,
                egui::Color32::from_rgb(255, 237, 225),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 56.0),
                egui::Align2::CENTER_CENTER,
                "×",
                egui::FontId::proportional(26.0),
                egui::Color32::from_rgb(194, 65, 12),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 112.0),
                egui::Align2::CENTER_CENTER,
                headline,
                egui::FontId::proportional(18.0),
                ui.visuals().text_color(),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 150.0),
                egui::Align2::CENTER_CENTER,
                &self.current_url,
                egui::FontId::monospace(13.0),
                ui.visuals().weak_text_color(),
            );
            painter.text(
                egui::pos2(center.x, card.top() + 192.0),
                egui::Align2::CENTER_CENTER,
                if starting {
                    "Préparation de l’espace et lancement du service…"
                } else if active_project_id.trim().is_empty() {
                    "Sélectionne un projet actif pour démarrer."
                } else {
                    "La préparation automatique a échoué; consulte le diagnostic."
                },
                egui::FontId::proportional(13.0),
                ui.visuals().weak_text_color(),
            );
        }
        if !use_shared_error_feedback && let Some(error) = &self.error {
            painter.text(
                egui::pos2(center.x, card.bottom() - 18.0),
                egui::Align2::CENTER_CENTER,
                error,
                egui::FontId::proportional(11.0),
                crate::ui_theme::error(ui),
            );
        }
        None
    }

    #[cfg(windows)]
    pub fn sync_browser(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        visible: bool,
        rect: Option<egui::Rect>,
        terminal: &mut TerminalWorkspace,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        self.poll_cef_events(host);
        self.poll_browser_events();
        if self.auto_open_pending {
            self.auto_open_pending = false;
            if self.start_requested.is_none() && !self.starting {
                self.start_requested = Some(self.project_id.clone());
                self.create_requested = true;
            }
        }
        self.poll_start(ctx, terminal);
        self.start_requested_work();

        if self.refresh_requested {
            self.refresh_requested = false;
            self.retry_probe_until_ready = false;
            if host
                .cef_failure(crate::webview_host::Surface::HyperframesStudio)
                .is_some()
            {
                host.close_cef(crate::webview_host::Surface::HyperframesStudio);
            }
            self.refresh_after_probe = true;
            self.needs_probe = true;
        }
        if self.needs_probe
            && self.endpoint.is_some()
            && self.probe_receiver.is_none()
            && !self.starting
        {
            self.start_probe();
        }
        self.poll_probe(ctx, visible, host);

        if let Some(error) = host.cef_failure(crate::webview_host::Surface::HyperframesStudio) {
            self.set_error(error.to_owned());
        }

        if self.connected
            && self.error.is_none()
            && !self.checking
            && !host.has_view(crate::webview_host::Surface::HyperframesStudio)
        {
            let bounds = rect.unwrap_or_else(|| ctx.content_rect());
            if let Err(error) = self.open(ctx, frame, bounds, host) {
                self.set_error(error);
            }
        }

        let surface = crate::webview_host::Surface::HyperframesStudio;
        if host.has_view(surface) {
            if visible
                && self.is_ready_for_viewport()
                && let Err(error) = host.activate_cef(surface)
            {
                self.set_error(error);
            }
            if self.back_requested {
                self.back_requested = false;
                if host.can_go_back(surface)
                    && let Err(error) = host.navigate_back(surface)
                {
                    self.set_notice(
                        format!("La page précédente n’a pas pu être ouverte : {error}"),
                        true,
                    );
                }
            }
            if self.forward_requested {
                self.forward_requested = false;
                if host.can_go_forward(surface)
                    && let Err(error) = host.navigate_forward(surface)
                {
                    self.set_notice(
                        format!("La page suivante n’a pas pu être ouverte : {error}"),
                        true,
                    );
                }
            }
            if let Err(error) = host.sync_cef(
                surface,
                ctx,
                visible && !self.overlay_open && rect.is_some() && self.is_ready_for_viewport(),
                rect,
                ctx.pixels_per_point(),
            ) {
                self.set_notice(
                    format!("La vue HyperFrames CEF n’a pas pu être ajustée : {error}"),
                    true,
                );
            }
            if let Some(url) = host.url(surface)
                && self
                    .endpoint
                    .as_ref()
                    .is_some_and(|endpoint| studio_navigation_allowed(&url, endpoint.port))
            {
                self.current_url = url;
            }
            self.can_go_back = host.can_go_back(surface);
            self.can_go_forward = host.can_go_forward(surface);
        } else {
            self.can_go_back = false;
            self.can_go_forward = false;
        }

        if self.checking || self.starting {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        self.poll_cef_events(host);
        self.poll_browser_events();
    }

    #[cfg(windows)]
    fn start_requested_work(&mut self) {
        let Some(project_id) = self.start_requested.take() else {
            return;
        };
        if self.start_receiver.is_some() || self.starting {
            return;
        }

        self.owned_previews.retain(|(owner, _), preview| {
            owner != &project_id || preview.handle.exit_code().is_none()
        });
        if let Some(preview) = self
            .owned_previews
            .iter()
            .find(|((owner, _), _)| owner == &project_id)
            .map(|(_, preview)| preview.clone())
        {
            self.starting = false;
            self.attempted = true;
            self.connected = false;
            self.checking = false;
            self.error = None;
            self.can_go_back = false;
            self.can_go_forward = false;
            self.endpoint = Some(preview.outcome);
            self.update_current_url();
            self.retry_probe_until_ready = self
                .endpoint
                .as_ref()
                .is_some_and(|endpoint| endpoint.project_name.is_none());
            self.needs_probe = true;
            return;
        }

        self.starting = true;
        let create = self.create_requested;
        self.needs_probe = false;
        self.retry_probe_until_ready = false;
        self.attempted = true;
        self.connected = false;
        self.error = None;
        self.can_go_back = false;
        self.can_go_forward = false;

        let (sender, receiver) = std::sync::mpsc::channel();
        self.start_receiver = Some(receiver);
        if let Err(error) = std::thread::Builder::new()
            .name("hyperframes-studio-start".to_owned())
            .spawn(move || {
                let _ = sender.send(startup::prepare_hyperframes_studio(&project_id, create));
            })
        {
            self.start_receiver = None;
            self.starting = false;
            self.set_error(format!("Impossible de lancer HyperFrames Studio : {error}"));
        }
    }

    #[cfg(windows)]
    fn poll_start(&mut self, ctx: &egui::Context, terminal: &mut TerminalWorkspace) {
        let result = self
            .start_receiver
            .as_ref()
            .and_then(|receiver| match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(
                    "Le démarrage de HyperFrames Studio s’est arrêté avant sa réponse.".to_owned(),
                )),
            });
        let Some(result) = result else {
            if self.starting {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
            return;
        };

        self.start_receiver = None;
        self.starting = false;
        match result {
            Ok(mut prepared) => {
                if let Some(spec) = prepared.process.take() {
                    match terminal.start_managed_process_tab(ctx, spec) {
                        Ok(handle) => {
                            let key = (prepared.project_id.clone(), prepared.outcome.port);
                            self.owned_previews.insert(
                                key,
                                OwnedPreview {
                                    handle,
                                    outcome: prepared.outcome.clone(),
                                },
                            );
                            // start_managed_process_tab returns after the PTY child was spawned.
                            prepared.release_startup_locks();
                            self.current_url.clear();
                            self.endpoint = Some(prepared.outcome);
                            self.connected = false;
                            self.retry_probe_until_ready = true;
                            self.needs_probe = true;
                        }
                        Err(error) => {
                            prepared.release_startup_locks();
                            self.connected = false;
                            self.set_error(format!(
                                "Impossible de démarrer HyperFrames Studio dans le terminal intégré : {error}"
                            ));
                            self.can_go_back = false;
                            self.can_go_forward = false;
                            return;
                        }
                    }
                } else {
                    self.endpoint = Some(prepared.outcome);
                    self.update_current_url();
                    self.connected = true;
                    self.needs_probe = false;
                }
                self.error = None;
            }
            Err(error) => {
                self.connected = false;
                self.set_error(error);
                self.can_go_back = false;
                self.can_go_forward = false;
            }
        }
    }

    #[cfg(windows)]
    fn start_probe(&mut self) {
        let Some(endpoint) = self.endpoint.clone() else {
            return;
        };
        self.needs_probe = false;
        self.attempted = true;
        self.checking = true;
        self.error = None;
        let retry_until_ready = std::mem::take(&mut self.retry_probe_until_ready);
        let managed_handle = self
            .owned_previews
            .get(&(self.project_id.clone(), endpoint.port))
            .map(|preview| preview.handle.clone());
        let (sender, receiver) = std::sync::mpsc::channel();
        self.probe_receiver = Some(receiver);
        std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                match startup::probe_project(&endpoint) {
                    Ok(project_name) => {
                        let _ = sender.send(Ok(project_name));
                        return;
                    }
                    Err(error) => {
                        let can_retry = retry_until_ready
                            && startup::probe_error_is_transient(&error)
                            && managed_handle
                                .as_ref()
                                .is_some_and(|handle| handle.exit_code().is_none())
                            && std::time::Instant::now() < deadline;
                        if !can_retry {
                            let _ = sender.send(Err(error));
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                }
            }
        });
    }

    #[cfg(windows)]
    fn poll_probe(
        &mut self,
        ctx: &egui::Context,
        visible: bool,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        let result = self
            .probe_receiver
            .as_ref()
            .and_then(|receiver| match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(
                    "La vérification de HyperFrames Studio s’est arrêtée avant sa réponse."
                        .to_owned(),
                )),
            });
        let Some(result) = result else {
            if self.checking {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
            return;
        };
        self.probe_receiver = None;
        self.checking = false;
        match result {
            Ok(project_name) => {
                if let Some(endpoint) = self.endpoint.as_mut() {
                    endpoint.project_name = Some(project_name.clone());
                    if let Some(preview) = self
                        .owned_previews
                        .get_mut(&(self.project_id.clone(), endpoint.port))
                    {
                        preview.outcome.project_name = Some(project_name);
                    }
                }
                self.update_current_url();
                self.connected = true;
                self.error = None;
                if self.refresh_after_probe
                    && visible
                    && host.has_view(crate::webview_host::Surface::HyperframesStudio)
                    && let Err(error) =
                        host.reload(crate::webview_host::Surface::HyperframesStudio)
                {
                    self.set_notice(
                        format!("HyperFrames Studio n’a pas pu être rechargé : {error}"),
                        true,
                    );
                }
                self.refresh_after_probe = false;
            }
            Err(error) => {
                self.connected = false;
                self.set_error(error);
                self.refresh_after_probe = false;
                host.close_cef(crate::webview_host::Surface::HyperframesStudio);
            }
        }
    }

    #[cfg(windows)]
    fn open(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        rect: egui::Rect,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Result<(), String> {
        let desktop_root = crate::desktop_data::root()?;
        let downloads = desktop_root.join("hyperframes-studio-downloads");
        let port = self
            .endpoint
            .as_ref()
            .ok_or("Aucun espace HyperFrames lié au projet actif.")?
            .port;
        let origins = vec![
            format!("http://localhost:{port}"),
            format!("http://127.0.0.1:{port}"),
        ];
        let policy = crate::sites::CefSurfacePolicy {
            navigation_origins: Some(origins.clone()),
            download_directory: downloads,
            allowed_download_extensions: [
                "csv", "html", "jpeg", "jpg", "json", "m4a", "mp3", "mp4", "ogg", "png", "srt",
                "svg", "txt", "vtt", "wav", "webm", "zip",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            filename_prefix: "hyperframes".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: Some(origins),
        };
        host.prepare_cef(
            ctx,
            frame,
            crate::webview_host::Surface::HyperframesStudio,
            rect,
            ctx.pixels_per_point(),
            "hyperframes-studio-cef-profile",
            self.current_url.clone(),
            policy,
        )?;
        Ok(())
    }

    #[cfg(windows)]
    fn poll_browser_events(&mut self) {
        while let Ok(event) = self.event_rx.try_recv() {
            let (message, is_error) = match event {
                BrowserEvent::NavigationBlocked => (
                    "Navigation bloquée : HyperFrames Studio reste limité au serveur du projet actif.".into(),
                    true,
                ),
                BrowserEvent::PopupBlocked => (
                    "Fenêtre secondaire bloquée dans HyperFrames Studio.".into(),
                    true,
                ),
                BrowserEvent::DownloadStarted(filename) => {
                    (format!("Export en cours : {filename}."), false)
                }
                BrowserEvent::DownloadBlocked => (
                    "Export refusé : source ou format de fichier non pris en charge.".into(),
                    true,
                ),
                BrowserEvent::DownloadCompleted(filename, success) => (
                    format!(
                        "Export HyperFrames Studio {} : {}.",
                        if success { "terminé" } else { "interrompu" },
                        if filename.is_empty() {
                            "fichier inconnu"
                        } else {
                            &filename
                        }
                    ),
                    !success,
                ),
            };
            self.set_notice(message, is_error);
        }
    }

    #[cfg(windows)]
    fn poll_cef_events(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        for event in host.take_cef_events(crate::webview_host::Surface::HyperframesStudio) {
            let event = match event {
                crate::sites::CefSurfaceEvent::NavigationBlocked { .. } => {
                    Some(BrowserEvent::NavigationBlocked)
                }
                crate::sites::CefSurfaceEvent::PopupBlocked { .. } => {
                    Some(BrowserEvent::PopupBlocked)
                }
                crate::sites::CefSurfaceEvent::DownloadStarted { filename, .. } => {
                    Some(BrowserEvent::DownloadStarted(filename))
                }
                crate::sites::CefSurfaceEvent::DownloadRejected { .. } => {
                    Some(BrowserEvent::DownloadBlocked)
                }
                crate::sites::CefSurfaceEvent::DownloadCompleted { filename, success } => {
                    Some(BrowserEvent::DownloadCompleted(filename, success))
                }
                _ => None,
            };
            if let Some(event) = event {
                let _ = self.event_tx.send(event);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::Workspace;

    #[test]
    fn switching_project_discards_pending_startup_and_old_endpoint() {
        let mut studio = Workspace::default();
        let mut host = crate::webview_host::EmbeddedWebViewHost::default();
        studio.set_active_project("project-a", &mut host);
        let (sender, receiver) = std::sync::mpsc::channel();
        studio.start_receiver = Some(receiver);
        studio.starting = true;
        studio.connected = true;
        studio.current_url = "http://localhost:13003/#project/a".into();

        studio.set_active_project("project-b", &mut host);

        assert!(studio.auto_open_pending);
        assert!(!studio.starting);
        assert!(!studio.connected);
        assert!(studio.endpoint.is_none());
        assert!(studio.current_url.is_empty());
        assert!(sender.send(Err("old startup result".into())).is_err());
        studio.set_active_project("", &mut host);
        assert!(!studio.auto_open_pending);
    }

    #[test]
    fn hyperframes_errors_are_forwarded_once_to_the_shared_browser_panel() {
        let mut studio = Workspace::default();
        let message = "Export refusé : source ou format de fichier non pris en charge.";

        studio.set_notice(message, true);
        assert_eq!(studio.take_browser_error_feedback(), [message]);

        studio.set_notice(message, true);
        assert!(studio.take_browser_error_feedback().is_empty());
    }

    #[test]
    fn notice_error_remains_pending_after_a_success_notice() {
        let mut studio = Workspace::default();
        let event = "Export refusé : format non pris en charge.";

        studio.set_notice(event, true);
        studio.set_notice("Export HyperFrames terminé.", false);

        assert_eq!(studio.take_browser_error_feedback(), [event]);
        assert!(studio.take_browser_error_feedback().is_empty());
    }

    #[test]
    fn active_hyperframes_error_is_state_not_sticky_event_feedback() {
        let mut studio = Workspace::default();
        let message = "Le projet HyperFrames est indisponible.";

        studio.set_error(message);
        assert_eq!(studio.current_browser_state_errors(), [message]);
        assert!(studio.take_browser_error_feedback().is_empty());

        studio.error = None;
        assert!(studio.current_browser_state_errors().is_empty());
    }

    #[test]
    fn changing_project_clears_old_error_notice_but_keeps_queued_events() {
        let mut studio = Workspace::default();
        let mut host = crate::webview_host::EmbeddedWebViewHost::default();
        studio.project_id = "old-project".to_owned();
        studio.set_error("Ancien projet indisponible.");
        studio.set_notice("Export refusé pour l’ancien projet.", true);

        studio.set_active_project("new-project", &mut host);

        assert!(studio.current_browser_state_errors().is_empty());
        assert!(studio.notice.is_none());
        assert!(!studio.notice_is_error);
        assert_eq!(
            studio.take_browser_error_feedback(),
            ["Export refusé pour l’ancien projet."]
        );
    }
}

#[cfg(windows)]
#[derive(Debug)]
enum BrowserEvent {
    NavigationBlocked,
    PopupBlocked,
    DownloadStarted(String),
    DownloadBlocked,
    DownloadCompleted(String, bool),
}

#[cfg(windows)]
fn studio_navigation_allowed(target: &str, port: u16) -> bool {
    url::Url::parse(target).is_ok_and(|url| {
        url.scheme() == "http"
            && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
            && url.port() == Some(port)
    })
}

#[cfg(not(windows))]
pub struct Workspace;

#[cfg(not(windows))]
impl Default for Workspace {
    fn default() -> Self {
        Self
    }
}

#[cfg(not(windows))]
impl Workspace {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        _active_project_id: &str,
        _use_shared_error_feedback: bool,
    ) -> Option<egui::Rect> {
        ui.heading("HyperFrames Studio");
        ui.separator();
        ui.centered_and_justified(|ui| {
            ui.label(
                "HyperFrames Studio intégré est disponible dans la version Windows du logiciel.",
            );
        });
        None
    }

    pub fn take_browser_error_feedback(&mut self) -> Vec<String> {
        Vec::new()
    }

    pub fn current_browser_state_errors(&self) -> Vec<String> {
        Vec::new()
    }

    pub fn sync_browser(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _terminal: &mut crate::terminal::Workspace,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
    }
}
