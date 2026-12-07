#[cfg(windows)]
fn browser_page_title(page: &flow_browser::PageInfo) -> String {
    if !page.title.trim().is_empty() {
        return page.title.clone();
    }
    if page.url == "about:blank" {
        return "Accueil".to_owned();
    }
    let Ok(url) = url::Url::parse(&page.url) else {
        return page.url.clone();
    };
    if url.scheme() == "chrome" {
        return match url.host_str().unwrap_or_default() {
            "bookmarks" => "Favoris".to_owned(),
            "newtab" => "Nouvel onglet".to_owned(),
            host if !host.is_empty() => format!("Chrome · {host}"),
            _ => "Page Chromium".to_owned(),
        };
    }
    url.host_str()
        .filter(|host| !host.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| page.url.clone())
}

#[cfg(windows)]
pub struct EmbeddedBrowser {
    context: Option<wry::WebContext>,
    event_tx: std::sync::mpsc::Sender<BrowserEvent>,
    event_rx: std::sync::mpsc::Receiver<BrowserEvent>,
    pub current_url: String,
    pub status: String,
    status_problem: Option<String>,
    pub automation_suspended: bool,
    last_programmatic_url: Option<String>,
    was_opened: bool,
}

#[cfg(windows)]
enum BrowserEvent {
    Navigated(String),
    NavigationBlocked(String),
    Popup(String),
    DownloadStarted(String),
    DownloadBlocked(String),
    Download(String, Option<String>, bool),
}

#[cfg(windows)]
impl Default for EmbeddedBrowser {
    fn default() -> Self {
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        Self {
            context: None,
            event_tx,
            event_rx,
            current_url: String::new(),
            status: "WebView2 n’est pas encore initialisé.".to_owned(),
            status_problem: None,
            automation_suspended: false,
            last_programmatic_url: None,
            was_opened: false,
        }
    }
}

#[cfg(windows)]
impl EmbeddedBrowser {
    fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.status_problem = None;
    }

    fn set_problem_status(&mut self, status: impl Into<String>) {
        let status = status.into();
        self.status = status.clone();
        self.status_problem = Some(status);
    }

    pub fn navigate(&mut self, url: &str, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let parsed = normalize_navigation_url(url)?;
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Ouvre d’abord un site dans la vue intégrée.".to_owned())?;
        view.load_url(parsed.as_str())
            .map_err(|error| format!("Navigation intégrée refusée par WebView2 : {error}"))?;
        self.last_programmatic_url = Some(parsed.to_string());
        self.set_status(format!(
            "Navigation vers {} demandée.",
            parsed.host_str().unwrap_or("site")
        ));
        Ok(())
    }

    pub fn open(
        &mut self,
        frame: &eframe::Frame,
        initial_url: &str,
        rect: egui::Rect,
        host: &mut EmbeddedWebViewHost,
    ) -> Result<(), String> {
        let runtime_version = check_webview_runtime()?;
        let initial_url = normalize_navigation_url(initial_url)?;
        let local_app_data = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR) : le profil WebView2 local ne peut pas être créé.".to_owned()
            })?;
        let profile = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("sites-profile");
        let profile_label = profile.display().to_string();
        fs::create_dir_all(&profile).map_err(|error| {
            format!(
                "Impossible de créer le profil WebView2 {} : {error}",
                profile.display()
            )
        })?;
        let mut context = self
            .context
            .take()
            .unwrap_or_else(|| wry::WebContext::new(Some(profile)));
        let nav_tx = self.event_tx.clone();
        let blocked_tx = self.event_tx.clone();
        let popup_tx = self.event_tx.clone();
        let download_started_tx = self.event_tx.clone();
        let download_completed_tx = self.event_tx.clone();
        let downloads = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("site-downloads");
        fs::create_dir_all(&downloads).map_err(|error| {
            format!("Dossier temporaire de téléchargement WebView2 indisponible : {error}")
        })?;
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_additional_browser_args(crate::browser_cdp::WEBVIEW2_BROWSER_ARGUMENTS)
            .with_url(initial_url.as_str())
            .with_bounds(crate::webview_host::browser_bounds(rect))
            .with_focused(true)
            .with_navigation_handler(move |target| {
                if normalize_navigation_url(&target).is_ok() {
                    true
                } else {
                    let _ =
                        blocked_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                    false
                }
            })
            .with_on_page_load_handler(move |_event, target| {
                let _ = nav_tx.send(BrowserEvent::Navigated(target));
            })
            .with_new_window_req_handler(move |target, _features| {
                if normalize_navigation_url(&target).is_ok() {
                    let _ = popup_tx.send(BrowserEvent::Popup(safe_url_label(&target)));
                } else {
                    let _ = popup_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                }
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(move |target, suggested| {
                let basename = suggested
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("download.bin");
                let extension = Path::new(basename)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(
                    extension.as_str(),
                    "jpg" | "jpeg" | "png" | "webp" | "avif" | "mp4" | "webm" | "mov"
                ) {
                    let _ = download_started_tx
                        .send(BrowserEvent::DownloadBlocked(safe_url_label(&target)));
                    return false;
                }
                let stem = Path::new(basename)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("media");
                let sanitized = safe_filename(stem, &extension);
                *suggested =
                    downloads.join(format!("{}-{sanitized}", uuid::Uuid::new_v4().simple()));
                let _ = download_started_tx
                    .send(BrowserEvent::DownloadStarted(safe_url_label(&target)));
                true
            })
            .with_download_completed_handler(move |target, path, success| {
                let _ = self_dummy_browser_event(
                    &download_completed_tx,
                    safe_url_label(&target),
                    path,
                    success,
                );
            });
        let built = builder.build_as_child(frame);
        self.context = Some(context);
        let view = built.map_err(|error| format!("WebView2 ne peut pas ouvrir la page dans le profil Sites {}. Vérifie le runtime Microsoft Edge WebView2. Détail : {error}", profile_label))?;
        host.install(Surface::Sites, view);
        self.current_url = initial_url.to_string();
        self.last_programmatic_url = Some(initial_url.to_string());
        self.was_opened = true;
        self.set_status(format!(
            "Site ouvert dans le profil privé du logiciel (WebView2 {runtime_version}). CDP access toujours activé; endpoint disponible avec `browser cdp`.",
        ));
        self.automation_suspended = false;
        Ok(())
    }

    pub fn sync(
        &mut self,
        visible: bool,
        rect: Option<egui::Rect>,
        host: &mut EmbeddedWebViewHost,
        preserve_hidden_view: bool,
    ) {
        if !visible {
            if let Some(view) = host.view(Surface::Sites) {
                match view.url() {
                    Ok(url) => self.current_url = url,
                    Err(error) => {
                        self.set_problem_status(format!(
                            "Impossible de conserver l’adresse Sites avant le changement d’écran : {error}"
                        ))
                    }
                }
                if preserve_hidden_view {
                    if let Err(error) = view.set_visible(false) {
                        self.set_problem_status(format!(
                            "Impossible de masquer la WebView Sites sous l’overlay : {error}"
                        ));
                    }
                } else {
                    host.suspend(Surface::Sites);
                    self.automation_suspended = true;
                }
            }
        } else if let Some(view) = host.view(Surface::Sites) {
            let geometry_ready = if let Some(rect) = rect {
                match view.set_bounds(crate::webview_host::browser_bounds(rect)) {
                    Ok(()) => true,
                    Err(error) => {
                        self.set_problem_status(format!(
                            "Impossible d’ajuster la taille de la WebView Sites : {error}"
                        ));
                        false
                    }
                }
            } else {
                self.set_problem_status("La géométrie de la vue Sites est indisponible; la WebView reste masquée jusqu’au prochain rendu.");
                false
            };
            if let Err(error) = view.set_visible(geometry_ready) {
                let status = if geometry_ready {
                    format!("Impossible d’afficher la WebView Sites : {error}")
                } else {
                    format!("Impossible de masquer la WebView Sites sans géométrie : {error}")
                };
                self.set_problem_status(status);
            }
            match view.url() {
                Ok(url) => self.current_url = url,
                Err(error) => self.set_problem_status(format!(
                    "Impossible de lire l’URL courante de la WebView Sites : {error}"
                )),
            }
        }
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                BrowserEvent::Navigated(url) => {
                    if self.last_programmatic_url.as_deref() == Some(url.as_str()) {
                        self.last_programmatic_url = None;
                    } else {
                        self.automation_suspended = true;
                        self.set_problem_status("Navigation détectée; CDP reste actif et garde le contrôle direct de cette page.");
                    }
                    self.current_url = url;
                }
                BrowserEvent::NavigationBlocked(url) => {
                    self.set_problem_status(blocked_navigation_message(&url));
                }
                BrowserEvent::Popup(url) => {
                    self.automation_suspended = true;
                    self.set_problem_status(format!(
                        "La page a demandé une fenêtre séparée ({url}); cette version conserve une seule vue et a bloqué la fenêtre. Termine la connexion dans le Navigateur du panneau droit si possible."
                    ));
                }
                BrowserEvent::DownloadBlocked(url) => {
                    self.set_problem_status(format!(
                        "Téléchargement bloqué depuis {url} : seuls les fichiers image et vidéo usuels sont acceptés."
                    ));
                }
                BrowserEvent::DownloadStarted(url) => {
                    self.set_status(format!("Téléchargement WebView2 démarré depuis {url}."));
                }
                BrowserEvent::Download(url, path, success) => {
                    let status = format!(
                        "Téléchargement WebView2 {} : {}{}",
                        if success { "terminé" } else { "interrompu" },
                        url,
                        path.map(|path| format!(
                            " · {}",
                            Path::new(&path)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                        ))
                        .unwrap_or_default()
                    );
                    if success {
                        self.set_status(status);
                    } else {
                        self.set_problem_status(status);
                    }
                }
            }
        }
    }

    pub fn back(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active pour revenir en arrière.".to_owned())?;
        view.go_back().map_err(|error| {
            format!("WebView2 n’a pas pu revenir à la page Sites précédente : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
    pub fn forward(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active pour avancer.".to_owned())?;
        view.go_forward().map_err(|error| {
            format!("WebView2 n’a pas pu avancer dans l’historique Sites : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
    pub fn reload(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active à recharger.".to_owned())?;
        view.reload().map_err(|error| {
            format!("WebView2 n’a pas pu recharger le fournisseur Sites : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
}

#[cfg(windows)]
fn self_dummy_browser_event(
    tx: &std::sync::mpsc::Sender<BrowserEvent>,
    url: String,
    path: Option<PathBuf>,
    success: bool,
) -> Result<(), ()> {
    tx.send(BrowserEvent::Download(
        url,
        path.map(|path| path.display().to_string()),
        success,
    ))
    .map_err(|_| ())
}

#[cfg(test)]
mod tests;
