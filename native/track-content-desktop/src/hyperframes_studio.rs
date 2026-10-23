//! Embedded access to the user's local HyperFrames Studio server.

use eframe::egui;
#[cfg(windows)]
use std::path::Path;
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;
#[cfg(windows)]
#[path = "hyperframes_studio/startup.rs"]
mod startup;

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
    refresh_requested: bool,
    start_requested: Option<String>,
    starting: bool,
    start_receiver: Option<std::sync::mpsc::Receiver<Result<startup::StartOutcome, String>>>,
    back_requested: bool,
    forward_requested: bool,
    can_go_back: bool,
    can_go_forward: bool,
    #[cfg(windows)]
    needs_probe: bool,
    #[cfg(windows)]
    refresh_after_probe: bool,
    #[cfg(windows)]
    was_visible: bool,
    #[cfg(windows)]
    probe_receiver: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    #[cfg(windows)]
    context: Option<wry::WebContext>,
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
            refresh_after_probe: false,
            #[cfg(windows)]
            was_visible: false,
            #[cfg(windows)]
            probe_receiver: None,
            #[cfg(windows)]
            context: None,
            #[cfg(windows)]
            event_tx,
            #[cfg(windows)]
            event_rx,
        }
    }
}

#[cfg(windows)]
impl Workspace {
    pub fn set_overlay_open(&mut self, open: bool) {
        self.overlay_open = open;
    }
    pub fn set_active_project(
        &mut self,
        project_id: &str,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        if self.project_id == project_id {
            return;
        }
        host.suspend(crate::webview_host::Surface::HyperframesStudio);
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
        self.error = None;
        self.can_go_back = false;
        self.can_go_forward = false;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, active_project_id: &str) -> Option<egui::Rect> {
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
                    "Démarrer"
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
        if let Some(notice) = &self.notice {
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
                "La WebView2 n’a pas pu s’ouvrir"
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
                    "Démarre le service local avec le bouton ci-dessus."
                },
                egui::FontId::proportional(13.0),
                ui.visuals().weak_text_color(),
            );
        }
        if let Some(error) = &self.error {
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
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        self.poll_browser_events();
        if visible && self.auto_open_pending {
            self.auto_open_pending = false;
            if self.start_requested.is_none() && !self.starting {
                self.start_requested = Some(self.project_id.clone());
                self.create_requested = false;
            }
        }
        self.poll_start(ctx);
        self.start_requested_work();

        if !visible {
            if self.was_visible {
                if let Some(view) = host.view(crate::webview_host::Surface::HyperframesStudio) {
                    if let Ok(url) = view.url()
                        && self
                            .endpoint
                            .as_ref()
                            .is_some_and(|endpoint| studio_navigation_allowed(&url, endpoint.port))
                    {
                        self.current_url = url;
                    }
                    host.suspend(crate::webview_host::Surface::HyperframesStudio);
                }
                self.was_visible = false;
                self.needs_probe = true;
            }
            self.poll_probe(ctx, false, host);
            return;
        }

        self.was_visible = true;
        if self.refresh_requested {
            self.refresh_requested = false;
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
        self.poll_probe(ctx, true, host);

        if self.connected
            && self.error.is_none()
            && !self.checking
            && !host.has_view(crate::webview_host::Surface::HyperframesStudio)
        {
            if let Some(rect) = rect {
                if let Err(error) = self.open(frame, rect, host) {
                    self.error = Some(error);
                }
            }
        }

        if let Some(view) = host.view(crate::webview_host::Surface::HyperframesStudio) {
            if self.back_requested {
                self.back_requested = false;
                if view.can_go_back().unwrap_or(false)
                    && let Err(error) = view.go_back()
                {
                    self.notice = Some(format!(
                        "La page précédente n’a pas pu être ouverte : {error}"
                    ));
                }
            }
            if self.forward_requested {
                self.forward_requested = false;
                if view.can_go_forward().unwrap_or(false)
                    && let Err(error) = view.go_forward()
                {
                    self.notice = Some(format!(
                        "La page suivante n’a pas pu être ouverte : {error}"
                    ));
                }
            }
            if let Some(rect) = rect {
                if let Err(error) = view.set_bounds(crate::webview_host::browser_bounds(rect)) {
                    self.notice = Some(format!(
                        "La zone WebView2 n’a pas pu être ajustée : {error}"
                    ));
                }
            }
            if let Err(error) = view.set_visible(!self.overlay_open) {
                self.notice = Some(format!("La WebView2 n’a pas pu être affichée : {error}"));
            }
            if let Ok(url) = view.url()
                && self
                    .endpoint
                    .as_ref()
                    .is_some_and(|endpoint| studio_navigation_allowed(&url, endpoint.port))
            {
                self.current_url = url;
            }
            self.can_go_back = view.can_go_back().unwrap_or(false);
            self.can_go_forward = view.can_go_forward().unwrap_or(false);
        } else {
            self.can_go_back = false;
            self.can_go_forward = false;
        }

        if self.checking || self.starting {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    #[cfg(windows)]
    fn start_requested_work(&mut self) {
        let Some(project_id) = self.start_requested.take() else {
            return;
        };
        if self.start_receiver.is_some() || self.starting {
            return;
        }

        self.starting = true;
        let create = self.create_requested;
        self.needs_probe = false;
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
                let _ = sender.send(startup::start_hyperframes_studio(&project_id, create));
            })
        {
            self.start_receiver = None;
            self.starting = false;
            self.error = Some(format!("Impossible de lancer HyperFrames Studio : {error}"));
        }
    }

    #[cfg(windows)]
    fn poll_start(&mut self, ctx: &egui::Context) {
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
            Ok(endpoint) => {
                let mut url = url::Url::parse(&format!("http://localhost:{}/", endpoint.port))
                    .expect("A local URL with a u16 port is valid");
                url.set_fragment(Some(&format!("project/{}", endpoint.project_name)));
                self.current_url = url.to_string();
                self.endpoint = Some(endpoint);
                self.error = None;
                self.needs_probe = true;
            }
            Err(error) => {
                self.connected = false;
                self.error = Some(error);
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
        let (sender, receiver) = std::sync::mpsc::channel();
        self.probe_receiver = Some(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(startup::probe_project(&endpoint).map(|_| ()));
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
            Ok(()) => {
                self.connected = true;
                self.error = None;
                if self.refresh_after_probe && visible {
                    if let Some(view) = host.view(crate::webview_host::Surface::HyperframesStudio) {
                        if let Err(error) = view.reload() {
                            self.notice = Some(format!(
                                "HyperFrames Studio n’a pas pu être rechargé : {error}"
                            ));
                        }
                    }
                }
                self.refresh_after_probe = false;
            }
            Err(error) => {
                self.connected = false;
                self.error = Some(error);
                self.refresh_after_probe = false;
                host.suspend(crate::webview_host::Surface::HyperframesStudio);
            }
        }
    }

    #[cfg(windows)]
    fn open(
        &mut self,
        frame: &eframe::Frame,
        rect: egui::Rect,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Result<(), String> {
        let desktop_root = crate::desktop_data::root()?;
        let profile = desktop_root.join("hyperframes-studio-profile");
        std::fs::create_dir_all(&profile).map_err(|error| {
            format!(
                "Impossible de créer le profil HyperFrames Studio {} : {error}",
                profile.display()
            )
        })?;
        let downloads = desktop_root.join("hyperframes-studio-downloads");
        let mut context = self
            .context
            .take()
            .unwrap_or_else(|| wry::WebContext::new(Some(profile)));
        let event_tx = self.event_tx.clone();
        let navigation_tx = event_tx.clone();
        let download_started_tx = event_tx.clone();
        let download_completed_tx = event_tx.clone();
        let popup_tx = event_tx.clone();
        let port = self
            .endpoint
            .as_ref()
            .ok_or("Aucun espace HyperFrames lié au projet actif.")?
            .port;
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_additional_browser_args(crate::browser_cdp::WEBVIEW2_BROWSER_ARGUMENTS)
            .with_url(self.current_url.as_str())
            .with_bounds(crate::webview_host::browser_bounds(rect))
            .with_focused(true)
            .with_clipboard(true)
            .with_navigation_handler(move |target| {
                if studio_navigation_allowed(&target, port) {
                    true
                } else {
                    let _ = navigation_tx.send(BrowserEvent::NavigationBlocked);
                    false
                }
            })
            .with_new_window_req_handler(move |_target, _features| {
                let _ = popup_tx.send(BrowserEvent::PopupBlocked);
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(move |target, suggested| {
                if !studio_download_allowed(&target, port) {
                    let _ = download_started_tx.send(BrowserEvent::DownloadBlocked);
                    return false;
                }
                if let Err(error) = std::fs::create_dir_all(&downloads) {
                    let _ = download_started_tx.send(BrowserEvent::DownloadDirectoryUnavailable(
                        error.to_string(),
                    ));
                    return false;
                }
                if let Some(path) = studio_download_path(suggested, &downloads) {
                    *suggested = path;
                    let _ = download_started_tx.send(BrowserEvent::DownloadStarted(
                        suggested
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    ));
                    true
                } else {
                    let _ = download_started_tx.send(BrowserEvent::DownloadBlocked);
                    false
                }
            })
            .with_download_completed_handler(move |_target, path, success| {
                let filename = path
                    .as_ref()
                    .and_then(|value| value.file_name())
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let _ =
                    download_completed_tx.send(BrowserEvent::DownloadCompleted(filename, success));
            });
        let built = builder.build_as_child(frame);
        self.context = Some(context);
        let view = built
            .map_err(|error| format!("WebView2 n’a pas pu ouvrir HyperFrames Studio : {error}"))?;
        host.install(crate::webview_host::Surface::HyperframesStudio, view);
        Ok(())
    }

    #[cfg(windows)]
    fn poll_browser_events(&mut self) {
        while let Ok(event) = self.event_rx.try_recv() {
            self.notice = Some(match event {
                BrowserEvent::NavigationBlocked => {
                    "Navigation bloquée : HyperFrames Studio reste limité au serveur du projet actif.".into()
                }
                BrowserEvent::PopupBlocked => {
                    "Fenêtre secondaire bloquée dans HyperFrames Studio.".into()
                }
                BrowserEvent::DownloadStarted(filename) => {
                    format!("Export en cours : {filename}.")
                }
                BrowserEvent::DownloadBlocked => {
                    "Export refusé : source ou format de fichier non pris en charge.".into()
                }
                BrowserEvent::DownloadDirectoryUnavailable(error) => {
                    format!("Dossier d’exports HyperFrames Studio indisponible : {error}")
                }
                BrowserEvent::DownloadCompleted(filename, success) => format!(
                    "Export HyperFrames Studio {} : {}.",
                    if success { "terminé" } else { "interrompu" },
                    if filename.is_empty() {
                        "fichier inconnu"
                    } else {
                        &filename
                    }
                ),
            });
        }
    }
}

#[cfg(windows)]
#[derive(Debug)]
enum BrowserEvent {
    NavigationBlocked,
    PopupBlocked,
    DownloadStarted(String),
    DownloadBlocked,
    DownloadDirectoryUnavailable(String),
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

#[cfg(windows)]
fn studio_download_allowed(target: &str, port: u16) -> bool {
    let Ok(url) = url::Url::parse(target) else {
        return false;
    };
    match url.scheme() {
        "data" => true,
        "blob" => {
            let origin = url.origin().ascii_serialization();
            origin == format!("http://localhost:{port}")
                || origin == format!("http://127.0.0.1:{port}")
        }
        _ => studio_navigation_allowed(target, port),
    }
}

#[cfg(windows)]
fn studio_download_path(suggested: &Path, downloads: &Path) -> Option<std::path::PathBuf> {
    let filename = suggested.file_name()?.to_str()?;
    let extension = Path::new(filename)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    if !matches!(
        extension.as_str(),
        "csv"
            | "html"
            | "jpeg"
            | "jpg"
            | "json"
            | "m4a"
            | "mp3"
            | "mp4"
            | "ogg"
            | "png"
            | "srt"
            | "svg"
            | "txt"
            | "vtt"
            | "wav"
            | "webm"
            | "zip"
    ) {
        return None;
    }
    let stem = Path::new(filename).file_stem()?.to_string_lossy();
    let sanitized: String = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .take(72)
        .collect();
    Some(downloads.join(format!(
        "{}-{}.{}",
        uuid::Uuid::new_v4().simple(),
        if sanitized.is_empty() {
            "export"
        } else {
            &sanitized
        },
        extension
    )))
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
    pub fn ui(&mut self, ui: &mut egui::Ui, _active_project_id: &str) -> Option<egui::Rect> {
        ui.heading("HyperFrames Studio");
        ui.separator();
        ui.centered_and_justified(|ui| {
            ui.label(
                "HyperFrames Studio intégré est disponible dans la version Windows du logiciel.",
            );
        });
        None
    }

    pub fn sync_browser(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
    }
}
