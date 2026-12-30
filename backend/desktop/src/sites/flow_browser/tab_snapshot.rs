//! Persistance asynchrone (`browser-tabs.json`) et restauration filtrée par
//! catalogue des onglets du Navigateur intégré.

use super::super::browser_sessions::DEFAULT_SESSION_ID;
use super::super::browser_tabs::{self, PageState, Snapshot};
use super::{
    BROWSER_HOME_URL, FlowBrowser, StartupPage, TITLE_ONLY_SNAPSHOT_SAVE_INTERVAL, page_recovery,
    profile,
};
use crate::host_window::HostWakeup;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub(super) enum SnapshotIoRequest {
    Load {
        generation: u64,
    },
    Save {
        sequence: u64,
        snapshot: Snapshot,
    },
    #[cfg(test)]
    Clear {
        sequence: u64,
        session_ids: Vec<String>,
    },
}

pub(super) struct SnapshotIoResult {
    pub(super) request: SnapshotIoRequest,
    pub(super) result: Result<Option<Snapshot>, String>,
}

pub(super) fn tabs_snapshot_path() -> Result<PathBuf, String> {
    let profile = profile()?;
    let directory = profile
        .parent()
        .ok_or("Dossier local du navigateur indisponible.")?;
    Ok(directory.join("browser-tabs.json"))
}

impl FlowBrowser {
    #[cfg(test)]
    pub(super) fn queue_snapshot_clear(&mut self) {
        self.snapshot_io_sequence = self.snapshot_io_sequence.wrapping_add(1);
        let session_ids = self
            .session_catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .sessions()
                    .iter()
                    .map(|session| session.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.pending_snapshot_io = Some(SnapshotIoRequest::Clear {
            sequence: self.snapshot_io_sequence,
            session_ids,
        });
        self.snapshot_retry_at = None;
    }

    pub(super) fn queue_snapshot_save(&mut self, snapshot: Snapshot) {
        self.snapshot_io_sequence = self.snapshot_io_sequence.wrapping_add(1);
        self.pending_snapshot = Some(snapshot.clone());
        self.last_title_snapshot_save_at = Some(Instant::now());
        self.pending_snapshot_io = Some(SnapshotIoRequest::Save {
            sequence: self.snapshot_io_sequence,
            snapshot,
        });
        self.snapshot_retry_at = None;
    }

    pub(super) fn poll_snapshot_io(&mut self, ctx: &HostWakeup) {
        if let Some(task) = self.snapshot_io_task.as_mut() {
            match task.try_take() {
                Ok(Some(Ok(result))) => {
                    self.snapshot_io_task = None;
                    self.snapshot_io_in_flight = None;
                    self.apply_snapshot_io_result(result);
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.snapshot_io_task = None;
                    let failed = self.snapshot_io_in_flight.take();
                    self.set_error_feedback(format!(
                        "Worker de sauvegarde des onglets interrompu : {error}"
                    ));
                    self.retry_snapshot_operation(failed);
                }
                Ok(None) => {}
            }
        }
        if self.snapshot_io_task.is_some()
            || self.snapshot_retry_at.is_some_and(|at| Instant::now() < at)
        {
            return;
        }
        let Some(request) = self.pending_snapshot_io.take() else {
            return;
        };
        let worker_request = request.clone();
        match super::super::jobs_poll::Task::spawn(
            "sites-browser-tabs-io",
            ctx.clone(),
            move || {
                let result = tabs_snapshot_path().and_then(|path| match &worker_request {
                    SnapshotIoRequest::Load { .. } => browser_tabs::load(&path),
                    SnapshotIoRequest::Save { snapshot, .. } => {
                        browser_tabs::save(&path, snapshot).map(|()| None)
                    }
                    #[cfg(test)]
                    SnapshotIoRequest::Clear { session_ids, .. } => {
                        browser_tabs::clear_validated(&path, session_ids).map(|()| None)
                    }
                });
                Ok(SnapshotIoResult {
                    request: worker_request,
                    result,
                })
            },
        ) {
            Ok(task) => {
                self.snapshot_io_in_flight = Some(request);
                self.snapshot_io_task = Some(task);
            }
            Err(error) => {
                self.set_error_feedback(error);
                self.pending_snapshot_io = Some(request);
                self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
            }
        }
    }

    pub(super) fn apply_snapshot_io_result(&mut self, result: SnapshotIoResult) {
        match result.request {
            SnapshotIoRequest::Load { generation } => {
                if self.snapshot_restore_generation != Some(generation)
                    || generation != self.session_generation
                {
                    return;
                }
                self.snapshot_restore_generation = None;
                self.saved_tabs_known = true;
                match result.result {
                    Ok(Some(snapshot)) => {
                        let mut filtered_pages = Vec::with_capacity(snapshot.pages.len());
                        let mut filtered_active = 0usize;
                        let mut saw_orphan = false;
                        for (idx, page) in snapshot.pages.iter().enumerate() {
                            let valid = self
                                .session_catalog
                                .as_ref()
                                .is_some_and(|catalog| catalog.contains(&page.session_id));
                            if !valid {
                                saw_orphan = true;
                                continue;
                            }
                            if idx == snapshot.active_index {
                                filtered_active = filtered_pages.len();
                            }
                            filtered_pages.push(PageState {
                                url: if page.url == "about:blank" {
                                    BROWSER_HOME_URL.to_owned()
                                } else {
                                    page.url.clone()
                                },
                                session_id: page.session_id.clone(),
                                title: page.title.clone(),
                                last_in_session: page.last_in_session,
                            });
                        }
                        if saw_orphan
                            && let Ok(path) = tabs_snapshot_path()
                        {
                            browser_tabs::backup_orphan_snapshot(&path);
                        }
                        if filtered_pages.is_empty() {
                            self.startup_pages = vec![StartupPage::lazy(PageState::new(
                                BROWSER_HOME_URL,
                                DEFAULT_SESSION_ID,
                            ))];
                            self.startup_active_index = 0;
                            self.requested_url = BROWSER_HOME_URL.to_owned();
                            self.last_saved_snapshot = None;
                            self.pending_snapshot = None;
                            self.state_push_pending = true;
                            self.set_status(
                                "Sessions absentes du catalogue écartées · sauvegarde conservée en secours.",
                            );
                            self.append_waiting_pages(false);
                            return;
                        }
                        if saw_orphan {
                            filtered_active = filtered_active.min(filtered_pages.len() - 1);
                            self.set_status(
                                "Pages de sessions supprimées écartées (copie browser-tabs.orphans-backup.json créée).",
                            );
                        }
                        let source_active = if saw_orphan {
                            filtered_active
                        } else {
                            snapshot.active_index
                        };
                        let (deduped_pages, deduped_active_index) =
                            browser_tabs::deduplicate_home_pages(filtered_pages, source_active);
                        self.startup_pages = deduped_pages
                            .into_iter()
                            .map(StartupPage::lazy)
                            .collect();
                        self.startup_active_index = deduped_active_index;
                        self.requested_url = self
                            .startup_pages
                            .get(self.startup_active_index)
                            .map(|page| page.state.url.clone())
                            .unwrap_or_else(|| BROWSER_HOME_URL.to_owned());
                        self.last_saved_snapshot = if saw_orphan { None } else { Some(snapshot) };
                        self.pending_snapshot = None;
                        self.state_push_pending = true;
                        if !saw_orphan {
                            self.set_status("Restauration des onglets du Navigateur…");
                        }
                        self.append_waiting_pages(true);
                    }
                    Ok(None) => self.append_waiting_pages(false),
                    Err(error) => {
                        self.snapshot_write_blocked = true;
                        self.restore_on_next_open = self.restore_tabs_enabled;
                        self.set_error_feedback(format!(
                            "{error} · la sauvegarde est conservée; ouverture de l’adresse demandée."
                        ));
                        self.append_waiting_pages(false);
                    }
                }
            }
            SnapshotIoRequest::Save { sequence, snapshot } => match result.result {
                Ok(_) => {
                    self.saved_tabs_known = true;
                    if sequence == self.snapshot_io_sequence {
                        self.last_saved_snapshot = Some(snapshot.clone());
                        self.last_title_snapshot_save_at = Some(Instant::now());
                        if self.pending_snapshot.as_ref() == Some(&snapshot) {
                            self.pending_snapshot = None;
                        }
                    }
                    self.snapshot_retry_at = None;
                }
                Err(error) => {
                    if sequence == self.snapshot_io_sequence {
                        self.set_error_feedback(error);
                        self.pending_snapshot = Some(snapshot.clone());
                        self.pending_snapshot_io =
                            Some(SnapshotIoRequest::Save { sequence, snapshot });
                        self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
                    }
                }
            },
            #[cfg(test)]
            SnapshotIoRequest::Clear { sequence, .. } => match result.result {
                Ok(_) => {
                    self.saved_tabs_known = true;
                    if sequence == self.snapshot_io_sequence {
                        self.last_saved_snapshot = None;
                        self.pending_snapshot = None;
                    }
                    self.snapshot_retry_at = None;
                }
                Err(error) => {
                    if sequence == self.snapshot_io_sequence {
                        self.set_error_feedback(error);
                        self.snapshot_write_blocked = true;
                    }
                }
            },
        }
    }

    fn retry_snapshot_operation(&mut self, failed: Option<SnapshotIoRequest>) {
        let Some(failed) = failed else {
            return;
        };
        match failed {
            SnapshotIoRequest::Load { generation }
                if self.snapshot_restore_generation == Some(generation)
                    && generation == self.session_generation =>
            {
                self.snapshot_restore_generation = None;
                self.restore_on_next_open = self.restore_tabs_enabled;
                self.set_error_feedback(
                    "Lecture du snapshot interrompue; fichier conservé, ouverture de l’adresse demandée.",
                );
                self.append_waiting_pages(false);
            }
            SnapshotIoRequest::Save { sequence, snapshot }
                if sequence == self.snapshot_io_sequence =>
            {
                self.pending_snapshot_io = Some(SnapshotIoRequest::Save { sequence, snapshot });
                self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
            }
            #[cfg(test)]
            SnapshotIoRequest::Clear {
                sequence,
                session_ids,
            } if sequence == self.snapshot_io_sequence => {
                self.pending_snapshot_io = Some(SnapshotIoRequest::Clear {
                    sequence,
                    session_ids,
                });
                self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
            }
            _ => {}
        }
    }

    #[cfg(test)]
    pub fn set_restore_tabs_enabled(&mut self, enabled: bool) -> Result<(), String> {
        if self.snapshot_write_blocked {
            return Err("La sauvegarde actuelle est invalide ou d’une version inconnue; elle est conservée.".into());
        }
        if enabled == self.restore_tabs_enabled {
            return Ok(());
        }
        if !enabled {
            if self.session_catalog.is_none() {
                return Err("Le catalogue des sessions est encore en cours de lecture; réessaie avant de désactiver la restauration.".into());
            }
            self.queue_snapshot_clear();
            self.last_saved_snapshot = None;
            self.pending_snapshot = None;
            self.snapshot_restore_generation = None;
            if self.session.is_none() && self.pages.is_empty() {
                self.restore_on_next_open = true;
            }
        } else if self.session.is_none() && self.pages.is_empty() {
            self.restore_on_next_open = true;
        }
        self.restore_tabs_enabled = enabled;
        Ok(())
    }

    pub fn restore_tabs_enabled(&self) -> bool {
        self.restore_tabs_enabled
    }

    pub(super) fn persist_pages(&mut self, force: bool) -> Result<(), String> {
        if self.snapshot_write_blocked
            || !self.restore_tabs_enabled
            || self.restore_on_next_open
            || !self.startup_pages.is_empty()
        {
            return Ok(());
        }
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.component.restore_pending())
        {
            return Ok(());
        }
        let (pages, active_index) = page_recovery::build_page_states_from_live(
            &self.pages,
            self.active_page_id,
            &self.last_page_by_session,
        );
        if pages.is_empty() {
            return Ok(());
        }
        let snapshot = match Snapshot::new(pages, active_index) {
            Ok(snapshot) => snapshot,
            Err(_) => {
                // Keep the previous saved snapshot untouched instead of clearing it.
                return Ok(());
            }
        };
        if self.snapshot_retry_at.is_some_and(|at| Instant::now() < at) {
            return Ok(());
        }
        if (!force && self.last_saved_snapshot.as_ref() == Some(&snapshot))
            || self.pending_snapshot.as_ref() == Some(&snapshot)
        {
            return Ok(());
        }
        if !force
            && self
                .last_saved_snapshot
                .as_ref()
                .is_some_and(|saved| saved.structural_eq(&snapshot))
            && self
                .last_title_snapshot_save_at
                .is_some_and(|at| at.elapsed() < TITLE_ONLY_SNAPSHOT_SAVE_INTERVAL)
        {
            return Ok(());
        }
        self.queue_snapshot_save(snapshot);
        Ok(())
    }
}
