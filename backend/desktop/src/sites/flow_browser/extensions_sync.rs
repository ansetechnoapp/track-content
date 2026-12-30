//! Orchestration asynchrone des extensions partagées CEF (sync Web Store,
//! installation locale, activation/désactivation, mises à jour et redémarrage).

use super::super::browser_extensions;
use super::super::browser_sessions::DEFAULT_SESSION_ID;
use super::{FlowBrowser, StartupPage, embed, page_recovery, profile};
use crate::host_window::HostWakeup;
use embed::protocol::Command;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(super) struct ExtensionIoResult {
    pub(super) catalog: Option<browser_extensions::Catalog>,
    pub(super) fingerprint: Option<u64>,
    pub(super) notice: Option<String>,
    pub(super) error: Option<String>,
}

impl FlowBrowser {
    pub(super) fn ensure_extensions_catalog_loaded(&mut self) {
        if self.extensions_catalog_loaded {
            return;
        }
        self.extensions_catalog_loaded = true;
        match profile().and_then(|dir| browser_extensions::load_catalog(&dir)) {
            Ok(catalog) => {
                self.extensions_catalog = catalog;
                self.extensions_last_error = None;
            }
            Err(error) => {
                self.extensions_last_error = Some(error);
            }
        }
    }

    pub fn extensions_snapshot(&self) -> serde_json::Value {
        browser_extensions::extensions_snapshot(
            &self.extensions_catalog,
            &self.loaded_extension_ids,
            self.extensions_busy,
            self.extensions_last_error.as_deref(),
        )
    }

    pub(super) fn extension_session_ids(&self) -> Vec<String> {
        self.session_catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .sessions()
                    .iter()
                    .map(|session| session.id.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec![DEFAULT_SESSION_ID.to_owned()])
    }

    pub(super) fn refresh_extensions_catalog_if_stale(&mut self) {
        if self.controlled || self.session.is_none() {
            return;
        }
        self.ensure_extensions_catalog_loaded();
        let Ok(dir) = profile() else {
            return;
        };
        let session_ids = self.extension_session_ids();
        let fp = browser_extensions::compute_extensions_dir_fingerprint(&dir, &session_ids);
        if fp == self.extensions_dir_fingerprint {
            return;
        }
        match browser_extensions::sync_webstore_extensions(&dir, &session_ids) {
            Ok(report) => {
                self.extensions_catalog = report.catalog;
                self.extensions_catalog_loaded = true;
                self.extensions_dir_fingerprint = fp;
                self.extensions_last_scan_at = Some(Instant::now());
                self.state_push_pending = true;
            }
            Err(error) => {
                eprintln!("[browser-extensions] pre-switch sync skipped: {error}");
            }
        }
    }

    pub fn sync_extensions(&mut self, ctx: &HostWakeup) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Ok(());
        }
        let session_ids = self.extension_session_ids();
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.extensions_last_scan_at = Some(Instant::now());
        self.state_push_pending = true;
        let task = super::super::jobs_poll::Task::spawn(
            "sites-browser-extensions-sync",
            ctx.clone(),
            move || {
                let outcome = profile().and_then(|dir| {
                    let fp =
                        browser_extensions::compute_extensions_dir_fingerprint(&dir, &session_ids);
                    let report = browser_extensions::sync_webstore_extensions(&dir, &session_ids)?;
                    Ok((report, fp))
                });
                Ok(match outcome {
                    Ok((report, fp)) => {
                        let notice = match (report.synced_count, report.removed_count) {
                            (s, 0) if s > 0 => Some(format!(
                                "{s} extension(s) Web Store synchronisée(s). Active(s) partout au prochain changement de session."
                            )),
                            (0, r) if r > 0 => Some(format!(
                                "{r} extension(s) retirée(s) du profil partagé. Retrait appliqué partout au prochain changement de session."
                            )),
                            (s, r) if s > 0 && r > 0 => Some(format!(
                                "Extensions synchronisées ({s} ajoutée(s), {r} retirée(s)). Changements appliqués partout au prochain changement de session."
                            )),
                            _ => None,
                        };
                        ExtensionIoResult {
                            catalog: Some(report.catalog),
                            fingerprint: Some(fp),
                            notice,
                            error: None,
                        }
                    }
                    Err(error) => ExtensionIoResult {
                        catalog: None,
                        fingerprint: None,
                        notice: None,
                        error: Some(error),
                    },
                })
            },
        )?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    /// Télécharge les nouvelles versions; elles servent au prochain démarrage.
    pub fn update_extensions(
        &mut self,
        only: Option<String>,
        accept_permissions: bool,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Err("Une opération sur les extensions est déjà en cours.".into());
        }
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        let task = super::super::jobs_poll::Task::spawn(
            "sites-browser-extensions-update",
            ctx.clone(),
            move || {
                let outcome = profile().and_then(|dir| {
                    let report = browser_extensions::updates::update_webstore_extensions(
                        &dir,
                        only.as_deref(),
                        accept_permissions,
                    )?;
                    Ok((report, browser_extensions::load_catalog(&dir)?))
                });
                Ok(match outcome {
                    Ok((report, catalog)) => ExtensionIoResult {
                        catalog: Some(catalog),
                        fingerprint: None,
                        notice: (!report.updated.is_empty()).then(|| {
                            format!(
                                "Extensions mises à jour : {}. Actives au prochain démarrage du navigateur.",
                                report.updated.join(", ")
                            )
                        }),
                        error: (!report.errors.is_empty()).then(|| report.errors.join(" ; ")),
                    },
                    Err(error) => ExtensionIoResult {
                        catalog: None,
                        fingerprint: None,
                        notice: None,
                        error: Some(error),
                    },
                })
            },
        )?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    pub fn install_local_extension(&mut self, path: &str, ctx: &HostWakeup) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Err("Une opération sur les extensions est déjà en cours.".into());
        }
        let target = PathBuf::from(path.trim());
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        let task = super::super::jobs_poll::Task::spawn(
            "sites-browser-extensions-install",
            ctx.clone(),
            move || {
                let outcome = profile().and_then(|dir| {
                    let record = browser_extensions::install_local_path(&dir, &target)?;
                    let catalog = browser_extensions::load_catalog(&dir)?;
                    Ok((record, catalog))
                });
                Ok(match outcome {
                    Ok((record, catalog)) => ExtensionIoResult {
                        catalog: Some(catalog),
                        fingerprint: None,
                        notice: Some(format!(
                            "Extension « {} » ({}) ajoutée. Active partout au prochain changement de session.",
                            record.name, record.version
                        )),
                        error: None,
                    },
                    Err(error) => ExtensionIoResult {
                        catalog: None,
                        fingerprint: None,
                        notice: None,
                        error: Some(error),
                    },
                })
            },
        )?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    pub fn set_extension_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let dir = profile()?;
        let catalog = browser_extensions::set_enabled(&dir, id, enabled)?;
        self.extensions_catalog = catalog;
        self.extensions_catalog_loaded = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        Ok(())
    }

    pub fn remove_extension(&mut self, id: &str) -> Result<(), String> {
        let dir = profile()?;
        let catalog = browser_extensions::remove_extension(&dir, id)?;
        self.extensions_catalog = catalog;
        self.extensions_catalog_loaded = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        Ok(())
    }

    pub fn apply_extensions_restart(&mut self) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine la sélection ou l’import avant de redémarrer le navigateur.".into());
        }
        if self.closing_started.is_some() {
            self.pending_open = true;
            return Ok(());
        }
        if self.session.is_none() {
            return Ok(());
        }
        self.advance_session_generation();
        self.startup_retry_used = false;
        self.snapshot_restore_generation = None;
        let (states, active_idx) = page_recovery::build_page_states_from_live(
            &self.pages,
            self.active_page_id,
            &self.last_page_by_session,
        );
        let (states, active_idx) = self.filter_startup_pages_by_catalog(states, active_idx);
        self.startup_pages = states.into_iter().map(StartupPage::lazy).collect();
        self.startup_active_index = active_idx;
        if let Some(page) = self.startup_pages.get(self.startup_active_index) {
            self.requested_url = page.state.url.clone();
        }
        if let Some(session) = &self.session {
            session.component.send(Command::Close)?;
            self.controller.take();
            self.closing_started = Some(Instant::now());
            self.pending_open = true;
            self.set_status("Application des extensions · redémarrage du navigateur…");
            self.state_push_pending = true;
        }
        Ok(())
    }

    pub(super) fn poll_extensions_io(&mut self, ctx: &HostWakeup) {
        self.ensure_extensions_catalog_loaded();
        if let Some(task) = self.extensions_io_task.as_mut() {
            match task.try_take() {
                Ok(Some(Ok(result))) => {
                    self.extensions_io_task = None;
                    self.extensions_busy = false;
                    if let Some(fp) = result.fingerprint {
                        self.extensions_dir_fingerprint = fp;
                    }
                    if let Some(catalog) = result.catalog {
                        self.extensions_catalog = catalog;
                        self.extensions_catalog_loaded = true;
                    }
                    if let Some(notice) = result.notice {
                        self.set_status(notice);
                    }
                    self.extensions_last_error = result.error;
                    self.state_push_pending = true;
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.extensions_io_task = None;
                    self.extensions_busy = false;
                    self.extensions_last_error = Some(error);
                    self.state_push_pending = true;
                }
                Ok(None) => return,
            }
        }
        if !self.controlled
            && self.session.is_some()
            && self
                .extensions_last_scan_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(3))
        {
            self.extensions_last_scan_at = Some(Instant::now());
            if let Ok(dir) = profile() {
                let session_ids = self.extension_session_ids();
                let fp = browser_extensions::compute_extensions_dir_fingerprint(&dir, &session_ids);
                if fp != self.extensions_dir_fingerprint {
                    let _ = self.sync_extensions(ctx);
                } else if browser_extensions::updates::check_due(&dir) {
                    let _ = self.update_extensions(None, false, ctx);
                }
            }
        }
    }
}
