use eframe::egui;
#[cfg(windows)]
use serde::Deserialize;
#[cfg(windows)]
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::{Child, ChildStdin, Command, Stdio};
#[cfg(windows)]
use std::sync::Arc;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(windows)]
use std::time::{Duration, Instant};

const TOOLS_URL: &str = "http://127.0.0.1:3100/tools?tool=reuse";
const TOOLS_SESSION_URL: &str = "http://127.0.0.1:3100/api/desktop/session";
const TOOLS_DOWNLOAD_EXTENSIONS: &[&str] = &[
    "aac", "avif", "csv", "flac", "gif", "jpeg", "jpg", "json", "m4a", "md", "mov", "mp3", "mp4",
    "ogg", "opus", "pdf", "png", "srt", "svg", "txt", "vtt", "wav", "webm", "webp", "zip",
];

fn lifecycle_ack_is_safe(operation: &str, status: &str, pending_count: usize) -> bool {
    matches!(operation, "close" | "reload" | "surface-change")
        && status == "saved"
        && pending_count == 0
}

fn lifecycle_recovery_action_available(
    document_load_finished: bool,
    recovery_available: bool,
    lifecycle_pending: bool,
) -> bool {
    !lifecycle_pending && (!document_load_finished || recovery_available)
}

fn session_probe_event_is_current(
    event_generation: u64,
    current_generation: u64,
    probe_active: bool,
) -> bool {
    probe_active && event_generation == current_generation
}

#[cfg(windows)]
fn elapsed_label(started_at: Instant) -> String {
    let seconds = started_at.elapsed().as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(windows)]
fn read_log_tail(path: &Path, max_bytes: u64) -> Result<String, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible de lire le journal : {error}"))?;
    let length = file
        .metadata()
        .map_err(|error| format!("Impossible de lire les métadonnées du journal : {error}"))?
        .len();
    let start = length.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start))
        .map_err(|error| format!("Impossible de parcourir le journal : {error}"))?;
    let mut bytes = Vec::with_capacity(length.saturating_sub(start) as usize);
    file.read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de charger le journal : {error}"))?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0 {
        if let Some(first_line_end) = text.find('\n') {
            text.drain(..=first_line_end);
        }
    }
    Ok(text)
}

#[cfg(windows)]
fn append_session_log(path: &Path, message: &str) {
    if let Ok(mut log) = std::fs::OpenOptions::new().append(true).open(path) {
        let _ = writeln!(log, "[desktop-probe] {message}");
    }
}

pub fn tools_navigation_url(target: &str) -> Result<url::Url, String> {
    let parsed = url::Url::parse(target).map_err(|_| "URL Tools invalide.".to_owned())?;
    let correct_origin = parsed.scheme() == "http"
        && parsed.host_str() == Some("127.0.0.1")
        && parsed.port_or_known_default() == Some(3100)
        && parsed.username().is_empty()
        && parsed.password().is_none();
    if !correct_origin || !matches!(parsed.path(), "/tools" | "/tools/") {
        return Err("Navigation refusée : seuls /tools et ses paramètres sur 127.0.0.1:3100 sont autorisés.".to_owned());
    }
    Ok(parsed)
}

fn compatible_tools_session(value: &serde_json::Value) -> Result<(String, String), String> {
    let expected = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        == Some(1)
        && value.get("service_id").and_then(serde_json::Value::as_str)
            == Some("track-content-web-dev")
        && value
            .get("protocol_version")
            .and_then(serde_json::Value::as_u64)
            == Some(1)
        && value.get("environment").and_then(serde_json::Value::as_str) == Some("development")
        && value.get("tools_path").and_then(serde_json::Value::as_str) == Some("/tools")
        && value
            .pointer("/persistence/kind")
            .and_then(serde_json::Value::as_str)
            == Some("cloudflare-d1")
        && value
            .pointer("/persistence/ready")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        && value
            .pointer("/persistence/mode")
            .and_then(serde_json::Value::as_str)
            == Some("local-development");
    if !expected {
        return Err(
            "La session locale ne correspond pas au protocole Tools/D1 attendu.".to_owned(),
        );
    }
    let instance_id = value
        .get("instance_id")
        .and_then(serde_json::Value::as_str)
        .filter(|value| uuid::Uuid::parse_str(value).is_ok())
        .ok_or_else(|| {
            "La session locale ne fournit pas un identifiant d’instance UUID valide.".to_owned()
        })?;
    let owner_key = value
        .get("owner_key")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "La session locale ne fournit pas de propriétaire D1.".to_owned())?;
    Ok((instance_id.to_owned(), owner_key.to_owned()))
}

#[cfg(windows)]
fn tools_session_payload_is_starting(value: &serde_json::Value) -> bool {
    let fixed_contract_matches = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        == Some(1)
        && value.get("service_id").and_then(serde_json::Value::as_str)
            == Some("track-content-web-dev")
        && value
            .get("protocol_version")
            .and_then(serde_json::Value::as_u64)
            == Some(1)
        && value.get("environment").and_then(serde_json::Value::as_str) == Some("development")
        && value.get("tools_path").and_then(serde_json::Value::as_str) == Some("/tools")
        && value
            .pointer("/persistence/kind")
            .and_then(serde_json::Value::as_str)
            == Some("cloudflare-d1")
        && value
            .pointer("/persistence/mode")
            .and_then(serde_json::Value::as_str)
            == Some("local-development");
    if !fixed_contract_matches {
        return false;
    }
    let persistence_ready = value
        .pointer("/persistence/ready")
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    let instance_ready = value
        .get("instance_id")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|instance| uuid::Uuid::parse_str(instance).is_ok());
    let owner_ready = value
        .get("owner_key")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|owner| !owner.is_empty());
    !(persistence_ready && instance_ready && owner_ready)
}

fn tools_download_name(suggested: &Path, downloads: &Path) -> Option<PathBuf> {
    let extension = suggested
        .extension()
        .and_then(|value| value.to_str())?
        .to_ascii_lowercase();
    if !TOOLS_DOWNLOAD_EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }
    let stem = suggested
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("export");
    let safe_stem = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .take(80)
        .collect::<String>();
    Some(downloads.join(format!(
        "tools-{}-{safe_stem}.{extension}",
        uuid::Uuid::new_v4().simple()
    )))
}

fn tools_download_rejection(suggested: &Path) -> String {
    match suggested.extension().and_then(|value| value.to_str()) {
        Some(extension) => format!(
            "l’extension .{} n’est pas autorisée",
            extension.to_ascii_lowercase()
        ),
        None => "le fichier proposé n’a pas d’extension reconnue".to_owned(),
    }
}

#[cfg(windows)]
#[derive(Clone, Copy)]
enum StatusSeverity {
    Info,
    Success,
    Warning,
    Error,
}

#[cfg(windows)]
pub struct Workspace {
    context: Option<wry::WebContext>,
    event_tx: std::sync::mpsc::Sender<BrowserEvent>,
    event_rx: std::sync::mpsc::Receiver<BrowserEvent>,
    status: String,
    status_severity: StatusSeverity,
    current_url: String,
    open_requested: bool,
    session_requested: bool,
    first_open_attempted: bool,
    session_ready: bool,
    session_instance_id: Option<String>,
    owner_key: Option<String>,
    manager: Option<Child>,
    manager_control: Option<ChildStdin>,
    session_probe_cancel: Option<Arc<AtomicBool>>,
    session_probe_generation: u64,
    document_load_finished: bool,
    lifecycle_recovery_available: bool,
    view_suspended: bool,
    recovery_confirmation: bool,
    pending_lifecycle: Option<PendingLifecycle>,
    close_ready: bool,
    surface_change_result: Option<bool>,
    last_download: Option<PathBuf>,
    session_log_path: Option<PathBuf>,
    session_log_tail: String,
    session_log_error: Option<String>,
    session_log_refreshed_at: Option<Instant>,
    session_started_at: Option<Instant>,
    session_probe_status: Option<String>,
    session_auto_restart_used: bool,
    session_log_visible: bool,
}

#[cfg(windows)]
enum BrowserEvent {
    Navigated(String),
    SessionReady(u64, String, String),
    SessionProgress(u64, String),
    SessionFailed(u64, String, bool),
    NavigationBlocked(String),
    Popup(String),
    DownloadBlocked(String, String),
    DownloadStarted(String),
    Download(String, Option<String>, bool),
    LifecycleResult(String, String, String, String, usize),
}

#[cfg(windows)]
struct PendingLifecycle {
    request_id: String,
    operation: &'static str,
    started: Instant,
}

#[cfg(windows)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WebLifecycleMessage {
    schema_version: u32,
    session_id: String,
    request_id: String,
    operation: String,
    status: String,
    pending_count: usize,
}

#[cfg(windows)]
impl Default for Workspace {
    fn default() -> Self {
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        Self {
            context: None,
            event_tx,
            event_rx,
            status: String::new(),
            status_severity: StatusSeverity::Info,
            current_url: String::new(),
            open_requested: false,
            session_requested: false,
            first_open_attempted: false,
            session_ready: false,
            session_instance_id: None,
            owner_key: None,
            manager: None,
            manager_control: None,
            session_probe_cancel: None,
            session_probe_generation: 0,
            document_load_finished: false,
            lifecycle_recovery_available: false,
            view_suspended: false,
            recovery_confirmation: false,
            pending_lifecycle: None,
            close_ready: false,
            surface_change_result: None,
            last_download: None,
            session_log_path: None,
            session_log_tail: String::new(),
            session_log_error: None,
            session_log_refreshed_at: None,
            session_started_at: None,
            session_probe_status: None,
            session_auto_restart_used: false,
            session_log_visible: false,
        }
    }
}

#[cfg(windows)]
impl Workspace {
    fn set_status(&mut self, severity: StatusSeverity, message: impl Into<String>) {
        self.status = message.into();
        self.status_severity = severity;
    }

    fn refresh_session_log(&mut self, force: bool) {
        if !force
            && self
                .session_log_refreshed_at
                .is_some_and(|last| last.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        self.session_log_refreshed_at = Some(Instant::now());
        let Some(path) = self.session_log_path.as_deref() else {
            self.session_log_tail.clear();
            self.session_log_error = None;
            return;
        };
        match read_log_tail(path, 128 * 1024) {
            Ok(tail) => {
                if tail.contains("[app] relance démarrée") {
                    self.session_auto_restart_used = true;
                }
                self.session_log_tail = tail;
                self.session_log_error = None;
            }
            Err(error) => {
                self.session_log_tail.clear();
                self.session_log_error = Some(error);
            }
        }
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_log(&mut self, show_recovery_modal: bool) -> Result<(), String> {
        let data_root = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
            .map(PathBuf::from)
            .ok_or("Dossier Desktop de diagnostic obligatoire.")?;
        let logs = data_root.join("logs");
        std::fs::create_dir_all(&logs).map_err(|error| error.to_string())?;
        let path = logs.join("tools-session-diagnostic.log");
        std::fs::write(
            &path,
            "[diagnostic] Fixture synthétique du panneau de journal /tools.\n[diagnostic] Aucun serveur local, projet ou brouillon CapCut n’a été ouvert.\n[diagnostic] L’application attribue à la WebView le rectangle restant sous ce panneau.\n",
        )
        .map_err(|error| error.to_string())?;
        self.session_log_path = Some(path);
        self.session_log_visible = true;
        self.recovery_confirmation = show_recovery_modal;
        self.refresh_session_log(true);
        Ok(())
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Option<egui::Rect> {
        self.refresh_session_log(self.session_log_visible);
        let has_view = host.has_view(crate::webview_host::Surface::Tools);
        egui::Frame::new()
            .fill(egui::Color32::WHITE)
            .stroke(egui::Stroke::new(
                1.0,
                egui::Color32::from_rgb(226, 232, 240),
            ))
            .corner_radius(egui::CornerRadius::same(9))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.manager.is_some()
                        && self.session_probe_cancel.is_some()
                        && !self.session_ready
                    {
                        ui.add_enabled(
                            false,
                            egui::Button::new("Démarrage de /tools…")
                                .min_size(egui::vec2(210.0, 34.0)),
                        );
                    } else if !self.session_ready {
                        if ui
                            .add_sized(
                                [210.0, 34.0],
                                egui::Button::new(
                                    egui::RichText::new("Démarrer ou vérifier /tools")
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(egui::Color32::from_rgb(37, 99, 235)),
                            )
                            .clicked()
                        {
                            self.session_requested = true;
                        }
                    } else if !has_view
                        && ui
                            .add_sized(
                                [145.0, 34.0],
                                egui::Button::new(
                                    egui::RichText::new("Ouvrir /tools")
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(egui::Color32::from_rgb(37, 99, 235)),
                            )
                            .clicked()
                    {
                        self.open_requested = true;
                    }
                    if has_view {
                        if ui.button("←").on_hover_text("Retour").clicked() {
                            let (severity, message) = match host.view(crate::webview_host::Surface::Tools) {
                                Some(view) => match view.go_back() {
                                    Ok(()) => (StatusSeverity::Success, "Page précédente ouverte.".to_owned()),
                                    Err(error) => (StatusSeverity::Error, format!("Impossible de revenir à la page précédente : {error}")),
                                },
                                None => (StatusSeverity::Error, "La vue /tools n’est pas encore créée.".to_owned()),
                            };
                            self.set_status(severity, message);
                        }
                        if ui.button("→").on_hover_text("Avancer").clicked() {
                            let (severity, message) = match host.view(crate::webview_host::Surface::Tools) {
                                Some(view) => match view.go_forward() {
                                    Ok(()) => (StatusSeverity::Success, "Page suivante ouverte.".to_owned()),
                                    Err(error) => (StatusSeverity::Error, format!("Impossible d’avancer dans l’historique /tools : {error}")),
                                },
                                None => (StatusSeverity::Error, "La vue /tools n’est pas encore créée.".to_owned()),
                            };
                            self.set_status(severity, message);
                        }
                        if ui
                            .button("↻")
                            .on_hover_text("Recharger après sauvegarde")
                            .clicked()
                        {
                            self.request_lifecycle("reload", host);
                        }
                        if lifecycle_recovery_action_available(
                            self.document_load_finished,
                            self.lifecycle_recovery_available,
                            self.pending_lifecycle.is_some(),
                        ) {
                            let label = if self.document_load_finished {
                                "Récupérer /tools…"
                            } else {
                                "Réessayer le chargement…"
                            };
                            if ui.button(label).clicked() {
                                self.recovery_confirmation = true;
                            }
                        }
                    }
                    if ui.button("Téléchargements").clicked() {
                        let (severity, message) = match tools_download_directory() {
                            Some(directory) => {
                                match Command::new("explorer.exe").arg(&directory).spawn() {
                                    Ok(_) => (StatusSeverity::Success, format!(
                                        "Dossier de téléchargements ouvert : {}", directory.display()
                                    )),
                                    Err(error) => (StatusSeverity::Error, format!(
                                        "Impossible d’ouvrir le dossier de téléchargements {} : {error}", directory.display()
                                    )),
                                }
                            }
                            None => (StatusSeverity::Error, "LOCALAPPDATA absent : le dossier de téléchargements Tools est introuvable.".to_owned()),
                        };
                        self.set_status(severity, message);
                    }
                    if ui
                        .button(if self.session_log_visible {
                            "Fermer le journal"
                        } else {
                            "Journal de la tâche"
                        })
                        .clicked()
                    {
                        self.session_log_visible = !self.session_log_visible;
                        self.refresh_session_log(true);
                    }
                });
            });
        if self.manager.is_some() && self.session_probe_cancel.is_some() && !self.session_ready {
            ui.horizontal(|ui| {
                ui.spinner();
                let elapsed = self
                    .session_started_at
                    .map(elapsed_label)
                    .unwrap_or_else(|| "00:00".to_owned());
                let retry_state = if self.session_auto_restart_used {
                    "relance unique tentée · 2 contrôles de 2 min 05 max"
                } else {
                    "1 relance possible · 2 contrôles de 2 min 05 max"
                };
                ui.strong("Démarrage et vérification de /tools + D1");
                ui.label(format!("{elapsed} écoulées · {retry_state}"));
            });
            let latest = self
                .session_log_tail
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("En attente de la première étape du superviseur…");
            ui.small(format!("Dernière étape : {latest}"));
            if let Some(probe_status) = &self.session_probe_status {
                ui.small(format!("Contrôle de session : {probe_status}"));
            }
        }
        let mut cancel_recovery = false;
        let mut confirm_recovery = false;
        if self.recovery_confirmation {
            let title = if self.document_load_finished {
                "Récupérer /tools ?"
            } else {
                "Réessayer le chargement de /tools ?"
            };
            let modal = egui::Modal::new(egui::Id::new("tools-recovery-confirmation")).show(
                ui.ctx(),
                |ui| {
                    ui.set_min_width(420.0);
                    ui.heading(title);
                    let reason = if self.document_load_finished {
                        "Le document /tools est chargé, mais son shell n’a pas répondu à la requête de cycle de vie."
                    } else {
                        "Le document /tools n’a pas confirmé la fin de son chargement."
                    };
                    ui.label(format!("{reason} Recréer la vue conserve le profil Tools et les données déjà persistées, mais peut perdre des changements restés uniquement en mémoire."));
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            cancel_recovery = true;
                        }
                        if ui.button("Recréer la vue").clicked() {
                            confirm_recovery = true;
                        }
                    });
                },
            );
            if modal.should_close() {
                cancel_recovery = true;
            }
        }
        if cancel_recovery {
            self.recovery_confirmation = false;
        }
        if confirm_recovery {
            self.recovery_confirmation = false;
            self.poll_events(host);
            if self.document_load_finished && !self.lifecycle_recovery_available {
                self.set_status(
                    StatusSeverity::Success,
                    "La page /tools vient de répondre; la vue est conservée.",
                );
            } else if self.pending_lifecycle.is_some() {
                self.set_status(
                    StatusSeverity::Warning,
                    "La vue ne peut pas être recréée pendant un contrôle de sauvegarde.",
                );
            } else if host.suspend(crate::webview_host::Surface::Tools) {
                self.document_load_finished = false;
                self.lifecycle_recovery_available = false;
                self.view_suspended = true;
                if !self.session_ready {
                    self.session_requested = true;
                }
                self.set_status(StatusSeverity::Info, "Vue /tools recréée à la demande; le profil persistant est conservé et le chargement est relancé après vérification de la session.");
            } else {
                self.set_status(StatusSeverity::Error, "La vue /tools a disparu avant la reprise; utilise « Ouvrir /tools » après vérification de la session.");
            }
        }
        if !self.status.is_empty() {
            ui.add_space(5.0);
            let (fill, border, ink, label) = match self.status_severity {
                StatusSeverity::Info => (
                    egui::Color32::from_rgb(239, 246, 255),
                    egui::Color32::from_rgb(191, 219, 254),
                    egui::Color32::from_rgb(30, 64, 110),
                    "INFO",
                ),
                StatusSeverity::Success => (
                    egui::Color32::from_rgb(240, 253, 244),
                    egui::Color32::from_rgb(187, 247, 208),
                    egui::Color32::from_rgb(22, 101, 52),
                    "RÉUSSI",
                ),
                StatusSeverity::Warning => (
                    egui::Color32::from_rgb(255, 251, 235),
                    egui::Color32::from_rgb(253, 230, 138),
                    egui::Color32::from_rgb(146, 64, 14),
                    "À VÉRIFIER",
                ),
                StatusSeverity::Error => (
                    egui::Color32::from_rgb(254, 242, 242),
                    egui::Color32::from_rgb(254, 202, 202),
                    egui::Color32::from_rgb(153, 27, 27),
                    "ERREUR",
                ),
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, border))
                .corner_radius(egui::CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(label).size(10.5).strong().color(ink));
                        ui.separator();
                        ui.label(egui::RichText::new(&self.status).size(12.0).color(ink));
                    });
                });
        }
        if self.session_log_visible {
            let log_path = self.session_log_path.clone();
            let log_tail = self.session_log_tail.clone();
            let log_error = self.session_log_error.clone();
            let mut force_refresh = false;
            let mut open_log = false;
            let mut copy_path = false;
            let mut copy_log = false;
            let log_scroll_max_height = (ui.available_height() - 280.0).clamp(0.0, 220.0);
            ui.add_space(5.0);
            egui::Frame::new()
                .fill(egui::Color32::WHITE)
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgb(203, 213, 225),
                ))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(9))
                .show(ui, |ui| {
                    ui.strong("Journal du démarrage /tools");
                    if let Some(path) = &log_path {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak(path.display().to_string());
                            if ui.small_button("Copier le chemin").clicked() {
                                copy_path = true;
                            }
                            if ui.small_button("Ouvrir dans le Bloc-notes").clicked() {
                                open_log = true;
                            }
                        });
                    } else {
                        ui.weak("Aucun journal de démarrage n’a été créé dans cette fenêtre.");
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Actualiser").clicked() {
                            force_refresh = true;
                        }
                        if !log_tail.is_empty() && ui.button("Copier le journal affiché").clicked()
                        {
                            copy_log = true;
                        }
                    });
                    if let Some(error) = &log_error {
                        ui.colored_label(egui::Color32::from_rgb(153, 27, 27), error);
                    }
                    if log_scroll_max_height > 0.0 {
                        egui::ScrollArea::vertical()
                            .stick_to_bottom(true)
                            .max_height(log_scroll_max_height)
                            .show(ui, |ui| {
                                if log_tail.is_empty() && log_error.is_none() {
                                    ui.weak("Le superviseur n’a encore écrit aucune ligne.");
                                } else if !log_tail.is_empty() {
                                    ui.monospace(&log_tail);
                                }
                            });
                    } else {
                        ui.weak("Agrandis la fenêtre pour afficher les lignes du journal.");
                    }
                });
            if force_refresh {
                self.refresh_session_log(true);
            }
            if copy_path {
                if let Some(path) = &self.session_log_path {
                    ui.ctx().copy_text(path.display().to_string());
                }
            }
            if copy_log {
                ui.ctx().copy_text(self.session_log_tail.clone());
            }
            if open_log {
                if let Some(path) = &self.session_log_path {
                    match Command::new("notepad.exe").arg(path).spawn() {
                        Ok(_) => self.set_status(
                            StatusSeverity::Info,
                            "Journal de cette tâche ouvert dans le Bloc-notes; la fenêtre intégrée reste actualisée en direct.",
                        ),
                        Err(error) => self.set_status(
                            StatusSeverity::Error,
                            format!("Impossible d’ouvrir le journal dans le Bloc-notes : {error}"),
                        ),
                    }
                }
            }
        }
        if self.owner_key.is_some() || self.last_download.is_some() {
            ui.collapsing("Détails de session et de fichiers", |ui| {
                ui.weak("La session Outils utilise un profil intégré distinct des sessions Chrome/Edge.");
                if let Some(owner) = &self.owner_key {
                    ui.small(format!("Session locale vérifiée · propriétaire D1 : {owner}"));
                }
                if let Some(download) = &self.last_download {
                    ui.horizontal_wrapped(|ui| {
                        ui.small(format!("Dernier téléchargement : {}", download.display()));
                        if ui.small_button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(download.display().to_string());
                        }
                    });
                }
            });
        }

        ui.add_space(9.0);
        let full = ui.available_size_before_wrap();
        let response = ui.allocate_response(full, egui::Sense::hover());
        if !has_view {
            let painter = ui.painter_at(response.rect);
            painter.rect_filled(
                response.rect,
                egui::CornerRadius::same(9),
                egui::Color32::from_rgb(248, 250, 252),
            );
            painter.rect_stroke(
                response.rect,
                egui::CornerRadius::same(9),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240)),
                egui::StrokeKind::Inside,
            );
            let card_width = response.rect.width().min(560.0).max(0.0);
            let card_height = response.rect.height().min(228.0).max(0.0);
            let card = egui::Rect::from_center_size(
                response.rect.center() + egui::vec2(0.0, -9.0),
                egui::vec2(card_width, card_height),
            );
            painter.rect_filled(card, egui::CornerRadius::same(12), egui::Color32::WHITE);
            painter.rect_stroke(
                card,
                egui::CornerRadius::same(12),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240)),
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(
                egui::pos2(card.center().x, card.top() + 44.0),
                17.0,
                egui::Color32::from_rgb(219, 234, 254),
            );
            painter.text(
                egui::pos2(card.center().x, card.top() + 44.0),
                egui::Align2::CENTER_CENTER,
                "↗",
                egui::FontId::proportional(19.0),
                egui::Color32::from_rgb(37, 99, 235),
            );
            painter.text(
                egui::pos2(card.center().x, card.top() + 91.0),
                egui::Align2::CENTER_CENTER,
                "Votre espace de production web",
                egui::FontId::proportional(20.0),
                egui::Color32::from_rgb(15, 23, 42),
            );
            let description = if self.session_ready {
                "La session locale est prête. Ouvrez /tools pour reprendre votre travail."
            } else {
                "Vérifiez le service local pour ouvrir /tools dans cette fenêtre."
            };
            painter.text(
                egui::pos2(card.center().x, card.top() + 123.0),
                egui::Align2::CENTER_CENTER,
                description,
                egui::FontId::proportional(13.0),
                egui::Color32::from_rgb(71, 85, 105),
            );
        }
        Some(response.rect)
    }

    pub fn sync_browser(
        &mut self,
        frame: &eframe::Frame,
        visible: bool,
        rect: Option<egui::Rect>,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        self.poll_events(host);
        self.poll_manager();
        if self.session_requested {
            self.session_requested = false;
            if let Err(error) = self.start_session() {
                self.set_status(StatusSeverity::Error, error);
            }
        }
        if !visible {
            if self.first_open_attempted {
                if let Some(view) = host.view(crate::webview_host::Surface::Tools) {
                    match view.url() {
                        Ok(url) => self.current_url = url,
                        Err(error) => {
                            self.set_status(StatusSeverity::Error, format!(
                                "Impossible de mémoriser l’URL /tools avant le changement d’écran : {error}"
                            ));
                        }
                    }
                    host.suspend(crate::webview_host::Surface::Tools);
                }
                self.document_load_finished = false;
                self.lifecycle_recovery_available = false;
                self.view_suspended = true;
            }
            return;
        }
        if self.session_ready && !self.first_open_attempted {
            self.first_open_attempted = true;
            self.open_requested = true;
        }
        if self.session_ready && self.view_suspended {
            self.open_requested = true;
        }
        if self.open_requested && self.session_ready {
            self.open_requested = false;
            let result = match rect {
                Some(rect) => self.open(frame, rect, host),
                None => Err("La zone de la vue intégrée n’a pas pu être calculée.".to_owned()),
            };
            if let Err(error) = result {
                self.set_status(StatusSeverity::Error, error);
            } else {
                self.view_suspended = false;
            }
        }
        if let Some(view) = host.view(crate::webview_host::Surface::Tools) {
            if let Some(rect) = rect {
                if let Err(error) = view.set_bounds(browser_bounds(rect)) {
                    self.set_status(
                        StatusSeverity::Error,
                        format!("Impossible d’ajuster la taille de la WebView Tools : {error}"),
                    );
                }
            } else {
                self.set_status(
                    StatusSeverity::Warning,
                    "La géométrie de l’écran /tools est indisponible; la WebView conserve ses dernières dimensions.",
                );
            }
            if let Err(error) = view.set_visible(!self.recovery_confirmation) {
                self.set_status(
                    StatusSeverity::Error,
                    format!("Impossible d’ajuster la visibilité de la WebView Tools : {error}"),
                );
            }
            match view.url() {
                Ok(url) => self.current_url = url,
                Err(error) => self.set_status(
                    StatusSeverity::Error,
                    format!("Impossible de lire l’URL courante de la WebView Tools : {error}"),
                ),
            }
        }
    }

    pub fn request_safe_close(
        &mut self,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        if self.close_ready || !host.has_view(crate::webview_host::Surface::Tools) {
            return true;
        }
        if !self.document_load_finished {
            self.set_status(
                StatusSeverity::Warning,
                "Le document /tools n’a pas fini de charger; la fermeture reste bloquée.",
            );
            return false;
        }
        self.request_lifecycle("close", host);
        false
    }

    pub fn take_close_ready(&mut self) -> bool {
        std::mem::take(&mut self.close_ready)
    }

    /// Returns `true` only when the Tools view can be hidden immediately. For
    /// a mounted view, callers retain the destination until a lifecycle result
    /// is available; an unready page produces a refusal result.
    pub fn request_prepare_hide(
        &mut self,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        if !host.has_view(crate::webview_host::Surface::Tools) {
            return true;
        }
        if !self.document_load_finished {
            self.set_status(
                StatusSeverity::Warning,
                "Le document /tools n’a pas fini de charger; la bascule reste bloquée.",
            );
            self.surface_change_result = Some(false);
            return false;
        }
        if let Some(pending) = &self.pending_lifecycle {
            self.set_status(StatusSeverity::Warning, format!(
                "Changement d’interface refusé pour l’instant; le contrôle {} est déjà en cours.",
                pending.operation
            ));
            self.surface_change_result = Some(false);
            return false;
        }
        self.surface_change_result = None;
        self.request_lifecycle("surface-change", host);
        false
    }

    pub fn take_surface_change_result(&mut self) -> Option<bool> {
        self.surface_change_result.take()
    }

    pub fn needs_polling(&self) -> bool {
        self.manager.is_some() || self.pending_lifecycle.is_some() || self.session_log_visible
    }

    fn start_session(&mut self) -> Result<(), String> {
        if self.manager.is_some() {
            if self.session_probe_cancel.is_some() {
                self.set_status(
                    StatusSeverity::Info,
                    "La session locale est déjà en cours de vérification.",
                );
                return Ok(());
            }
            self.set_status(
                StatusSeverity::Info,
                "Nouvelle vérification de /tools et D1 sur le superviseur local existant…",
            );
            self.session_probe_status =
                Some("Attente de la réponse /api/desktop/session…".to_owned());
            self.session_started_at = Some(Instant::now());
            self.session_auto_restart_used = false;
            if let Some(path) = self.session_log_path.as_ref() {
                if let Ok(mut log) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                {
                    let _ = writeln!(
                        log,
                        "\n[desktop] nouvelle vérification de /tools et D1 demandée"
                    );
                }
            }
            return self.start_session_probe();
        }
        let root = desktop_source_root()?;
        let node = root.join("native/track-content-desktop/runtime/node.exe");
        if !node.is_file() && !cfg!(debug_assertions) {
            return Err(format!("Runtime Node du dépôt absent : {}", node.display()));
        }
        let node = if node.is_file() {
            node
        } else {
            PathBuf::from("node")
        };
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| {
                "LOCALAPPDATA absent : le journal de session ne peut pas être créé.".to_owned()
            })?;
        let logs = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("logs");
        std::fs::create_dir_all(&logs)
            .map_err(|error| format!("Impossible de créer le dossier des diagnostics : {error}"))?;
        let session_id = uuid::Uuid::new_v4().to_string();
        let log_path = logs.join(format!("tools-session-{session_id}.log"));
        let mut log_file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&log_path)
            .map_err(|error| format!("Impossible d’ouvrir le journal de session : {error}"))?;
        writeln!(
            log_file,
            "[desktop] démarrage d’une nouvelle tâche Tools (session {session_id})"
        )
        .map_err(|error| format!("Impossible d’initialiser le journal de session : {error}"))?;
        self.session_log_path = Some(log_path.clone());
        self.session_log_tail.clear();
        self.session_log_error = None;
        self.session_log_refreshed_at = None;
        self.session_probe_status = Some("Attente de la réponse /api/desktop/session…".to_owned());
        self.session_log_visible = true;
        let mut command = Command::new(&node);
        command
            .arg(root.join("tools/dev-local.mjs"))
            .arg("--desktop-managed")
            .current_dir(&root)
            .env("TRACK_APP_PORT", "3100")
            .env("TRACK_DESKTOP_SESSION_ID", &session_id)
            .stdin(Stdio::piped())
            .stdout(Stdio::from(
                log_file.try_clone().map_err(|error| error.to_string())?,
            ))
            .stderr(Stdio::from(log_file));
        if node.is_file() {
            let mut paths = vec![node.parent().unwrap_or(&root).to_path_buf()];
            paths.extend(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ));
            let path = std::env::join_paths(paths).map_err(|error| {
                format!("Impossible de préparer PATH pour les outils locaux : {error}")
            })?;
            command.env("PATH", path);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut manager = command.spawn().map_err(|error| {
            format!(
                "Impossible de lancer la session locale avec {} : {error}",
                node.display()
            )
        })?;
        self.manager_control = manager.stdin.take();
        self.manager = Some(manager);
        self.session_ready = false;
        self.session_started_at = Some(Instant::now());
        self.session_probe_status = Some("Attente de la réponse /api/desktop/session…".to_owned());
        self.session_auto_restart_used = false;
        self.session_instance_id = None;
        self.owner_key = None;
        self.document_load_finished = false;
        self.lifecycle_recovery_available = false;
        self.set_status(
            StatusSeverity::Info,
            format!(
                "Démarrage de /tools · journal de cette tâche : {}",
                log_path.display()
            ),
        );

        self.start_session_probe()
    }

    fn start_session_probe(&mut self) -> Result<(), String> {
        self.session_probe_generation = self.session_probe_generation.wrapping_add(1);
        let generation = self.session_probe_generation;
        self.session_probe_status = Some("Attente de la réponse /api/desktop/session…".to_owned());
        let cancelled = Arc::new(AtomicBool::new(false));
        self.session_probe_cancel = Some(cancelled.clone());
        let tx = self.event_tx.clone();
        let probe = std::thread::Builder::new()
            .name("desktop-tools-session-probe".to_owned())
            .spawn(move || {
                let client = match reqwest::blocking::Client::builder()
                    .connect_timeout(Duration::from_secs(2))
                    .timeout(Duration::from_secs(3))
                    .build()
                {
                    Ok(client) => client,
                    Err(error) => {
                        let _ = tx.send(BrowserEvent::SessionFailed(generation, format!("Client HTTP indisponible : {error}"), false));
                        return;
                    }
                };
                let deadline = Instant::now() + Duration::from_secs(125);
                let mut last_cause = "le serveur /tools n’a pas encore répondu".to_owned();
                let mut reported_cause = None;
                while Instant::now() < deadline && !cancelled.load(Ordering::Relaxed) {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    match client
                        .get(TOOLS_SESSION_URL)
                        .timeout(remaining.min(Duration::from_secs(3)))
                        .send()
                    {
                        Ok(response) if response.status().is_success() => {
                            match response.json::<serde_json::Value>() {
                                Ok(payload) => match compatible_tools_session(&payload) {
                                    Ok((instance, owner)) => {
                                        let _ = tx.send(BrowserEvent::SessionReady(generation, instance, owner));
                                        return;
                                    }
                                    Err(error) if tools_session_payload_is_starting(&payload) => {
                                        last_cause = error.chars().take(400).collect();
                                        if reported_cause.as_deref() != Some(last_cause.as_str()) {
                                            reported_cause = Some(last_cause.clone());
                                            let _ = tx.send(BrowserEvent::SessionProgress(generation, last_cause.clone()));
                                        }
                                        std::thread::sleep(
                                            deadline
                                                .saturating_duration_since(Instant::now())
                                                .min(Duration::from_millis(600)),
                                        );
                                    }
                                    Err(error) => {
                                        let _ = tx.send(BrowserEvent::SessionFailed(generation, error, false));
                                        return;
                                    }
                                },
                                Err(error) => {
                                    let _ = tx.send(BrowserEvent::SessionFailed(generation, format!("Réponse de session illisible : {error}"), false));
                                    return;
                                }
                            }
                        }
                        Ok(response) => {
                            let status = response.status();
                            let detail = response.text().unwrap_or_default();
                            let message = serde_json::from_str::<serde_json::Value>(&detail)
                                .ok()
                                .and_then(|value| value.get("error").and_then(serde_json::Value::as_str).map(str::to_owned))
                                .unwrap_or_else(|| format!("HTTP {status}"));
                            last_cause = message.chars().take(400).collect();
                            if reported_cause.as_deref() != Some(last_cause.as_str()) {
                                reported_cause = Some(last_cause.clone());
                                let _ = tx.send(BrowserEvent::SessionProgress(generation, last_cause.clone()));
                            }
                            std::thread::sleep(
                                deadline
                                    .saturating_duration_since(Instant::now())
                                    .min(Duration::from_millis(600)),
                            );
                        }
                        Err(error) => {
                            last_cause = format!("connexion locale : {error}").chars().take(400).collect();
                            if reported_cause.as_deref() != Some(last_cause.as_str()) {
                                reported_cause = Some(last_cause.clone());
                                let _ = tx.send(BrowserEvent::SessionProgress(generation, last_cause.clone()));
                            }
                            std::thread::sleep(
                                deadline
                                    .saturating_duration_since(Instant::now())
                                    .min(Duration::from_millis(600)),
                            );
                        }
                    }
                }
                if !cancelled.load(Ordering::Relaxed) {
                    let _ = tx.send(BrowserEvent::SessionFailed(
                        generation,
                        format!("Le serveur local n’a pas confirmé /tools et D1 après 125 secondes. Dernière cause reçue : {last_cause}."),
                        true,
                    ));
                }
            })
            .map_err(|error| {
                self.invalidate_session_probe();
                format!("Impossible de démarrer le contrôle de session Tools : {error}. Le superviseur reste disponible pour une nouvelle tentative.")
            });
        if let Err(error) = probe {
            return Err(error);
        }
        Ok(())
    }

    fn poll_manager(&mut self) {
        let result = match self.manager.as_mut().map(Child::try_wait) {
            Some(Ok(Some(status))) => Some(status.to_string()),
            Some(Ok(None)) | None => None,
            Some(Err(error)) => {
                self.set_status(StatusSeverity::Error, format!(
                    "Impossible de vérifier le superviseur local; son handle reste conservé et sera contrôlé à nouveau : {error}"
                ));
                return;
            }
        };
        if let Some(result) = result {
            self.manager.take();
            self.manager_control.take();
            self.invalidate_session_probe();
            self.session_ready = false;
            self.session_started_at = None;
            self.session_probe_status = None;
            let log = self
                .session_log_path
                .as_ref()
                .map(|path| path.display().to_string());
            self.set_status(StatusSeverity::Error, match log {
                Some(path) => format!("Le superviseur local s’est arrêté ({result}). Journal de cette tâche : {path}"),
                None => format!("Le superviseur local s’est arrêté ({result}); aucun chemin de journal n’est disponible."),
            });
        }
    }

    fn poll_events(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                BrowserEvent::Navigated(url) => {
                    self.current_url = url;
                    self.document_load_finished = true;
                    self.set_status(StatusSeverity::Info, "Le document /tools a fini de charger; la sauvegarde sera confirmée par le shell web avant toute bascule.");
                }
                BrowserEvent::SessionReady(generation, instance, owner) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    if let Some(cancel) = self.session_probe_cancel.take() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    self.session_instance_id = Some(instance);
                    self.owner_key = Some(owner);
                    self.session_ready = true;
                    self.session_started_at = None;
                    self.session_probe_status = None;
                    self.refresh_session_log(true);
                    self.set_status(StatusSeverity::Success, "Session locale vérifiée : route /tools et écriture de contrôle D1 disponibles.");
                    if !host.has_view(crate::webview_host::Surface::Tools) {
                        self.open_requested = true;
                    }
                }
                BrowserEvent::SessionProgress(generation, message) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    self.session_probe_status = Some(message.clone());
                    if let Some(path) = self.session_log_path.as_deref() {
                        append_session_log(path, &message);
                        self.refresh_session_log(true);
                    }
                }
                BrowserEvent::SessionFailed(generation, error, timed_out) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    if let Some(cancel) = self.session_probe_cancel.take() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    self.session_ready = false;
                    self.session_probe_status = None;
                    if timed_out && !self.session_auto_restart_used {
                        let restart = self.manager_control.as_mut().map(|control| {
                            control
                                .write_all(b"{\"schema_version\":1,\"command\":\"restart-app\"}\n")
                                .and_then(|()| control.flush())
                        });
                        if matches!(restart, Some(Ok(()))) {
                            self.session_auto_restart_used = true;
                            self.set_status(
                                StatusSeverity::Warning,
                                "Le contrôle a dépassé 2 min 05. Le superviseur tente une seule relance du serveur qu’il a lancé; les services déjà actifs restent intacts. Le journal montre la progression.",
                            );
                            if let Err(probe_error) = self.start_session_probe() {
                                self.session_started_at = None;
                                self.set_status(StatusSeverity::Error, probe_error);
                            }
                            self.refresh_session_log(true);
                            continue;
                        }
                    }
                    self.session_started_at = None;
                    self.refresh_session_log(true);
                    let message = self
                        .session_log_path
                        .as_ref()
                        .map_or(error.clone(), |path| {
                            format!("{error} Journal de cette tâche : {}", path.display())
                        });
                    self.set_status(StatusSeverity::Error, message);
                }
                BrowserEvent::NavigationBlocked(url) => {
                    self.set_status(
                        StatusSeverity::Warning,
                        format!("Navigation refusée : {url}"),
                    );
                }
                BrowserEvent::Popup(url) => {
                    self.set_status(
                        StatusSeverity::Warning,
                        format!("Fenêtre secondaire refusée : {url}"),
                    );
                }
                BrowserEvent::DownloadBlocked(url, reason) => {
                    self.set_status(
                        StatusSeverity::Warning,
                        format!("Téléchargement refusé depuis {url} : {reason}"),
                    );
                }
                BrowserEvent::DownloadStarted(url) => {
                    self.set_status(
                        StatusSeverity::Info,
                        format!("Téléchargement démarré depuis {url}."),
                    );
                }
                BrowserEvent::Download(url, path, success) => {
                    let (severity, message) = match (success, path) {
                        (true, Some(path)) => {
                            self.last_download = Some(PathBuf::from(&path));
                            (
                                StatusSeverity::Success,
                                format!(
                                    "Téléchargement terminé depuis {} · {}",
                                    safe_url_label(&url),
                                    path
                                ),
                            )
                        }
                        (true, None) => (
                            StatusSeverity::Error,
                            format!(
                                "Téléchargement terminé depuis {}, mais WebView2 n’a pas fourni le chemin local; consulte le journal.",
                                safe_url_label(&url)
                            ),
                        ),
                        (false, _) => (
                            StatusSeverity::Warning,
                            format!("Téléchargement interrompu depuis {}.", safe_url_label(&url)),
                        ),
                    };
                    self.set_status(severity, message);
                }
                BrowserEvent::LifecycleResult(
                    session_id,
                    request_id,
                    operation,
                    status,
                    pending_count,
                ) => {
                    let matches_pending = self.pending_lifecycle.as_ref().is_some_and(|pending| {
                        pending.request_id == request_id && pending.operation == operation
                    }) && self.session_instance_id.as_deref()
                        == Some(session_id.as_str());
                    if !matches_pending {
                        continue;
                    }
                    self.pending_lifecycle = None;
                    self.lifecycle_recovery_available = false;
                    if lifecycle_ack_is_safe(&operation, &status, pending_count) {
                        if operation == "close" {
                            self.close_ready = true;
                            self.set_status(
                                StatusSeverity::Success,
                                "Les documents sont synchronisés dans D1; fermeture sûre.",
                            );
                        } else if operation == "reload" {
                            if let Some(view) = host.view(crate::webview_host::Surface::Tools) {
                                if let Err(error) = view.reload() {
                                    self.lifecycle_recovery_available = true;
                                    self.set_status(StatusSeverity::Error, format!(
                                        "Les documents sont protégés, mais le rechargement WebView2 a échoué : {error}"
                                    ));
                                    continue;
                                }
                            } else {
                                self.set_status(StatusSeverity::Error, "Les documents sont synchronisés, mais la vue /tools a disparu avant le rechargement.");
                                continue;
                            }
                            self.set_status(
                                StatusSeverity::Success,
                                "Les documents sont synchronisés; rechargement lancé.",
                            );
                        } else if operation == "surface-change" {
                            self.surface_change_result = Some(true);
                            self.set_status(StatusSeverity::Success, "Les documents sont synchronisés dans D1; changement d’interface autorisé.");
                        }
                    } else {
                        let (severity, message) = match status.as_str() {
                            "cached" if pending_count > 0 => (StatusSeverity::Warning, format!("Action retenue : D1 n’a pas confirmé la sauvegarde; {pending_count} élément(s) restent en attente dans la copie locale. La page /tools reste ouverte.")),
                            "cached" => (StatusSeverity::Warning, "Action retenue : D1 n’a pas confirmé l’état de synchronisation. La page /tools reste ouverte.".to_owned()),
                            "failed" => (StatusSeverity::Error, "Action retenue : la vérification de sauvegarde a échoué. La page /tools reste ouverte.".to_owned()),
                            _ => (StatusSeverity::Error, format!("Action retenue : l’accusé de sauvegarde est incohérent ({pending_count} élément(s) en attente). La page /tools reste ouverte.")),
                        };
                        self.set_status(severity, message);
                        if operation == "surface-change" {
                            self.surface_change_result = Some(false);
                        }
                    }
                }
            }
        }
        if self
            .pending_lifecycle
            .as_ref()
            .is_some_and(|pending| pending.started.elapsed() > Duration::from_secs(25))
        {
            let pending = self.pending_lifecycle.take();
            let operation = pending
                .as_ref()
                .map(|pending| pending.operation)
                .unwrap_or("fermeture");
            if operation == "surface-change" {
                self.surface_change_result = Some(false);
            }
            self.set_status(StatusSeverity::Warning, format!(
                "Le contrôle de sauvegarde avant {operation} n’a pas répondu. Le document reste ouvert; une récupération est disponible."
            ));
            self.lifecycle_recovery_available = true;
        }
    }

    fn invalidate_session_probe(&mut self) {
        self.session_probe_generation = self.session_probe_generation.wrapping_add(1);
        if let Some(cancel) = self.session_probe_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    fn request_lifecycle(
        &mut self,
        operation: &'static str,
        host: &crate::webview_host::EmbeddedWebViewHost,
    ) {
        if self.pending_lifecycle.is_some() {
            self.set_status(
                StatusSeverity::Info,
                "Une vérification de sauvegarde est déjà en cours.",
            );
            return;
        }
        let Some(view) = host.view(crate::webview_host::Surface::Tools) else {
            match operation {
                "close" => self.close_ready = true,
                "surface-change" => self.surface_change_result = Some(true),
                "reload" => self.set_status(
                    StatusSeverity::Error,
                    "Impossible de recharger /tools : la vue intégrée n’est pas ouverte.",
                ),
                _ => self.set_status(
                    StatusSeverity::Error,
                    format!("Opération Tools non reconnue : {operation}."),
                ),
            }
            return;
        };
        if !self.document_load_finished {
            self.set_status(
                StatusSeverity::Warning,
                "Le document /tools n’a pas fini de charger; attends sa fin avant cette action.",
            );
            return;
        }
        let Some(session_id) = &self.session_instance_id else {
            self.set_status(
                StatusSeverity::Error,
                "La session Tools n’a pas d’identifiant vérifié; sauvegarde contrôlée impossible.",
            );
            if operation == "surface-change" {
                self.surface_change_result = Some(false);
            }
            return;
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let detail = serde_json::json!({
            "schema_version": 1,
            "session_id": session_id,
            "request_id": request_id,
            "operation": operation,
        });
        let detail = match serde_json::to_string(&detail) {
            Ok(detail) => detail,
            Err(error) => {
                self.set_status(
                    StatusSeverity::Error,
                    format!("Impossible de préparer le contrôle de sauvegarde : {error}"),
                );
                if operation == "surface-change" {
                    self.surface_change_result = Some(false);
                }
                return;
            }
        };
        let script = format!(
            "window.dispatchEvent(new CustomEvent('track-content:desktop-lifecycle',{{detail:{detail}}}));"
        );
        match view.evaluate_script(&script) {
            Ok(()) => {
                self.pending_lifecycle = Some(PendingLifecycle {
                    request_id,
                    operation,
                    started: Instant::now(),
                });
                self.set_status(
                    StatusSeverity::Info,
                    format!("Synchronisation des documents avant {operation}…"),
                );
            }
            Err(error) => {
                self.lifecycle_recovery_available = true;
                self.set_status(
                    StatusSeverity::Error,
                    format!("La page n’a pas accepté le contrôle de sauvegarde : {error}"),
                );
                if operation == "surface-change" {
                    self.surface_change_result = Some(false);
                }
            }
        }
    }

    fn open(
        &mut self,
        frame: &eframe::Frame,
        rect: egui::Rect,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Result<(), String> {
        let runtime_version = wry::webview_version().map_err(|error| {
            format!("Runtime Microsoft Edge WebView2 absent ou indisponible : {error}. Il doit être installé séparément.")
        })?;
        let restore_url = if self.current_url.is_empty() {
            TOOLS_URL
        } else {
            self.current_url.as_str()
        };
        let initial_url = tools_navigation_url(restore_url)?;
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| {
                "LOCALAPPDATA absent : le profil Tools ne peut pas être créé.".to_owned()
            })?;
        let profile = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("tools-profile");
        std::fs::create_dir_all(&profile).map_err(|error| {
            format!(
                "Impossible de créer le profil Tools {} : {error}",
                profile.display()
            )
        })?;
        let downloads = tools_download_directory().ok_or_else(|| {
            "LOCALAPPDATA absent : le dossier de téléchargement Tools ne peut pas être créé."
                .to_owned()
        })?;
        std::fs::create_dir_all(&downloads)
            .map_err(|error| format!("Dossier de téléchargements Tools indisponible : {error}"))?;
        let mut context = self
            .context
            .take()
            .unwrap_or_else(|| wry::WebContext::new(Some(profile)));
        let nav_tx = self.event_tx.clone();
        let blocked_tx = self.event_tx.clone();
        let popup_tx = self.event_tx.clone();
        let download_tx = self.event_tx.clone();
        let download_complete_tx = self.event_tx.clone();
        let lifecycle_tx = self.event_tx.clone();
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_url(initial_url.as_str())
            .with_bounds(browser_bounds(rect))
            .with_focused(true)
            .with_clipboard(true)
            .with_navigation_handler(move |target| {
                if tools_navigation_url(&target).is_ok() {
                    true
                } else {
                    let _ =
                        blocked_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                    false
                }
            })
            .with_on_page_load_handler(move |event, target| {
                if matches!(event, wry::PageLoadEvent::Finished) {
                    let _ = nav_tx.send(BrowserEvent::Navigated(target));
                }
            })
            .with_ipc_handler(move |request| {
                if tools_navigation_url(&request.uri().to_string()).is_err() {
                    return;
                }
                let Ok(message) = serde_json::from_str::<WebLifecycleMessage>(request.body())
                else {
                    return;
                };
                if message.schema_version != 1
                    || message.session_id.is_empty()
                    || message.request_id.len() != 36
                    || !matches!(
                        message.operation.as_str(),
                        "close" | "reload" | "surface-change"
                    )
                    || !matches!(message.status.as_str(), "saved" | "cached" | "failed")
                    || message.pending_count > 1_000_000
                {
                    return;
                }
                let _ = lifecycle_tx.send(BrowserEvent::LifecycleResult(
                    message.session_id,
                    message.request_id,
                    message.operation,
                    message.status,
                    message.pending_count,
                ));
            })
            .with_new_window_req_handler(move |target, _features| {
                let _ = popup_tx.send(BrowserEvent::Popup(safe_url_label(&target)));
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(move |target, suggested| {
                let Some(path) = tools_download_name(suggested, &downloads) else {
                    let _ = download_tx.send(BrowserEvent::DownloadBlocked(
                        safe_url_label(&target),
                        tools_download_rejection(suggested),
                    ));
                    return false;
                };
                *suggested = path;
                let _ = download_tx.send(BrowserEvent::DownloadStarted(safe_url_label(&target)));
                true
            })
            .with_download_completed_handler(move |target, path, success| {
                let _ = download_complete_tx.send(BrowserEvent::Download(
                    target,
                    path.map(|value| value.display().to_string()),
                    success,
                ));
            });
        let built = builder.build_as_child(frame);
        self.context = Some(context);
        let view = built.map_err(|error| {
            format!("WebView2 n’a pas pu ouvrir /tools dans son profil dédié : {error}")
        })?;
        host.install(crate::webview_host::Surface::Tools, view);
        self.current_url = initial_url.to_string();
        self.document_load_finished = false;
        self.lifecycle_recovery_available = false;
        self.set_status(
            StatusSeverity::Info,
            format!("Chargement de /tools (WebView2 {runtime_version})."),
        );
        Ok(())
    }
}

#[cfg(test)]
mod lifecycle_ack_tests {
    use super::lifecycle_ack_is_safe;

    #[test]
    fn only_fully_synced_acknowledgements_allow_desktop_transitions() {
        for operation in ["close", "reload", "surface-change"] {
            assert!(lifecycle_ack_is_safe(operation, "saved", 0));
            assert!(!lifecycle_ack_is_safe(operation, "saved", 1));
            assert!(!lifecycle_ack_is_safe(operation, "cached", 0));
            assert!(!lifecycle_ack_is_safe(operation, "failed", 0));
        }
        assert!(!lifecycle_ack_is_safe("other", "saved", 0));
    }
}

#[cfg(windows)]
impl Drop for Workspace {
    fn drop(&mut self) {
        self.invalidate_session_probe();
        if let Some(mut control) = self.manager_control.take() {
            let _ = control.write_all(b"{\"schema_version\":1,\"command\":\"shutdown\"}\n");
            let _ = control.flush();
        }
    }
}

#[cfg(windows)]
fn desktop_source_root() -> Result<PathBuf, String> {
    let current = std::env::current_dir().ok();
    let executable = std::env::current_exe().ok();
    let candidates = current
        .iter()
        .flat_map(|path| path.ancestors())
        .chain(executable.iter().flat_map(|path| path.ancestors()));
    for candidate in candidates {
        if candidate.join("app/tools/page.tsx").is_file()
            && candidate.join("tools/dev-local.mjs").is_file()
            && candidate.join("package.json").is_file()
        {
            return Ok(candidate.to_path_buf());
        }
    }
    Err("Impossible de trouver le dépôt Track Content depuis le dossier ou l’exécutable courant. Lance le binaire depuis le dépôt existant.".to_owned())
}

#[cfg(windows)]
fn tools_download_directory() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("TrackContent")
            .join("Desktop")
            .join("tools-downloads"),
    )
}

#[cfg(windows)]
fn browser_bounds(rect: egui::Rect) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(rect.left().max(0.0), rect.top().max(0.0)).into(),
        size: wry::dpi::LogicalSize::new(rect.width().max(1.0), rect.height().max(1.0)).into(),
    }
}

fn safe_url_label(value: &str) -> String {
    url::Url::parse(value)
        .ok()
        .map(|url| format!("{}{}", url.host_str().unwrap_or("site"), url.path()))
        .unwrap_or_else(|| "page inconnue".to_owned())
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct Workspace;

#[cfg(not(windows))]
impl Workspace {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Option<egui::Rect> {
        ui.heading("Outils web");
        ui.centered_and_justified(|ui| {
            ui.label("La vue intégrée WebView2 est disponible sur la cible Windows.");
        });
        None
    }

    pub fn sync_browser(
        &mut self,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
    }

    pub fn request_safe_close(
        &mut self,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        true
    }

    pub fn take_close_ready(&mut self) -> bool {
        false
    }

    pub fn request_prepare_hide(
        &mut self,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        true
    }

    pub fn take_surface_change_result(&mut self) -> Option<bool> {
        None
    }

    pub fn needs_polling(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compatible_tools_session, lifecycle_recovery_action_available,
        session_probe_event_is_current, tools_download_name, tools_navigation_url,
    };
    use std::path::Path;

    #[test]
    fn late_session_events_are_ignored_after_cancel_or_retry() {
        let old_attempt = 7;
        let current_attempt = 8;

        assert!(!session_probe_event_is_current(
            old_attempt,
            current_attempt,
            true
        ));
        assert!(!session_probe_event_is_current(
            current_attempt,
            current_attempt,
            false
        ));
        assert!(session_probe_event_is_current(
            current_attempt,
            current_attempt,
            true
        ));
    }

    #[test]
    fn recovery_is_available_only_for_unconfirmed_or_unresponsive_views() {
        assert!(lifecycle_recovery_action_available(false, false, false));
        assert!(!lifecycle_recovery_action_available(true, false, false));
        assert!(lifecycle_recovery_action_available(true, true, false));
        assert!(!lifecycle_recovery_action_available(false, true, true));
        assert!(!lifecycle_recovery_action_available(true, true, true));
    }

    #[test]
    fn tools_route_allows_only_the_fixed_loopback_origin_and_tools_path() {
        assert!(tools_navigation_url("http://127.0.0.1:3100/tools?tool=reuse").is_ok());
        assert!(tools_navigation_url("http://127.0.0.1:3100/tools/").is_ok());
        assert!(tools_navigation_url("http://127.0.0.1:3100/studio").is_err());
        assert!(tools_navigation_url("http://localhost:3100/tools").is_err());
        assert!(tools_navigation_url("http://127.0.0.1:3101/tools").is_err());
        assert!(tools_navigation_url("https://example.com/tools").is_err());
        assert!(tools_navigation_url("javascript:alert(1)").is_err());
        assert!(tools_navigation_url("http://user@127.0.0.1:3100/tools").is_err());
    }

    #[test]
    fn session_requires_tools_protocol_owner_and_a_live_local_d1_binding() {
        let value = serde_json::json!({
            "schema_version": 1,
            "service_id": "track-content-web-dev",
            "protocol_version": 1,
            "environment": "development",
            "tools_path": "/tools",
            "instance_id": "123e4567-e89b-42d3-a456-426614174000",
            "owner_key": "local-dev-user",
            "persistence": {"kind": "cloudflare-d1", "ready": true, "mode": "local-development"}
        });
        assert_eq!(
            compatible_tools_session(&value).unwrap(),
            (
                "123e4567-e89b-42d3-a456-426614174000".to_owned(),
                "local-dev-user".to_owned()
            )
        );
        let mut invalid = value.clone();
        invalid["persistence"]["ready"] = serde_json::json!(false);
        assert!(compatible_tools_session(&invalid).is_err());
        invalid = value;
        invalid["tools_path"] = serde_json::json!("/studio");
        assert!(compatible_tools_session(&invalid).is_err());
        invalid = serde_json::json!({
            "schema_version": 1,
            "service_id": "track-content-web-dev",
            "protocol_version": 1,
            "environment": "development",
            "tools_path": "/tools",
            "instance_id": "x';window.location='https://example.invalid",
            "owner_key": "local-dev-user",
            "persistence": {"kind": "cloudflare-d1", "ready": true, "mode": "local-development"}
        });
        assert!(compatible_tools_session(&invalid).is_err());
    }

    #[test]
    fn downloads_are_renamed_under_the_app_directory_and_restricted_by_extension() {
        let root = Path::new("C:/Users/test/TrackContent/Desktop/tools-downloads");
        let safe = tools_download_name(Path::new("../../prompt with spaces.JSON"), root).unwrap();
        assert_eq!(safe.parent(), Some(root));
        assert_eq!(
            safe.extension().and_then(|value| value.to_str()),
            Some("json")
        );
        assert!(tools_download_name(Path::new("report.exe"), root).is_none());
        assert!(tools_download_name(Path::new("no-extension"), root).is_none());
        assert!(tools_download_name(Path::new("voice-preview.wav"), root).is_some());
        assert!(tools_download_name(Path::new("illustration.svg"), root).is_some());
    }
}
