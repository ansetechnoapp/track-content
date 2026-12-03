//! Native UI and non-blocking background workers for the Gemini Google Drive editing bridge.
//!
//! All filesystem scanning, timeline context export, contact-sheet rendering,
//! proposal import, Drive probing, OAuth loopback handshakes, SQLite
//! persistence, 5-minute auto-sync cycles, and manual refreshes run on
//! dedicated worker threads (never on the egui thread).

use super::workspace_screens_ui::{
    SettingsDashboardTab, dashboard_card_sized, dashboard_card_surface,
    dashboard_card_with_header_right, dashboard_danger_button, dashboard_primary_button,
    dashboard_row_divider, dashboard_secondary_button, dashboard_segmented_option,
    dashboard_segmented_track, dashboard_setting_row, dashboard_status_badge,
    dashboard_subsurface, dashboard_toggle_switch, set_settings_dashboard_tab,
};
use super::{Database, TrackContentApp, egui, mpsc};
use crate::google_drive::QuickSyncResult;
use crate::google_drive::auto_sync::AutoSyncOutcome;
use crate::google_drive::editing_bridge::{
    DiscoveredGeminiProposal, ProposalImportReceipt, import_proposal_for_folder,
    list_project_proposals_for_folder,
};
use crate::google_drive::types::{
    ConflictPolicy, DriveBackendKind, DriveDetectionStatus, GoogleDriveConfig,
    MAX_AUTO_SYNC_INTERVAL_SECS, MIN_AUTO_SYNC_INTERVAL_SECS,
};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

enum GoogleDriveJobResult {
    Loaded {
        config: GoogleDriveConfig,
        detection: DriveDetectionStatus,
    },
    SavedConfig {
        config: GoogleDriveConfig,
        detection: DriveDetectionStatus,
    },
    ImportedOAuthClient {
        result: Result<(GoogleDriveConfig, DriveDetectionStatus, bool), String>,
    },
    OAuthConnected {
        detection: DriveDetectionStatus,
        result: Result<String, String>,
    },
    OAuthDisconnected {
        detection: DriveDetectionStatus,
        result: Result<String, String>,
    },
    PickedRootFolder(Option<PathBuf>),
    Probed(Result<String, String>),
    SilentProbed(Result<String, String>),
    ProposalsScanned {
        folder_id: String,
        proposals: Vec<DiscoveredGeminiProposal>,
    },
    ImportedProposal {
        folder_id: String,
        result: Result<ProposalImportReceipt, String>,
        proposals: Vec<DiscoveredGeminiProposal>,
    },
    QuickSynced {
        folder_id: String,
        result: Result<QuickSyncResult, String>,
        proposals: Vec<DiscoveredGeminiProposal>,
    },
    AutoSynced {
        folder_id: String,
        result: Result<AutoSyncOutcome, String>,
        proposals: Vec<DiscoveredGeminiProposal>,
    },
    OpenedMirrorFolder(Result<String, String>),
}

fn parse_probe_identity(message: &str) -> Option<String> {
    let (_, after_colon) = message.split_once(':')?;
    let candidate = after_colon
        .split('(')
        .next()
        .map(str::trim)
        .unwrap_or_default();
    if !candidate.is_empty() && candidate.contains('@') {
        Some(candidate.to_owned())
    } else {
        None
    }
}

fn format_interval_label(secs: u64) -> String {
    if secs >= 60 && secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

fn backend_short_label(kind: DriveBackendKind) -> &'static str {
    match kind {
        DriveBackendKind::ApiV3 => "API v3",
        DriveBackendKind::DesktopFolder => "Drive Desktop",
    }
}

fn enabled_bridge_module_count(config: &GoogleDriveConfig) -> usize {
    let s = &config.scope;
    [
        s.export_editing_context,
        s.export_contact_sheet,
        s.include_documents,
        s.generate_gemini_index,
    ]
    .into_iter()
    .filter(|flag| *flag)
    .count()
}

pub(super) struct GoogleDriveUiState {
    initialized: bool,
    startup_probe_attempted: bool,
    proposals_scan_pending: bool,
    pub(super) config: GoogleDriveConfig,
    saved_config: GoogleDriveConfig,
    api_v3_client_secret_draft: String,
    detection: Option<DriveDetectionStatus>,
    active_job_label: Option<String>,
    job_rx: Option<Receiver<GoogleDriveJobResult>>,
    feedback: Option<Result<String, String>>,
    last_probe_info: Option<String>,
    active_folder_id: String,
    selected_conflict_policy: ConflictPolicy,
    proposals: Vec<DiscoveredGeminiProposal>,
    last_auto_sync_at: Option<Instant>,
    last_auto_sync_summary: Option<String>,
    last_backend: Option<DriveBackendKind>,
    last_used_fallback: bool,
    last_conflict_count: usize,
    last_error: Option<String>,
    #[cfg(windows)]
    popover_open: bool,
    #[cfg(windows)]
    popover_rect: Option<egui::Rect>,
}

impl Default for GoogleDriveUiState {
    fn default() -> Self {
        let default_cfg = GoogleDriveConfig::default();
        Self {
            initialized: false,
            startup_probe_attempted: false,
            proposals_scan_pending: false,
            config: default_cfg.clone(),
            saved_config: default_cfg,
            api_v3_client_secret_draft: String::new(),
            detection: None,
            active_job_label: None,
            job_rx: None,
            feedback: None,
            last_probe_info: None,
            active_folder_id: String::new(),
            selected_conflict_policy: ConflictPolicy::Skip,
            proposals: Vec::new(),
            last_auto_sync_at: None,
            last_auto_sync_summary: None,
            last_backend: None,
            last_used_fallback: false,
            last_conflict_count: 0,
            last_error: None,
            #[cfg(windows)]
            popover_open: false,
            #[cfg(windows)]
            popover_rect: None,
        }
    }
}

impl TrackContentApp {
    fn active_google_drive_project(&self) -> Option<(String, String)> {
        if !self.shell.project_id.is_empty()
            && let Some(project) = self
                .project_catalog
                .registry_projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id && !project.archived)
            && !project.folder_id.trim().is_empty()
        {
            return Some((project.folder_id.clone(), project.title.clone()));
        }
        if let Some(view) = self.dossier.view.as_ref()
            && !view.summary.folder_id.trim().is_empty()
        {
            return Some((view.summary.folder_id.clone(), view.summary.title.clone()));
        }
        None
    }

    fn pending_gemini_proposal_count(&self) -> usize {
        self.shell
            .google_drive
            .proposals
            .iter()
            .filter(|proposal| !proposal.already_imported)
            .count()
    }

    fn sync_active_google_drive_folder(&mut self, folder_id: &str) {
        if self.shell.google_drive.active_folder_id != folder_id {
            self.shell.google_drive.active_folder_id = folder_id.to_owned();
            self.shell.google_drive.proposals.clear();
            self.shell.google_drive.proposals_scan_pending = !folder_id.trim().is_empty();
            self.shell.google_drive.last_auto_sync_at = None;
            self.shell.google_drive.last_auto_sync_summary = None;
            self.shell.google_drive.last_backend = None;
            self.shell.google_drive.last_used_fallback = false;
            self.shell.google_drive.last_conflict_count = 0;
            self.shell.google_drive.last_error = None;
        }
    }

    fn is_google_drive_ready(&self) -> bool {
        let Some(detection) = self.shell.google_drive.detection.as_ref() else {
            return false;
        };
        let api_ready = detection.api_v3_token_present
            && !self
                .shell
                .google_drive
                .config
                .api_v3_client_id
                .trim()
                .is_empty();
        let desktop_ready = detection.configured_root_accessible;
        match self.shell.google_drive.config.backend {
            DriveBackendKind::ApiV3 => {
                api_ready || (self.shell.google_drive.config.fallback_to_desktop && desktop_ready)
            }
            DriveBackendKind::DesktopFolder => {
                desktop_ready || (self.shell.google_drive.config.fallback_to_desktop && api_ready)
            }
        }
    }

    fn is_google_drive_configured(&self) -> bool {
        let api_configured = !self
            .shell
            .google_drive
            .config
            .api_v3_client_id
            .trim()
            .is_empty();
        let desktop_configured = !self
            .shell
            .google_drive
            .config
            .desktop_root_path
            .trim()
            .is_empty();
        match self.shell.google_drive.config.backend {
            DriveBackendKind::ApiV3 => {
                api_configured
                    || (self.shell.google_drive.config.fallback_to_desktop && desktop_configured)
            }
            DriveBackendKind::DesktopFolder => {
                desktop_configured
                    || (self.shell.google_drive.config.fallback_to_desktop && api_configured)
            }
        }
    }

    pub(super) fn google_drive_dashboard_kpi(
        &self,
        ui: &egui::Ui,
    ) -> (egui::Color32, String, String) {
        let busy = self.shell.google_drive.job_rx.is_some();
        let ready = self.is_google_drive_ready();
        let identity = self
            .shell
            .google_drive
            .last_probe_info
            .as_deref()
            .and_then(parse_probe_identity);

        if busy {
            return (
                crate::ui_theme::accent(ui),
                "Actualisation…".to_owned(),
                self.shell
                    .google_drive
                    .active_job_label
                    .clone()
                    .unwrap_or_else(|| "Échange Gemini en cours".to_owned()),
            );
        }
        if !ready {
            return (
                crate::ui_theme::warning(ui),
                "À configurer".to_owned(),
                "Connecte ton compte Google".to_owned(),
            );
        }
        if self.shell.google_drive.last_conflict_count > 0 {
            return (
                crate::ui_theme::error(ui),
                format!("{} conflit(s)", self.shell.google_drive.last_conflict_count),
                "Arbitrage requis sur le projet".to_owned(),
            );
        }
        if self.shell.google_drive.last_used_fallback {
            return (
                crate::ui_theme::warning(ui),
                "Secours Desktop".to_owned(),
                "Bascule hybride active".to_owned(),
            );
        }

        let detail = identity.unwrap_or_else(|| match self.shell.google_drive.config.backend {
            DriveBackendKind::ApiV3 => "Pont API Google Drive v3 prêt".to_owned(),
            DriveBackendKind::DesktopFolder => "Pont Drive Desktop prêt".to_owned(),
        });

        (crate::ui_theme::success(ui), "Connecté".to_owned(), detail)
    }

    pub(super) fn google_drive_auto_sync_kpi(
        &self,
        ui: &egui::Ui,
    ) -> (egui::Color32, String, String) {
        let cfg = &self.shell.google_drive.config;
        let pending = self.pending_gemini_proposal_count();
        let modules = enabled_bridge_module_count(cfg);
        let subtitle = if pending > 0 {
            format!("{pending} proposition(s) Gemini prête(s)")
        } else {
            format!("Contexte montage · {modules}/4 actifs")
        };
        if cfg.auto_sync_enabled && self.is_google_drive_ready() {
            (
                if pending > 0 {
                    crate::ui_theme::accent(ui)
                } else {
                    crate::ui_theme::success(ui)
                },
                format!("Auto · {}", format_interval_label(cfg.auto_sync_interval_secs)),
                subtitle,
            )
        } else if cfg.auto_sync_enabled {
            (
                crate::ui_theme::warning(ui),
                "En attente".to_owned(),
                subtitle,
            )
        } else {
            (
                ui.visuals().weak_text_color(),
                "Mode manuel".to_owned(),
                subtitle,
            )
        }
    }

    fn spawn_quick_sync(&mut self, folder_id: &str) {
        let folder = folder_id.to_owned();
        let conflict_policy = self.shell.google_drive.selected_conflict_policy;
        self.spawn_google_drive_job("Actualisation du pont Gemini en cours…", move || {
            let result = crate::google_drive::sync_project_now(&folder, None, conflict_policy);
            let proposals = list_project_proposals_for_folder(&folder).unwrap_or_default();
            GoogleDriveJobResult::QuickSynced {
                folder_id: folder,
                result,
                proposals,
            }
        });
    }

    fn spawn_import_proposal(&mut self, folder_id: &str, file_name: String) {
        let folder = folder_id.to_owned();
        self.spawn_google_drive_job("Import de la proposition Gemini…", move || {
            let result = import_proposal_for_folder(&folder, &file_name);
            let proposals = list_project_proposals_for_folder(&folder).unwrap_or_default();
            GoogleDriveJobResult::ImportedProposal {
                folder_id: folder,
                result,
                proposals,
            }
        });
    }

    fn spawn_open_drive_target(&mut self, folder_id: &str, project_title: &str) {
        let config = self.shell.google_drive.config.clone();
        let folder = folder_id.to_owned();
        let title = project_title.to_owned();
        self.spawn_google_drive_job("Ouverture du projet sur Google Drive…", move || {
            let open_result =
                crate::google_drive::open_project_drive_target(&config, &folder, &title);
            GoogleDriveJobResult::OpenedMirrorFolder(open_result)
        });
    }

    fn spawn_save_google_drive_config(&mut self, config: GoogleDriveConfig, draft_secret: String) {
        self.spawn_google_drive_job(
            "Enregistrement de la configuration Google Drive…",
            move || {
                let save_result = (|| -> Result<(), String> {
                    if !draft_secret.trim().is_empty() {
                        crate::google_drive::oauth::save_client_secret(&draft_secret)?;
                    }
                    let mut db = Database::open()?;
                    crate::google_drive::save_config(&mut db, &config)
                })();
                match save_result {
                    Ok(()) => {
                        let detection = crate::google_drive::detect_environment(&config);
                        GoogleDriveJobResult::SavedConfig { config, detection }
                    }
                    Err(error) => GoogleDriveJobResult::Probed(Err(error)),
                }
            },
        );
    }

    pub(super) fn poll_google_drive_io(&mut self, ctx: &egui::Context) {
        self.ensure_google_drive_initialized();
        if let Some((folder_id, _)) = self.active_google_drive_project() {
            self.sync_active_google_drive_folder(&folder_id);
        }

        let completed = match self.shell.google_drive.job_rx.as_ref() {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.shell.google_drive.job_rx = None;
                    self.shell.google_drive.active_job_label = None;
                    let msg = "Le worker Google Drive s’est arrêté de manière inattendue.".to_owned();
                    self.shell.google_drive.last_error = Some(msg.clone());
                    self.shell.google_drive.feedback = Some(Err(msg));
                    ctx.request_repaint();
                    None
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                    None
                }
            },
            None => None,
        };

        if let Some(result) = completed {
            self.shell.google_drive.job_rx = None;
            self.shell.google_drive.active_job_label = None;

            match result {
                GoogleDriveJobResult::Loaded { config, detection } => {
                    self.shell.google_drive.saved_config = config.clone();
                    self.shell.google_drive.config = config;
                    self.shell.google_drive.detection = Some(detection);
                }
                GoogleDriveJobResult::SavedConfig { config, detection } => {
                    self.shell.google_drive.saved_config = config.clone();
                    self.shell.google_drive.config = config;
                    self.shell.google_drive.api_v3_client_secret_draft.clear();
                    self.shell.google_drive.detection = Some(detection);
                    self.shell.google_drive.last_auto_sync_at = None;
                    self.shell.google_drive.last_error = None;
                    self.shell.google_drive.startup_probe_attempted = false;
                    self.shell.google_drive.feedback = Some(Ok(
                        "Configuration du pont Gemini enregistrée sur ce profil.".to_owned(),
                    ));
                }
                GoogleDriveJobResult::ImportedOAuthClient { result } => match result {
                    Ok((config, detection, has_secret)) => {
                        self.shell.google_drive.saved_config = config.clone();
                        self.shell.google_drive.config = config;
                        self.shell.google_drive.api_v3_client_secret_draft.clear();
                        self.shell.google_drive.detection = Some(detection);
                        self.shell.google_drive.last_error = None;
                        self.shell.google_drive.feedback = Some(Ok(if has_secret {
                            "Client OAuth importé (identifiant + secret stocké dans le coffre Windows). Clique maintenant sur « Connecter mon compte Google »."
                                .to_owned()
                        } else {
                            "Client OAuth importé. Clique maintenant sur « Connecter mon compte Google »."
                                .to_owned()
                        }));
                    }
                    Err(error) => {
                        self.shell.google_drive.last_error = Some(error.clone());
                        self.shell.google_drive.feedback = Some(Err(error));
                    }
                },
                GoogleDriveJobResult::OAuthConnected { detection, result } => {
                    self.shell.google_drive.detection = Some(detection);
                    self.shell.google_drive.last_auto_sync_at = None;
                    if let Ok(msg) = &result {
                        self.shell.google_drive.last_probe_info = Some(msg.clone());
                        self.shell.google_drive.startup_probe_attempted = true;
                    }
                    self.shell.google_drive.last_error = result.as_ref().err().cloned();
                    self.shell.google_drive.feedback = Some(result);
                }
                GoogleDriveJobResult::OAuthDisconnected { detection, result } => {
                    self.shell.google_drive.detection = Some(detection);
                    self.shell.google_drive.last_probe_info = None;
                    self.shell.google_drive.startup_probe_attempted = false;
                    self.shell.google_drive.last_error = result.as_ref().err().cloned();
                    self.shell.google_drive.feedback = Some(result);
                }
                GoogleDriveJobResult::PickedRootFolder(Some(path)) => {
                    self.shell.google_drive.config.desktop_root_path = path.display().to_string();
                    self.shell.google_drive.feedback = Some(Ok(
                        "Dossier sélectionné. Clique sur « Enregistrer » pour valider ce réglage."
                            .to_owned(),
                    ));
                }
                GoogleDriveJobResult::PickedRootFolder(None) => {}
                GoogleDriveJobResult::Probed(result) => {
                    if let Ok(msg) = &result {
                        self.shell.google_drive.last_probe_info = Some(msg.clone());
                        self.shell.google_drive.startup_probe_attempted = true;
                    }
                    self.shell.google_drive.last_error = result.as_ref().err().cloned();
                    self.shell.google_drive.feedback = Some(result);
                }
                GoogleDriveJobResult::SilentProbed(result) => {
                    if let Ok(msg) = result {
                        self.shell.google_drive.last_probe_info = Some(msg);
                    }
                }
                GoogleDriveJobResult::ProposalsScanned {
                    folder_id,
                    proposals,
                } => {
                    if folder_id == self.shell.google_drive.active_folder_id {
                        self.shell.google_drive.proposals = proposals;
                    }
                }
                GoogleDriveJobResult::ImportedProposal {
                    folder_id,
                    result,
                    proposals,
                } => {
                    if folder_id == self.shell.google_drive.active_folder_id {
                        self.shell.google_drive.proposals = proposals;
                    }
                    match result {
                        Ok(receipt) => {
                            self.shell.google_drive.last_error = None;
                            self.shell.google_drive.feedback =
                                Some(Ok(receipt.feedback_summary()));
                            self.dossier.initialized = false;
                        }
                        Err(error) => {
                            self.shell.google_drive.last_error = Some(error.clone());
                            self.shell.google_drive.feedback = Some(Err(error));
                        }
                    }
                }
                GoogleDriveJobResult::QuickSynced {
                    folder_id,
                    result,
                    proposals,
                } => {
                    self.shell.google_drive.last_auto_sync_at = Some(Instant::now());
                    if folder_id == self.shell.google_drive.active_folder_id
                        || self.shell.google_drive.active_folder_id.is_empty()
                    {
                        self.shell.google_drive.proposals = proposals;
                        match result {
                            Ok(outcome) => {
                                self.shell.google_drive.last_backend = Some(outcome.backend);
                                self.shell.google_drive.last_used_fallback = outcome.used_fallback;
                                self.shell.google_drive.last_conflict_count =
                                    outcome.conflict_count;
                                self.shell.google_drive.last_error = None;
                                let suffix = if outcome.used_fallback {
                                    outcome
                                        .fallback_reason
                                        .as_deref()
                                        .map(|r| format!(" · {r}"))
                                        .unwrap_or_else(|| " · secours Drive Desktop".to_owned())
                                } else {
                                    String::new()
                                };
                                let summary = if let Some(report) = outcome.report {
                                    let pushed = report.pushed_files.len();
                                    let pulled = report.pulled_files.len();
                                    let copies = report.conflict_copies_created.len();
                                    let skipped = report.skipped_conflicts.len();
                                    if pulled > 0 || copies > 0 {
                                        self.dossier.initialized = false;
                                    }
                                    format!(
                                        "Pont actualisé · {pushed} envoyé(s), {pulled} reçu(s), {skipped} conflit(s){suffix}"
                                    )
                                } else if outcome.conflict_count > 0 {
                                    format!(
                                        "Aucun transfert auto · {} fichier(s) à jour, {} conflit(s) à arbitrer{suffix}",
                                        outcome.unchanged_count, outcome.conflict_count
                                    )
                                } else {
                                    format!(
                                        "Contexte montage à jour ({} fichier(s)){suffix}",
                                        outcome.unchanged_count
                                    )
                                };
                                self.shell.google_drive.last_auto_sync_summary =
                                    Some(summary.clone());
                                self.shell.google_drive.feedback = Some(Ok(summary));
                            }
                            Err(error) => {
                                self.shell.google_drive.last_error = Some(error.clone());
                                self.shell.google_drive.feedback = Some(Err(error));
                            }
                        }
                    }
                }
                GoogleDriveJobResult::AutoSynced {
                    folder_id,
                    result,
                    proposals,
                } => {
                    self.shell.google_drive.last_auto_sync_at = Some(Instant::now());
                    if folder_id == self.shell.google_drive.active_folder_id {
                        self.shell.google_drive.proposals = proposals;
                        match result {
                            Ok(AutoSyncOutcome::Disabled | AutoSyncOutcome::NotReady) => {}
                            Ok(AutoSyncOutcome::UpToDate {
                                backend,
                                used_fallback,
                                unchanged_count,
                                conflict_count,
                            }) => {
                                self.shell.google_drive.last_backend = Some(backend);
                                self.shell.google_drive.last_used_fallback = used_fallback;
                                self.shell.google_drive.last_conflict_count = conflict_count;
                                self.shell.google_drive.last_error = None;
                                let mode = if used_fallback {
                                    format!("{} · secours", backend_short_label(backend))
                                } else {
                                    backend_short_label(backend).to_owned()
                                };
                                self.shell.google_drive.last_auto_sync_summary = Some(
                                    if conflict_count > 0 {
                                        format!(
                                            "Auto-sync ({mode}) : {unchanged_count} à jour · {conflict_count} conflit(s)."
                                        )
                                    } else {
                                        format!(
                                            "Auto-sync ({mode}) : contexte à jour ({unchanged_count} fichier(s))."
                                        )
                                    },
                                );
                            }
                            Ok(AutoSyncOutcome::Synced {
                                report,
                                used_fallback,
                                fallback_reason,
                            }) => {
                                let pushed = report.pushed_files.len();
                                let pulled = report.pulled_files.len();
                                let conflicts = report.skipped_conflicts.len();
                                self.shell.google_drive.last_backend = Some(report.backend);
                                self.shell.google_drive.last_used_fallback = used_fallback;
                                self.shell.google_drive.last_conflict_count = conflicts;
                                self.shell.google_drive.last_error = None;
                                let suffix = if used_fallback {
                                    fallback_reason
                                        .map(|r| format!(" · {r}"))
                                        .unwrap_or_else(|| " · secours Drive Desktop".to_owned())
                                } else {
                                    String::new()
                                };
                                self.shell.google_drive.last_auto_sync_summary = Some(format!(
                                    "Auto-sync ({}) : {pushed} envoyé(s), {pulled} reçu(s), {conflicts} conflit(s){suffix}",
                                    backend_short_label(report.backend)
                                ));
                                if pulled > 0 {
                                    self.dossier.initialized = false;
                                }
                            }
                            Err(error) => {
                                self.shell.google_drive.last_error = Some(error.clone());
                                self.shell.google_drive.last_auto_sync_summary =
                                    Some(format!("Auto-sync en attente : {error}"));
                            }
                        }
                    }
                }
                GoogleDriveJobResult::OpenedMirrorFolder(result) => {
                    self.shell.google_drive.feedback = Some(result);
                }
            }
            ctx.request_repaint();
            return;
        }

        // Silent startup probe once connected so account email populates automatically.
        if self.shell.google_drive.initialized
            && !self.shell.google_drive.startup_probe_attempted
            && self.shell.google_drive.detection.is_some()
            && self.shell.google_drive.last_probe_info.is_none()
            && self.shell.google_drive.job_rx.is_none()
            && self.is_google_drive_ready()
        {
            self.shell.google_drive.startup_probe_attempted = true;
            let config = self.shell.google_drive.config.clone().normalized();
            self.spawn_google_drive_job("Lecture du compte Google Drive…", move || {
                GoogleDriveJobResult::SilentProbed(crate::google_drive::probe_config(&config))
            });
            return;
        }

        // Scan local Gemini proposals right after switching project.
        if self.shell.google_drive.proposals_scan_pending
            && self.shell.google_drive.job_rx.is_none()
            && !self.shell.google_drive.active_folder_id.is_empty()
        {
            self.shell.google_drive.proposals_scan_pending = false;
            let folder = self.shell.google_drive.active_folder_id.clone();
            self.spawn_google_drive_job("Vérification des propositions Gemini…", move || {
                let proposals = list_project_proposals_for_folder(&folder).unwrap_or_default();
                GoogleDriveJobResult::ProposalsScanned {
                    folder_id: folder,
                    proposals,
                }
            });
            return;
        }

        if self.shell.google_drive.initialized
            && self.shell.google_drive.detection.is_some()
            && self.shell.google_drive.config.auto_sync_enabled
            && !self.shell.google_drive.active_folder_id.is_empty()
            && self.shell.google_drive.job_rx.is_none()
            && self.is_google_drive_ready()
        {
            let interval = Duration::from_secs(
                self.shell
                    .google_drive
                    .config
                    .auto_sync_interval_secs
                    .clamp(MIN_AUTO_SYNC_INTERVAL_SECS, MAX_AUTO_SYNC_INTERVAL_SECS),
            );
            let due = match self.shell.google_drive.last_auto_sync_at {
                Some(last) => last.elapsed() >= interval,
                None => true,
            };
            if due {
                self.shell.google_drive.last_auto_sync_at = Some(Instant::now());
                let folder = self.shell.google_drive.active_folder_id.clone();
                self.spawn_google_drive_job("Synchronisation auto du pont Gemini…", move || {
                    let result = crate::google_drive::auto_sync::run_auto_sync_cycle(&folder);
                    let proposals = list_project_proposals_for_folder(&folder).unwrap_or_default();
                    GoogleDriveJobResult::AutoSynced {
                        folder_id: folder,
                        result,
                        proposals,
                    }
                });
            } else if let Some(last) = self.shell.google_drive.last_auto_sync_at {
                let remaining = interval.saturating_sub(last.elapsed());
                ctx.request_repaint_after(remaining.min(Duration::from_secs(10)));
            }
        }
    }

    #[cfg(windows)]
    pub(super) fn titlebar_google_drive_chip_ui(&mut self, ui: &mut egui::Ui) -> egui::Response {
        let busy = self.shell.google_drive.job_rx.is_some();
        let ready = self.is_google_drive_ready();
        let conflicts = self.shell.google_drive.last_conflict_count;
        let pending_proposals = self.pending_gemini_proposal_count();
        let (label, color, tooltip) = if busy {
            (
                "Drive · Sync…".to_owned(),
                crate::app::studio_shell_theme::ACCENT(),
                self.shell
                    .google_drive
                    .active_job_label
                    .clone()
                    .unwrap_or_else(|| "Actualisation du pont Gemini en cours…".to_owned()),
            )
        } else if !ready {
            (
                "Drive · Configurer".to_owned(),
                crate::app::studio_shell_theme::TEXT_SECONDARY(),
                self.shell
                    .google_drive
                    .detection
                    .as_ref()
                    .map(|d| d.summary.clone())
                    .unwrap_or_else(|| {
                        "Pont Google Drive non configuré — cliquer pour connecter".to_owned()
                    }),
            )
        } else if conflicts > 0 {
            (
                format!("Drive · {conflicts} conflit"),
                super::editing_studio_theme::ERROR(),
                format!(
                    "{conflicts} conflit(s) Google Drive à arbitrer — cliquer pour choisir la résolution"
                ),
            )
        } else if pending_proposals > 0 {
            (
                format!("Drive · {pending_proposals} prop."),
                crate::app::studio_shell_theme::ACCENT(),
                format!(
                    "{pending_proposals} proposition(s) de montage Gemini prête(s) à importer"
                ),
            )
        } else if let Some(err) = self.shell.google_drive.last_error.as_ref() {
            (
                "Drive · Attention".to_owned(),
                crate::ui_theme::warning(ui),
                format!("Google Drive : {err}"),
            )
        } else if self.shell.google_drive.last_used_fallback {
            (
                "Drive · Secours".to_owned(),
                crate::ui_theme::warning(ui),
                self.shell
                    .google_drive
                    .last_auto_sync_summary
                    .clone()
                    .unwrap_or_else(|| {
                        "Pont actif via secours Drive Desktop".to_owned()
                    }),
            )
        } else if !self.shell.google_drive.config.auto_sync_enabled {
            (
                "Drive · Manuel".to_owned(),
                crate::app::studio_shell_theme::TEXT_SECONDARY(),
                "Auto-sync en pause — cliquer pour actualiser manuellement".to_owned(),
            )
        } else {
            (
                "Drive · À jour".to_owned(),
                crate::ui_theme::success(ui),
                self.shell
                    .google_drive
                    .last_auto_sync_summary
                    .clone()
                    .unwrap_or_else(|| {
                        format!(
                            "Pont Gemini actif (toutes les {})",
                            format_interval_label(
                                self.shell.google_drive.config.auto_sync_interval_secs
                            )
                        )
                    }),
            )
        };

        let response = crate::app::native_titlebar::titlebar_status_pill_ui(
            ui,
            &label,
            color,
            self.shell.google_drive.popover_open,
            &tooltip,
        );
        if response.clicked() {
            self.shell.google_drive.popover_open = !self.shell.google_drive.popover_open;
        }
        response
    }

    #[cfg(windows)]
    pub(super) fn render_google_drive_popover(
        &mut self,
        ctx: &egui::Context,
        anchor: Option<egui::Rect>,
    ) {
        let Some(anchor) = anchor else {
            self.shell.google_drive.popover_open = false;
            self.shell.google_drive.popover_rect = None;
            return;
        };

        if !self.shell.google_drive.popover_open {
            self.shell.google_drive.popover_rect = None;
            return;
        }

        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.shell.google_drive.popover_open = false;
            self.shell.google_drive.popover_rect = None;
            return;
        }

        let outside_click = ctx.input(|input| {
            input.pointer.button_pressed(egui::PointerButton::Primary)
                && input.pointer.interact_pos().is_some_and(|position| {
                    !anchor.contains(position)
                        && !self
                            .shell
                            .google_drive
                            .popover_rect
                            .is_some_and(|rect| rect.contains(position))
                })
        });
        if outside_click {
            self.shell.google_drive.popover_open = false;
            self.shell.google_drive.popover_rect = None;
            return;
        }

        let screen_rect = ctx.viewport_rect();
        let popup_width = 388.0_f32.min((screen_rect.width() - 16.0).max(280.0));
        let popup_position = egui::pos2(
            (anchor.right() - popup_width).clamp(
                screen_rect.left() + 8.0,
                (screen_rect.right() - popup_width - 8.0).max(screen_rect.left() + 8.0),
            ),
            (anchor.bottom() + 6.0).clamp(
                screen_rect.top() + 8.0,
                (screen_rect.bottom() - 280.0).max(screen_rect.top() + 8.0),
            ),
        );

        let busy = self.shell.google_drive.job_rx.is_some();
        let ready = self.is_google_drive_ready();
        let active_project = self.active_google_drive_project();
        let proposals_snapshot = self.shell.google_drive.proposals.clone();
        let mut trigger_quick_sync = false;
        let mut trigger_open_drive = false;
        let mut trigger_import_proposal: Option<String> = None;
        let mut trigger_toggle_auto_sync: Option<bool> = None;
        let mut open_settings = false;
        let mut close_popover = false;

        let output = egui::Area::new(egui::Id::new("google-drive-titlebar-popover"))
            .order(egui::Order::Foreground)
            .fixed_pos(popup_position)
            .show(ctx, |ui| {
                let stroke = egui::Stroke::new(1.0, crate::ui_theme::accent(ui));
                egui::Frame::popup(ui.style())
                    .stroke(stroke)
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_width(popup_width - 28.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("PONT DE MONTAGE GEMINI")
                                    .size(10.5)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").clicked() {
                                        close_popover = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);

                        if let Some((ref folder_id, ref title)) = active_project {
                            ui.label(egui::RichText::new(title).size(14.0).strong());
                            ui.small(format!(
                                "Contexte montage : project/{folder_id}/gemini_bridge/"
                            ));
                        } else {
                            ui.label(
                                egui::RichText::new("Aucun projet canonique actif")
                                    .size(13.0)
                                    .color(ui.visuals().weak_text_color()),
                            );
                        }

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);

                        if !ready {
                            if let Some(detection) = self.shell.google_drive.detection.as_ref() {
                                ui.colored_label(crate::ui_theme::warning(ui), &detection.summary);
                            } else {
                                ui.small(
                                    "Connecte ton compte Google (API v3 gratuite) pour activer le pont de montage.",
                                );
                            }
                            ui.add_space(8.0);
                            if dashboard_primary_button(ui, true, "Configurer le pont Cloud")
                                .clicked()
                            {
                                open_settings = true;
                                close_popover = true;
                            }
                        } else {
                            if let Some(summary) =
                                self.shell.google_drive.last_auto_sync_summary.as_ref()
                            {
                                ui.small(summary);
                                ui.add_space(6.0);
                            }

                            let has_project = active_project.is_some();
                            ui.horizontal_wrapped(|ui| {
                                if dashboard_primary_button(
                                    ui,
                                    !busy && has_project,
                                    "Actualiser maintenant",
                                )
                                .clicked()
                                {
                                    trigger_quick_sync = true;
                                }
                                if dashboard_secondary_button(
                                    ui,
                                    !busy && has_project,
                                    "Ouvrir sur Drive",
                                )
                                .clicked()
                                {
                                    trigger_open_drive = true;
                                }
                            });

                            ui.add_space(8.0);
                            ui.add_enabled_ui(!busy, |ui| {
                                ui.horizontal(|ui| {
                                    let mut auto_sync =
                                        self.shell.google_drive.config.auto_sync_enabled;
                                    if dashboard_toggle_switch(ui, &mut auto_sync).changed() {
                                        trigger_toggle_auto_sync = Some(auto_sync);
                                    }
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Synchro auto (toutes les {})",
                                            format_interval_label(
                                                self.shell
                                                    .google_drive
                                                    .config
                                                    .auto_sync_interval_secs
                                            )
                                        ))
                                        .size(12.0),
                                    );
                                });
                            });

                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(6.0);

                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Propositions Gemini ({})",
                                        proposals_snapshot.len()
                                    ))
                                    .size(12.0)
                                    .strong(),
                                );
                            });
                            ui.add_space(4.0);

                            if proposals_snapshot.is_empty() {
                                ui.small(
                                    "Dépose un JSON dans docs/gemini_bridge/propositions/ depuis Gemini puis clique sur Actualiser.",
                                );
                            } else {
                                for proposal in proposals_snapshot.iter().take(4) {
                                    let (sub_fill, sub_stroke) = dashboard_subsurface(ui);
                                    egui::Frame::new()
                                        .fill(sub_fill)
                                        .stroke(egui::Stroke::new(1.0, sub_stroke))
                                        .corner_radius(egui::CornerRadius::same(8))
                                        .inner_margin(egui::Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&proposal.title)
                                                        .size(12.5)
                                                        .strong(),
                                                )
                                                .on_hover_text(&proposal.relative_path);
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        let (badge_text, badge_color) =
                                                            if proposal.already_imported {
                                                                (
                                                                    "Importée",
                                                                    crate::ui_theme::success(ui),
                                                                )
                                                            } else {
                                                                (
                                                                    "Prête",
                                                                    crate::ui_theme::accent(ui),
                                                                )
                                                            };
                                                        dashboard_status_badge(
                                                            ui,
                                                            badge_text,
                                                            badge_color,
                                                        );
                                                    },
                                                );
                                            });
                                            ui.small(format!(
                                                "{} · {}",
                                                proposal.summary,
                                                proposal.stats_line()
                                            ));
                                            if let Some(imported_name) =
                                                proposal.imported_composition_name.as_ref()
                                            {
                                                ui.small(format!(
                                                    "Chronologie créée : {imported_name}"
                                                ));
                                            }
                                            ui.add_space(4.0);
                                            let btn_label = if proposal.already_imported {
                                                "Réimporter en nouvelle chronologie"
                                            } else {
                                                "Importer en chronologie"
                                            };
                                            if dashboard_secondary_button(
                                                ui,
                                                !busy && has_project,
                                                btn_label,
                                            )
                                            .clicked()
                                            {
                                                trigger_import_proposal =
                                                    Some(proposal.file_name.clone());
                                            }
                                        });
                                    ui.add_space(6.0);
                                }
                            }

                            if self.shell.google_drive.last_conflict_count > 0 {
                                ui.add_space(6.0);
                                ui.colored_label(
                                    crate::ui_theme::error(ui),
                                    "Conflit détecté (Info.md reste protégé) :",
                                );
                                ui.add_enabled_ui(!busy, |ui| {
                                    egui::ComboBox::from_id_salt("gdrive-popover-conflict-policy")
                                        .selected_text(
                                            self.shell
                                                .google_drive
                                                .selected_conflict_policy
                                                .label(),
                                        )
                                        .show_ui(ui, |ui| {
                                            for policy in [
                                                ConflictPolicy::Skip,
                                                ConflictPolicy::CopyConflict,
                                                ConflictPolicy::KeepLocal,
                                                ConflictPolicy::KeepRemote,
                                            ] {
                                                ui.selectable_value(
                                                    &mut self
                                                        .shell
                                                        .google_drive
                                                        .selected_conflict_policy,
                                                    policy,
                                                    policy.label(),
                                                );
                                            }
                                        });
                                });
                            }

                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.small_button("Paramètres du pont").clicked() {
                                    open_settings = true;
                                    close_popover = true;
                                }
                            });
                        }

                        if let Some(label) = &self.shell.google_drive.active_job_label {
                            ui.add_space(4.0);
                            ui.small(label);
                        }
                        if let Some(feedback) = &self.shell.google_drive.feedback {
                            ui.add_space(4.0);
                            match feedback {
                                Ok(msg) => ui.colored_label(crate::ui_theme::success(ui), msg),
                                Err(err) => ui.colored_label(crate::ui_theme::error(ui), err),
                            };
                        }
                    });
            });
        self.shell.google_drive.popover_rect = Some(output.response.rect);

        if close_popover {
            self.shell.google_drive.popover_open = false;
        }
        if open_settings {
            set_settings_dashboard_tab(ctx, SettingsDashboardTab::GoogleDrive);
            self.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Settings));
        } else if let Some(enabled) = trigger_toggle_auto_sync {
            self.shell.google_drive.config.auto_sync_enabled = enabled;
            let config = self.shell.google_drive.config.clone().normalized();
            self.spawn_save_google_drive_config(config, String::new());
        } else if let Some(file_name) = trigger_import_proposal
            && let Some((folder_id, _)) = active_project.as_ref()
        {
            self.spawn_import_proposal(folder_id, file_name);
        } else if trigger_quick_sync
            && let Some((folder_id, _)) = active_project.as_ref()
        {
            self.spawn_quick_sync(folder_id);
        } else if trigger_open_drive
            && let Some((folder_id, title)) = active_project.as_ref()
        {
            self.spawn_open_drive_target(folder_id, title);
        }
    }

    fn ensure_google_drive_initialized(&mut self) {
        if self.shell.google_drive.initialized {
            return;
        }
        self.shell.google_drive.initialized = true;
        self.spawn_google_drive_job("Chargement de la configuration Google Drive…", || {
            let config = Database::open()
                .and_then(|db| crate::google_drive::load_config(&db))
                .unwrap_or_default();
            let detection = crate::google_drive::detect_environment(&config);
            GoogleDriveJobResult::Loaded { config, detection }
        });
    }

    fn spawn_google_drive_job(
        &mut self,
        label: &str,
        work: impl FnOnce() -> GoogleDriveJobResult + Send + 'static,
    ) {
        if self.shell.google_drive.job_rx.is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("track-content-google-drive".to_owned())
            .spawn(move || {
                let _ = sender.send(work());
            }) {
            Ok(_) => {
                self.shell.google_drive.active_job_label = Some(label.to_owned());
                self.shell.google_drive.job_rx = Some(receiver);
            }
            Err(error) => {
                self.shell.google_drive.feedback = Some(Err(format!(
                    "Impossible de démarrer le worker Google Drive : {error}"
                )));
            }
        }
    }

    /// Compact overview Bento card rendered on the Settings Dashboard "Vue d’ensemble" tab.
    pub(super) fn settings_google_drive_overview_card(
        &mut self,
        ui: &mut egui::Ui,
        min_height: f32,
    ) -> bool {
        self.ensure_google_drive_initialized();
        let busy = self.shell.google_drive.job_rx.is_some();
        let ready = self.is_google_drive_ready();
        let active_project = self.active_google_drive_project();
        let pending_proposals = self.pending_gemini_proposal_count();
        let (badge_color, badge_label) = if busy {
            (crate::ui_theme::accent(ui), "Actualisation…")
        } else if ready {
            (crate::ui_theme::success(ui), "Connecté")
        } else {
            (crate::ui_theme::warning(ui), "À configurer")
        };

        let mut toggle_auto_sync: Option<bool> = None;
        let mut trigger_quick_sync = false;
        let mut trigger_probe = false;
        let mut open_cloud_tab = false;

        dashboard_card_sized(
            ui,
            "Pont de montage Gemini",
            Some("Partage léger du contexte montage (timeline, planche-contact) et import des propositions."),
            min_height,
            |ui| {
                dashboard_status_badge(ui, badge_label, badge_color);
            },
            |ui| {
                let engine_name = match self.shell.google_drive.config.backend {
                    DriveBackendKind::ApiV3 => "API Google Drive v3",
                    DriveBackendKind::DesktopFolder => "Drive Desktop (local)",
                };
                ui.label(egui::RichText::new(engine_name).size(12.5).strong());
                if let Some(mail) = self
                    .shell
                    .google_drive
                    .last_probe_info
                    .as_deref()
                    .and_then(parse_probe_identity)
                {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(mail)
                            .size(11.5)
                            .color(crate::ui_theme::success(ui)),
                    );
                } else if let Some(detection) = self.shell.google_drive.detection.as_ref() {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(&detection.summary)
                            .size(11.5)
                            .color(ui.visuals().weak_text_color()),
                    );
                }

                if pending_proposals > 0 {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{pending_proposals} proposition(s) Gemini prête(s) à importer dans le Studio"
                        ))
                        .size(12.0)
                        .strong()
                        .color(crate::ui_theme::accent(ui)),
                    );
                } else if let Some(summary) = self.shell.google_drive.last_auto_sync_summary.as_ref()
                {
                    ui.add_space(6.0);
                    let (sub_fill, sub_stroke) = dashboard_subsurface(ui);
                    egui::Frame::new()
                        .fill(sub_fill)
                        .stroke(egui::Stroke::new(1.0, sub_stroke))
                        .corner_radius(egui::CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(summary)
                                    .size(11.5)
                                    .color(ui.visuals().weak_text_color()),
                            );
                        });
                }

                ui.add_space(10.0);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        let mut auto_sync = self.shell.google_drive.config.auto_sync_enabled;
                        if dashboard_toggle_switch(ui, &mut auto_sync).changed() {
                            toggle_auto_sync = Some(auto_sync);
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "Synchro en arrière-plan (toutes les {})",
                                format_interval_label(
                                    self.shell.google_drive.config.auto_sync_interval_secs
                                )
                            ))
                            .size(12.5),
                        );
                    });
                });

                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if dashboard_primary_button(ui, true, "Gérer le pont Cloud").clicked() {
                        open_cloud_tab = true;
                    }
                    if ready
                        && active_project.is_some()
                        && dashboard_secondary_button(ui, !busy, "Actualiser maintenant").clicked()
                    {
                        trigger_quick_sync = true;
                    }
                    if ready && dashboard_secondary_button(ui, !busy, "Tester").clicked() {
                        trigger_probe = true;
                    }
                });
            },
        );

        if let Some(enabled) = toggle_auto_sync {
            self.shell.google_drive.config.auto_sync_enabled = enabled;
            let config = self.shell.google_drive.config.clone().normalized();
            self.spawn_save_google_drive_config(config, String::new());
        } else if trigger_quick_sync
            && let Some((folder_id, _)) = active_project.as_ref()
        {
            self.spawn_quick_sync(folder_id);
        } else if trigger_probe {
            let config = self.shell.google_drive.config.clone().normalized();
            self.spawn_google_drive_job(
                "Vérification de la connexion Google Drive…",
                move || GoogleDriveJobResult::Probed(crate::google_drive::probe_config(&config)),
            );
        }

        open_cloud_tab
    }

    pub(super) fn settings_google_drive_section(&mut self, ui: &mut egui::Ui) {
        self.ensure_google_drive_initialized();
        let busy = self.shell.google_drive.job_rx.is_some();
        let ready = self.is_google_drive_ready();
        let active_project = self.active_google_drive_project();
        let detection_snapshot = self.shell.google_drive.detection.clone();
        let proposals_snapshot = self.shell.google_drive.proposals.clone();
        let token_present = detection_snapshot
            .as_ref()
            .is_some_and(|d| d.api_v3_token_present);
        let secret_present = detection_snapshot
            .as_ref()
            .is_some_and(|d| d.api_v3_client_secret_present);

        let mut trigger_quick_sync = false;
        let mut trigger_open_drive = false;
        let mut trigger_import_proposal: Option<String> = None;
        let mut trigger_refresh_detect = false;
        let mut trigger_pick_folder = false;
        let mut trigger_use_suggested: Option<String> = None;
        let mut trigger_import_oauth_json = false;
        let mut trigger_oauth_connect = false;
        let mut trigger_oauth_disconnect = false;
        let mut trigger_probe = false;
        let mut trigger_save = false;
        let mut trigger_revert = false;

        let (badge_color, badge_label) = if busy {
            (crate::ui_theme::accent(ui), "En cours…")
        } else if ready {
            (crate::ui_theme::success(ui), "Connecté")
        } else {
            (crate::ui_theme::warning(ui), "Configuration requise")
        };

        // 1. Account & Bridge Connection Card (no raw storage quota bar)
        dashboard_card_with_header_right(
            ui,
            "Compte Google Drive (Pont Gemini)",
            Some(
                "Canal léger entre ton Studio local et Gemini : aucun rush lourd n’est sauvegardé.",
            ),
            |ui| {
                dashboard_status_badge(ui, badge_label, badge_color);
            },
            |ui| {
                if ready {
                    let account_title = self
                        .shell
                        .google_drive
                        .last_probe_info
                        .as_deref()
                        .and_then(parse_probe_identity)
                        .unwrap_or_else(|| match self.shell.google_drive.config.backend {
                            DriveBackendKind::ApiV3 => {
                                "Compte Google autorisé (coffre Windows)".to_owned()
                            }
                            DriveBackendKind::DesktopFolder => {
                                self.shell.google_drive.config.desktop_root_path.clone()
                            }
                        });
                    let desktop_ok = detection_snapshot
                        .as_ref()
                        .is_some_and(|d| d.configured_root_accessible);

                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(egui::RichText::new(&account_title).size(15.0).strong());
                            let mode_line = match self.shell.google_drive.config.backend {
                                DriveBackendKind::ApiV3 => {
                                    if self.shell.google_drive.config.fallback_to_desktop
                                        && desktop_ok
                                    {
                                        "API Google Drive v3 (OAuth 2.0 PKCE) · Secours Drive Desktop prêt"
                                    } else {
                                        "API Google Drive v3 (OAuth 2.0 PKCE)"
                                    }
                                }
                                DriveBackendKind::DesktopFolder => {
                                    "Pont Drive Desktop (dossier local monté)"
                                }
                            };
                            ui.label(
                                egui::RichText::new(mode_line)
                                    .size(12.0)
                                    .color(ui.visuals().weak_text_color()),
                            );
                        });
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if token_present
                                    && dashboard_danger_button(ui, !busy, "Déconnecter").clicked()
                                {
                                    trigger_oauth_disconnect = true;
                                }
                                if dashboard_secondary_button(ui, !busy, "Tester").clicked() {
                                    trigger_probe = true;
                                }
                                if active_project.is_some()
                                    && dashboard_primary_button(
                                        ui,
                                        !busy,
                                        "Actualiser maintenant",
                                    )
                                    .clicked()
                                {
                                    trigger_quick_sync = true;
                                }
                            },
                        );
                    });

                    if let Some(summary) = self.shell.google_drive.last_auto_sync_summary.as_ref() {
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(summary)
                                    .size(11.5)
                                    .color(ui.visuals().weak_text_color()),
                            );
                            if active_project.is_some()
                                && ui.small_button("Ouvrir sur Drive").clicked()
                            {
                                trigger_open_drive = true;
                            }
                        });
                    }
                } else {
                    if let Some(detection) = detection_snapshot.as_ref() {
                        ui.colored_label(crate::ui_theme::warning(ui), &detection.summary);
                        ui.add_space(8.0);
                    }
                    ui.label(
                        egui::RichText::new(
                            "Connexion gratuite (0 EUR, sans carte bancaire) : importe ton fichier client_secret_*.json (Application de bureau) depuis Google Cloud Console puis autorise ton compte.",
                        )
                        .size(12.0)
                        .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(10.0);
                    let can_connect = !self
                        .shell
                        .google_drive
                        .config
                        .api_v3_client_id
                        .trim()
                        .is_empty();
                    ui.horizontal_wrapped(|ui| {
                        if dashboard_secondary_button(
                            ui,
                            !busy,
                            "1. Importer client_secret_*.json…",
                        )
                        .clicked()
                        {
                            trigger_import_oauth_json = true;
                        }
                        if dashboard_primary_button(
                            ui,
                            !busy && can_connect,
                            "2. Connecter mon compte Google",
                        )
                        .clicked()
                        {
                            trigger_oauth_connect = true;
                        }
                    });
                }

                if let Some(label) = &self.shell.google_drive.active_job_label {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.small(label);
                    });
                }
                if let Some(feedback) = &self.shell.google_drive.feedback {
                    ui.add_space(6.0);
                    match feedback {
                        Ok(msg) => ui.colored_label(
                            crate::ui_theme::success(ui),
                            egui::RichText::new(msg).size(12.0),
                        ),
                        Err(err) => ui.colored_label(
                            crate::ui_theme::error(ui),
                            egui::RichText::new(err).size(12.0),
                        ),
                    };
                }
            },
        );

        ui.add_space(14.0);

        // 2. Background Cadence (5 min default + immediate manual refresh) & Bridge Context
        let active_modules = enabled_bridge_module_count(&self.shell.google_drive.config);
        dashboard_card_with_header_right(
            ui,
            "Cadence & contexte de montage",
            Some(
                "Publie uniquement le contexte léger nécessaire à Gemini et vérifie les propositions reçues.",
            ),
            |ui| {
                dashboard_status_badge(
                    ui,
                    &format!("{active_modules} / 4 actifs"),
                    crate::ui_theme::accent(ui),
                );
            },
            |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    dashboard_setting_row(
                        ui,
                        "Synchronisation en arrière-plan",
                        "Actualise le contexte montage et vérifie les propositions Gemini automatiquement.",
                        |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                ui.horizontal_wrapped(|ui| {
                                    dashboard_toggle_switch(
                                        ui,
                                        &mut self.shell.google_drive.config.auto_sync_enabled,
                                    );
                                    ui.label(if self.shell.google_drive.config.auto_sync_enabled {
                                        "Activée"
                                    } else {
                                        "En pause"
                                    });
                                    ui.add_space(10.0);
                                    if ready
                                        && active_project.is_some()
                                        && dashboard_secondary_button(
                                            ui,
                                            !busy,
                                            "Actualiser maintenant",
                                        )
                                        .clicked()
                                    {
                                        trigger_quick_sync = true;
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new("Fréquence :")
                                            .color(ui.visuals().weak_text_color()),
                                    );
                                    dashboard_segmented_track(ui, |ui| {
                                        for (secs, label) in
                                            [(300_u64, "5 min"), (600, "10 min"), (900, "15 min")]
                                        {
                                            if dashboard_segmented_option(
                                                ui,
                                                self.shell
                                                    .google_drive
                                                    .config
                                                    .auto_sync_interval_secs
                                                    == secs,
                                                label,
                                            )
                                            .clicked()
                                            {
                                                self.shell
                                                    .google_drive
                                                    .config
                                                    .auto_sync_interval_secs = secs;
                                            }
                                        }
                                    });
                                    let mut interval_mins = (self
                                        .shell
                                        .google_drive
                                        .config
                                        .auto_sync_interval_secs
                                        / 60)
                                        .clamp(1, 60);
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut interval_mins)
                                                .range(1..=60)
                                                .suffix(" min"),
                                        )
                                        .changed()
                                    {
                                        self.shell.google_drive.config.auto_sync_interval_secs =
                                            interval_mins * 60;
                                    }
                                });
                            });
                        },
                    );

                    dashboard_row_divider(ui);

                    let avail = ui.available_width();
                    let gap = 10.0;
                    let two_cols = avail >= 560.0;
                    let card_w = if two_cols {
                        ((avail - gap) * 0.5).floor()
                    } else {
                        avail.floor()
                    };

                    let scope = &mut self.shell.google_drive.config.scope;
                    if two_cols {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            scope_toggle_tile(
                                ui,
                                card_w,
                                &mut scope.export_editing_context,
                                "Chronologies & audit de rythme",
                                "Snapshot JSON, résumé Markdown, plans fixes longs et trous visuels",
                                Some("Essentiel"),
                            );
                            scope_toggle_tile(
                                ui,
                                card_w,
                                &mut scope.export_contact_sheet,
                                "Planche-contact du chutier",
                                "Vignettes numérotées (#01, #02…) et statut utilisé/inutilisé",
                                Some("Visuel"),
                            );
                        });
                        ui.add_space(gap);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            scope_toggle_tile(
                                ui,
                                card_w,
                                &mut scope.include_documents,
                                "Scripts, notes & propositions",
                                "Info.md (protégé), plan.md, Prompts.md et boîte de propositions Gemini",
                                Some("Essentiel"),
                            );
                            scope_toggle_tile(
                                ui,
                                card_w,
                                &mut scope.generate_gemini_index,
                                "Guide _GEMINI_INDEX.md",
                                "Index automatique et contrat JSON générés à la racine Drive du projet",
                                None,
                            );
                        });
                    } else {
                        for (flag, title, desc, tag) in [
                            (
                                &mut scope.export_editing_context,
                                "Chronologies & audit de rythme",
                                "Snapshot JSON, résumé Markdown, plans fixes longs et trous visuels",
                                Some("Essentiel"),
                            ),
                            (
                                &mut scope.export_contact_sheet,
                                "Planche-contact du chutier",
                                "Vignettes numérotées (#01, #02…) et statut utilisé/inutilisé",
                                Some("Visuel"),
                            ),
                            (
                                &mut scope.include_documents,
                                "Scripts, notes & propositions",
                                "Info.md (protégé), plan.md, Prompts.md et boîte de propositions Gemini",
                                Some("Essentiel"),
                            ),
                            (
                                &mut scope.generate_gemini_index,
                                "Guide _GEMINI_INDEX.md",
                                "Index automatique et contrat JSON générés à la racine Drive du projet",
                                None,
                            ),
                        ] {
                            scope_toggle_tile(ui, card_w, flag, title, desc, tag);
                            ui.add_space(8.0);
                        }
                    }

                    dashboard_row_divider(ui);
                    dashboard_setting_row(
                        ui,
                        "Google Docs",
                        "Exporte automatiquement les scripts rédigés en Google Docs au format Markdown.",
                        |ui| {
                            ui.horizontal(|ui| {
                                dashboard_toggle_switch(
                                    ui,
                                    &mut self
                                        .shell
                                        .google_drive
                                        .config
                                        .api_v3_convert_google_docs,
                                );
                                ui.label("Convertir les Google Docs de docs/ en Markdown (.md)");
                            });
                        },
                    );
                });
            },
        );

        // 3. Incoming Gemini Proposals Card (shown when a project is active)
        if active_project.is_some() {
            ui.add_space(14.0);
            let pending = self.pending_gemini_proposal_count();
            dashboard_card_with_header_right(
                ui,
                "Propositions Gemini reçues",
                Some(
                    "Chaque proposition importée crée une nouvelle chronologie sans modifier ton montage principal.",
                ),
                |ui| {
                    let (txt, col) = if pending > 0 {
                        (
                            format!("{pending} prête(s)"),
                            crate::ui_theme::accent(ui),
                        )
                    } else {
                        ("Aucune en attente".to_owned(), ui.visuals().weak_text_color())
                    };
                    dashboard_status_badge(ui, &txt, col);
                },
                |ui| {
                    if proposals_snapshot.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "Aucune proposition détectée dans docs/gemini_bridge/propositions/. Demande à Gemini d’y déposer un fichier JSON puis clique sur « Actualiser maintenant ».",
                            )
                            .size(12.0)
                            .color(ui.visuals().weak_text_color()),
                        );
                    } else {
                        for proposal in &proposals_snapshot {
                            let (sub_fill, sub_stroke) = dashboard_subsurface(ui);
                            egui::Frame::new()
                                .fill(sub_fill)
                                .stroke(egui::Stroke::new(1.0, sub_stroke))
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 3.0;
                                            ui.label(
                                                egui::RichText::new(&proposal.title)
                                                    .size(13.5)
                                                    .strong(),
                                            )
                                            .on_hover_text(&proposal.relative_path);
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} · {}",
                                                    proposal.summary,
                                                    proposal.stats_line()
                                                ))
                                                .size(11.5)
                                                .color(ui.visuals().weak_text_color()),
                                            );
                                            if let Some(name) =
                                                proposal.imported_composition_name.as_ref()
                                            {
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "Déjà importée dans : {name}"
                                                    ))
                                                    .size(11.0)
                                                    .color(crate::ui_theme::success(ui)),
                                                );
                                            }
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let btn = if proposal.already_imported {
                                                    dashboard_secondary_button(
                                                        ui,
                                                        !busy,
                                                        "Réimporter",
                                                    )
                                                } else {
                                                    dashboard_primary_button(
                                                        ui,
                                                        !busy,
                                                        "Importer en chronologie",
                                                    )
                                                };
                                                if btn.clicked() {
                                                    trigger_import_proposal =
                                                        Some(proposal.file_name.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(8.0);
                        }
                    }
                },
            );
        }

        ui.add_space(14.0);

        // 4. Collapsible Advanced Drawer (OAuth + optional Drive Desktop fallback)
        let (card_fill, card_stroke) = dashboard_card_surface(ui);
        let card_w = ui.available_width().max(0.0);
        egui::Frame::new()
            .fill(card_fill)
            .stroke(egui::Stroke::new(1.0, card_stroke))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_min_width((card_w - 38.0).max(0.0));
                egui::CollapsingHeader::new(
                    egui::RichText::new("Configuration avancée (Google Cloud, OAuth & Secours)")
                        .size(13.5)
                        .strong(),
                )
                .id_salt("settings-gdrive-advanced-oauth")
                .default_open(!ready)
                .show(ui, |ui| {
                    ui.add_space(8.0);
                    ui.add_enabled_ui(!busy, |ui| {
                        dashboard_setting_row(
                            ui,
                            "Moteur principal",
                            "API v3 offre OAuth natif et export Google Docs en Markdown.",
                            |ui| {
                                dashboard_segmented_track(ui, |ui| {
                                    if dashboard_segmented_option(
                                        ui,
                                        self.shell.google_drive.config.backend
                                            == DriveBackendKind::ApiV3,
                                        "API Google Drive v3",
                                    )
                                    .clicked()
                                    {
                                        self.shell.google_drive.config.backend =
                                            DriveBackendKind::ApiV3;
                                    }
                                    if dashboard_segmented_option(
                                        ui,
                                        self.shell.google_drive.config.backend
                                            == DriveBackendKind::DesktopFolder,
                                        "Drive Desktop",
                                    )
                                    .clicked()
                                    {
                                        self.shell.google_drive.config.backend =
                                            DriveBackendKind::DesktopFolder;
                                    }
                                });
                            },
                        );

                        if self.shell.google_drive.config.backend == DriveBackendKind::ApiV3 {
                            dashboard_row_divider(ui);
                            dashboard_setting_row(
                                ui,
                                "Identifiants Google Cloud",
                                "Fichier JSON « Application de bureau » + autorisation OAuth.",
                                |ui| {
                                    let can_connect = !self
                                        .shell
                                        .google_drive
                                        .config
                                        .api_v3_client_id
                                        .trim()
                                        .is_empty();
                                    ui.horizontal_wrapped(|ui| {
                                        if dashboard_secondary_button(
                                            ui,
                                            true,
                                            "Importer client_secret_*.json…",
                                        )
                                        .clicked()
                                        {
                                            trigger_import_oauth_json = true;
                                        }
                                        if dashboard_primary_button(
                                            ui,
                                            can_connect,
                                            if token_present {
                                                "Reconnecter le compte Google"
                                            } else {
                                                "Connecter mon compte Google"
                                            },
                                        )
                                        .clicked()
                                        {
                                            trigger_oauth_connect = true;
                                        }
                                    });
                                },
                            );

                            dashboard_row_divider(ui);
                            dashboard_setting_row(
                                ui,
                                "OAuth Client ID",
                                "Identifiant public de ton application de bureau Google Cloud.",
                                |ui| {
                                    let w = ui.available_width().clamp(220.0, 440.0);
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self.shell.google_drive.config.api_v3_client_id,
                                        )
                                        .desired_width(w)
                                        .hint_text("123456-xxxx.apps.googleusercontent.com"),
                                    );
                                },
                            );

                            dashboard_row_divider(ui);
                            dashboard_setting_row(
                                ui,
                                "Client Secret",
                                "Chiffré localement dans le coffre Windows (Credential Manager).",
                                |ui| {
                                    let w = ui.available_width().clamp(220.0, 340.0);
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self
                                                .shell
                                                .google_drive
                                                .api_v3_client_secret_draft,
                                        )
                                        .password(true)
                                        .desired_width(w)
                                        .hint_text(if secret_present {
                                            "Enregistré (laisser vide pour conserver)"
                                        } else {
                                            "Optionnel si importé via JSON"
                                        }),
                                    );
                                },
                            );

                            dashboard_row_divider(ui);
                            dashboard_setting_row(
                                ui,
                                "Dossier racine Drive (ID)",
                                "Laisse vide pour utiliser ou créer le dossier « TrackContent ».",
                                |ui| {
                                    let w = ui.available_width().clamp(220.0, 340.0);
                                    ui.add(
                                        egui::TextEdit::singleline(
                                            &mut self
                                                .shell
                                                .google_drive
                                                .config
                                                .api_v3_root_folder_id,
                                        )
                                        .desired_width(w)
                                        .hint_text("Vide = dossier TrackContent"),
                                    );
                                },
                            );
                        }

                        dashboard_row_divider(ui);
                        dashboard_setting_row(
                            ui,
                            "Secours Drive Desktop",
                            "Prend automatiquement le relais si l’API Google Drive est indisponible.",
                            |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    ui.horizontal(|ui| {
                                        dashboard_toggle_switch(
                                            ui,
                                            &mut self
                                                .shell
                                                .google_drive
                                                .config
                                                .fallback_to_desktop,
                                        );
                                        ui.label("Activer la bascule automatique");
                                    });
                                    if self.shell.google_drive.config.fallback_to_desktop
                                        || self.shell.google_drive.config.backend
                                            == DriveBackendKind::DesktopFolder
                                    {
                                        let field_w =
                                            (ui.available_width() - 120.0).clamp(200.0, 360.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut self
                                                        .shell
                                                        .google_drive
                                                        .config
                                                        .desktop_root_path,
                                                )
                                                .desired_width(field_w)
                                                .hint_text("G:\\My Drive\\TrackContent"),
                                            );
                                            if dashboard_secondary_button(ui, true, "Parcourir…")
                                                .clicked()
                                            {
                                                trigger_pick_folder = true;
                                            }
                                        });
                                        if let Some(detection) = detection_snapshot.as_ref() {
                                            ui.horizontal_wrapped(|ui| {
                                                let desktop_state = if detection.drive_desktop_running
                                                {
                                                    "Drive Desktop actif"
                                                } else if detection.drive_desktop_installed {
                                                    "Drive Desktop installé (arrêté)"
                                                } else {
                                                    "Drive Desktop non détecté"
                                                };
                                                ui.label(
                                                    egui::RichText::new(desktop_state)
                                                        .size(11.5)
                                                        .color(ui.visuals().weak_text_color()),
                                                );
                                                if let Some(suggested) =
                                                    detection.suggested_root.as_ref()
                                                    && self
                                                        .shell
                                                        .google_drive
                                                        .config
                                                        .desktop_root_path
                                                        .trim()
                                                        != suggested.trim()
                                                    && ui
                                                        .small_button(format!(
                                                            "Utiliser {suggested}"
                                                        ))
                                                        .clicked()
                                                {
                                                    trigger_use_suggested = Some(suggested.clone());
                                                }
                                                if ui.small_button("Détecter").clicked() {
                                                    trigger_refresh_detect = true;
                                                }
                                            });
                                        }
                                    }
                                });
                            },
                        );
                    });
                });
            });

        ui.add_space(14.0);

        let has_unsaved = self.shell.google_drive.config != self.shell.google_drive.saved_config
            || !self
                .shell
                .google_drive
                .api_v3_client_secret_draft
                .trim()
                .is_empty();
        let (bar_fill, bar_stroke) = if has_unsaved {
            let warn = crate::ui_theme::warning(ui);
            (warn.gamma_multiply(0.08), warn.gamma_multiply(0.45))
        } else {
            dashboard_card_surface(ui)
        };
        let bar_w = ui.available_width().max(0.0);
        egui::Frame::new()
            .fill(bar_fill)
            .stroke(egui::Stroke::new(1.0, bar_stroke))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_min_width((bar_w - 34.0).max(0.0));
                ui.horizontal(|ui| {
                    if has_unsaved {
                        dashboard_status_badge(
                            ui,
                            "Modifications non enregistrées",
                            crate::ui_theme::warning(ui),
                        );
                    } else {
                        dashboard_status_badge(
                            ui,
                            "Réglages enregistrés",
                            crate::ui_theme::success(ui),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if has_unsaved {
                            if dashboard_primary_button(
                                ui,
                                !busy,
                                "Enregistrer les réglages",
                            )
                            .clicked()
                            {
                                trigger_save = true;
                            }
                            if dashboard_secondary_button(ui, !busy, "Annuler").clicked() {
                                trigger_revert = true;
                            }
                        } else if dashboard_secondary_button(
                            ui,
                            !busy,
                            "Enregistrer la configuration",
                        )
                        .clicked()
                        {
                            trigger_save = true;
                        }
                    });
                });
            });

        if trigger_revert {
            self.shell.google_drive.config = self.shell.google_drive.saved_config.clone();
            self.shell.google_drive.api_v3_client_secret_draft.clear();
            self.shell.google_drive.feedback = None;
            return;
        }
        if let Some(suggested) = trigger_use_suggested {
            self.shell.google_drive.config.desktop_root_path = suggested;
        }
        if let Some(file_name) = trigger_import_proposal
            && let Some((folder_id, _)) = active_project.as_ref()
        {
            self.spawn_import_proposal(folder_id, file_name);
        } else if trigger_quick_sync
            && let Some((folder_id, _)) = active_project.as_ref()
        {
            self.spawn_quick_sync(folder_id);
        } else if trigger_open_drive
            && let Some((folder_id, title)) = active_project.as_ref()
        {
            self.spawn_open_drive_target(folder_id, title);
        } else if trigger_pick_folder {
            let initial = self.shell.google_drive.config.desktop_root_path.clone();
            self.spawn_google_drive_job("Sélection du dossier Google Drive…", move || {
                let mut dialog = rfd::FileDialog::new()
                    .set_title("Choisir le dossier racine Google Drive pour Track Content");
                if !initial.trim().is_empty() {
                    let path = PathBuf::from(&initial);
                    if path.is_dir() {
                        dialog = dialog.set_directory(path);
                    }
                }
                GoogleDriveJobResult::PickedRootFolder(dialog.pick_folder())
            });
        } else if trigger_import_oauth_json {
            self.spawn_google_drive_job("Import du fichier client_secret_*.json…", move || {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Importer client_secret_*.json (Google Cloud Desktop OAuth)")
                    .add_filter("JSON OAuth Google", &["json"])
                    .pick_file()
                else {
                    return GoogleDriveJobResult::PickedRootFolder(None);
                };
                let result = Database::open().and_then(|mut db| {
                    let (config, has_secret) =
                        crate::google_drive::import_oauth_client_json_into_config(&mut db, &path)?;
                    let detection = crate::google_drive::detect_environment(&config);
                    Ok((config, detection, has_secret))
                });
                GoogleDriveJobResult::ImportedOAuthClient { result }
            });
        } else if trigger_oauth_connect {
            let config = self.shell.google_drive.config.clone().normalized();
            let draft_secret = self.shell.google_drive.api_v3_client_secret_draft.clone();
            self.spawn_google_drive_job(
                "Autorisation Google Drive en cours dans le navigateur (3 min max)…",
                move || {
                    let result = (|| -> Result<String, String> {
                        if !draft_secret.trim().is_empty() {
                            crate::google_drive::oauth::save_client_secret(&draft_secret)?;
                        }
                        let mut db = Database::open()?;
                        crate::google_drive::save_config(&mut db, &config)?;
                        crate::google_drive::connect_api_v3_interactive(&config)
                    })();
                    let detection = crate::google_drive::detect_environment(&config);
                    GoogleDriveJobResult::OAuthConnected { detection, result }
                },
            );
        } else if trigger_oauth_disconnect {
            let config = self.shell.google_drive.config.clone().normalized();
            self.spawn_google_drive_job("Déconnexion Google Drive…", move || {
                let result = crate::google_drive::disconnect_api_v3()
                    .map(|()| "Session OAuth Google Drive supprimée du coffre Windows.".to_owned());
                let detection = crate::google_drive::detect_environment(&config);
                GoogleDriveJobResult::OAuthDisconnected { detection, result }
            });
        } else if trigger_refresh_detect {
            let config = self.shell.google_drive.config.clone();
            self.spawn_google_drive_job("Détection de Google Drive…", move || {
                let detection = crate::google_drive::detect_environment(&config);
                GoogleDriveJobResult::Loaded { config, detection }
            });
        } else if trigger_save {
            let config = self.shell.google_drive.config.clone().normalized();
            let draft_secret = self.shell.google_drive.api_v3_client_secret_draft.clone();
            self.spawn_save_google_drive_config(config, draft_secret);
        } else if trigger_probe {
            let config = self.shell.google_drive.config.clone().normalized();
            self.spawn_google_drive_job(
                "Vérification de la connexion Google Drive…",
                move || GoogleDriveJobResult::Probed(crate::google_drive::probe_config(&config)),
            );
        }
    }

    pub(super) fn dossier_google_drive_section(
        &mut self,
        ui: &mut egui::Ui,
        folder_id: &str,
        project_title: &str,
    ) {
        self.ensure_google_drive_initialized();
        self.sync_active_google_drive_folder(folder_id);

        let busy = self.shell.google_drive.job_rx.is_some();
        let configured = self.is_google_drive_configured();
        let proposals_snapshot = self.shell.google_drive.proposals.clone();

        let mut trigger_quick_sync = false;
        let mut trigger_open_mirror = false;
        let mut trigger_import_proposal: Option<String> = None;
        let mut open_settings = false;

        egui::CollapsingHeader::new("Pont de montage Gemini (Google Drive)")
            .id_salt(("work-panel-google-drive", folder_id))
            .default_open(false)
            .show(ui, |ui| {
                if !configured {
                    ui.small("Le pont Google Drive n’est pas encore configuré sur ce profil.");
                    if ui.small_button("Configurer dans Paramètres").clicked() {
                        open_settings = true;
                    }
                    return;
                }

                let interval_label = format_interval_label(
                    self.shell.google_drive.config.auto_sync_interval_secs,
                );
                let status_line = self
                    .shell
                    .google_drive
                    .last_auto_sync_summary
                    .clone()
                    .unwrap_or_else(|| {
                        if self.shell.google_drive.config.auto_sync_enabled {
                            format!("Synchro auto active (toutes les {interval_label})")
                        } else {
                            "Synchro auto en pause (actualisation manuelle)".to_owned()
                        }
                    });
                ui.small(status_line);

                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Actualiser maintenant").clicked() {
                            trigger_quick_sync = true;
                        }
                        if ui.small_button("Ouvrir sur Drive").clicked() {
                            trigger_open_mirror = true;
                        }
                        if ui.small_button("Paramètres").clicked() {
                            open_settings = true;
                        }
                    });
                });

                if !proposals_snapshot.is_empty() {
                    ui.add_space(6.0);
                    ui.small(format!(
                        "Propositions Gemini ({}) :",
                        proposals_snapshot.len()
                    ));
                    for proposal in proposals_snapshot.iter().take(4) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(&proposal.title).strong())
                                .on_hover_text(&proposal.relative_path);
                            ui.small(proposal.stats_line());
                            if ui
                                .add_enabled(
                                    !busy,
                                    egui::Button::new(if proposal.already_imported {
                                        "Réimporter"
                                    } else {
                                        "Importer"
                                    })
                                    .small(),
                                )
                                .clicked()
                            {
                                trigger_import_proposal = Some(proposal.file_name.clone());
                            }
                        });
                    }
                }

                if let Some(label) = &self.shell.google_drive.active_job_label {
                    ui.small(label);
                }
                if let Some(feedback) = &self.shell.google_drive.feedback {
                    match feedback {
                        Ok(msg) => ui.colored_label(crate::ui_theme::success(ui), msg),
                        Err(err) => ui.colored_label(crate::ui_theme::error(ui), err),
                    };
                }
            });

        if open_settings {
            set_settings_dashboard_tab(ui.ctx(), SettingsDashboardTab::GoogleDrive);
            self.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::Settings));
        } else if let Some(file_name) = trigger_import_proposal {
            self.spawn_import_proposal(folder_id, file_name);
        } else if trigger_quick_sync {
            self.spawn_quick_sync(folder_id);
        } else if trigger_open_mirror {
            self.spawn_open_drive_target(folder_id, project_title);
        }
    }
}

fn scope_toggle_tile(
    ui: &mut egui::Ui,
    width: f32,
    enabled: &mut bool,
    title: &str,
    description: &str,
    tag: Option<&str>,
) {
    let (sub_fill, sub_stroke) = dashboard_subsurface(ui);
    let accent = crate::ui_theme::accent(ui);
    let fill = if *enabled {
        accent.gamma_multiply(if ui.visuals().dark_mode { 0.08 } else { 0.06 })
    } else {
        sub_fill
    };
    let stroke = if *enabled {
        accent.gamma_multiply(0.45)
    } else {
        sub_stroke
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_min_width((width - 26.0).max(120.0));
            ui.set_max_width((width - 26.0).max(120.0));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(title).size(13.0).strong());
                        if let Some(badge) = tag {
                            ui.label(
                                egui::RichText::new(format!("· {badge}"))
                                    .size(10.5)
                                    .strong()
                                    .color(accent),
                            );
                        }
                    });
                    ui.label(
                        egui::RichText::new(description)
                            .size(11.0)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    dashboard_toggle_switch(ui, enabled);
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::{backend_short_label, format_interval_label, parse_probe_identity};
    use crate::google_drive::types::DriveBackendKind;

    #[test]
    fn parses_drive_probe_email_and_formats_intervals_cleanly() {
        assert_eq!(
            parse_probe_identity(
                "API Google Drive v3 connectée : ottyanselme@gmail.com (2.4 Go / 5120.0 Go utilisés)"
            )
            .as_deref(),
            Some("ottyanselme@gmail.com")
        );
        assert_eq!(format_interval_label(300), "5 min");
        assert_eq!(format_interval_label(600), "10 min");
        assert_eq!(format_interval_label(90), "90 s");
        assert_eq!(backend_short_label(DriveBackendKind::ApiV3), "API v3");
        assert_eq!(
            backend_short_label(DriveBackendKind::DesktopFolder),
            "Drive Desktop"
        );
    }
}
