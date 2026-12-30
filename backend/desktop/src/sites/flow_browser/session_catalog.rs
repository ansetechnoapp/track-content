//! Persistance et commutation du catalogue de sessions multi-comptes du Navigateur.

use super::super::browser_sessions::{self, BrowserSession, Catalog, DEFAULT_SESSION_ID};
use super::{BROWSER_HOME_URL, FlowBrowser, PageId};
use crate::host_window::HostWakeup;
use crate::workspace_hub::store::cef_sessions_catalog_path;
use std::time::Duration;

#[derive(Clone)]
pub(super) enum CatalogIoOperation {
    Load,
    Save { action: Option<CatalogAction> },
}

#[derive(Clone)]
pub(super) enum CatalogAction {
    Create(String),
    Delete(String),
}

pub(super) struct CatalogIoResult {
    pub(super) operation: CatalogIoOperation,
    pub(super) result: Result<Catalog, String>,
}

impl FlowBrowser {
    pub(super) fn poll_catalog_io(&mut self, ctx: &HostWakeup) {
        if let Some(task) = self.catalog_io_task.as_mut() {
            match task.try_take() {
                Ok(Some(Ok(result))) => {
                    self.catalog_io_task = None;
                    self.catalog_io_operation = None;
                    match result.operation {
                        CatalogIoOperation::Load => match result.result {
                            Ok(catalog) => {
                                let mut registration_error = None;
                                if let Some(session) = &self.session {
                                    for browser_session in catalog.sessions() {
                                        if browser_session.id == DEFAULT_SESSION_ID {
                                            continue;
                                        }
                                        if let Err(error) =
                                            session.component.register_session(&browser_session.id)
                                        {
                                            registration_error = Some(error);
                                            break;
                                        }
                                    }
                                }
                                if let Some(error) = registration_error {
                                    self.catalog_write_blocked = true;
                                    self.set_error_feedback(format!(
                                        "Impossible d’enregistrer les sessions rechargées dans Chromium : {error}"
                                    ));
                                } else {
                                    self.session_catalog = Some(catalog);
                                }
                                self.state_push_pending = true;
                            }
                            Err(error) => {
                                self.catalog_write_blocked = true;
                                self.set_error_feedback(format!("{error} · catalogue conservé."));
                            }
                        },
                        CatalogIoOperation::Save { action } => match result.result {
                            Ok(saved) => {
                                self.session_catalog = Some(saved);
                                self.state_push_pending = true;
                                if let Some(action) = action {
                                    match action {
                                        CatalogAction::Create(session_id) => {
                                            let mut registration_ok = true;
                                            if let Some(session) = &self.session
                                                && let Err(error) =
                                                    session.component.register_session(&session_id)
                                            {
                                                registration_ok = false;
                                                if self.pending_activate_session_id.as_deref()
                                                    == Some(session_id.as_str())
                                                {
                                                    self.pending_activate_session_id = None;
                                                }
                                                self.set_error_feedback(error);
                                            }
                                            if registration_ok
                                                && self.pending_activate_session_id.as_deref()
                                                    == Some(session_id.as_str())
                                            {
                                                let switch_res =
                                                    self.switch_browser_session_with_auto_extensions(
                                                        &session_id,
                                                    );
                                                if let Err(error) = switch_res {
                                                    self.pending_activate_session_id = None;
                                                    self.set_error_feedback(error);
                                                }
                                            }
                                        }
                                        CatalogAction::Delete(session_id) => {
                                            self.last_page_by_session.remove(&session_id);
                                            let victim_ids: Vec<PageId> = self
                                                .pages
                                                .iter()
                                                .filter(|page| page.session_id == session_id)
                                                .map(|page| page.id)
                                                .collect();
                                            let active_was_deleted = self
                                                .active_page_id
                                                .is_some_and(|id| victim_ids.contains(&id))
                                                || self.pending_activate_session_id.as_deref()
                                                    == Some(session_id.as_str())
                                                || (!self.pages.is_empty()
                                                    && victim_ids.len() == self.pages.len());
                                            if active_was_deleted {
                                                let fallback_page_id = self
                                                    .pages
                                                    .iter()
                                                    .rev()
                                                    .find(|page| {
                                                        page.session_id == DEFAULT_SESSION_ID
                                                    })
                                                    .map(|page| page.id);
                                                self.pending_activate_session_id =
                                                    Some(DEFAULT_SESSION_ID.to_owned());
                                                if let Some(session) = self.session.as_mut() {
                                                    if let Some(fallback_id) = fallback_page_id {
                                                        let _ = session
                                                            .component
                                                            .activate_page(fallback_id);
                                                    } else {
                                                        let _ = session
                                                            .component
                                                            .open_url_in_session(
                                                                BROWSER_HOME_URL,
                                                                DEFAULT_SESSION_ID,
                                                                false,
                                                            );
                                                    }
                                                } else if fallback_page_id.is_none() {
                                                    let _ = self.reopen_cached_page_in_session(
                                                        BROWSER_HOME_URL,
                                                        DEFAULT_SESSION_ID,
                                                    );
                                                }
                                            }
                                            if let Some(session) = self.session.as_mut() {
                                                for page_id in victim_ids {
                                                    let _ = session.component.close_page(page_id);
                                                }
                                            } else {
                                                self.pages
                                                    .retain(|page| page.session_id != session_id);
                                            }
                                        }
                                    }
                                }
                            }
                            Err(error) => {
                                self.pending_activate_session_id = None;
                                if error.starts_with("Le catalogue a changé dans une autre fenêtre")
                                {
                                    self.catalog_write_blocked = true;
                                    self.session_catalog = None;
                                }
                                self.set_error_feedback(error);
                            }
                        },
                    }
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.catalog_io_task = None;
                    self.catalog_write_blocked =
                        matches!(self.catalog_io_operation, Some(CatalogIoOperation::Load));
                    self.catalog_io_operation = None;
                    self.set_error_feedback(format!("Worker du catalogue interrompu : {error}"));
                }
                Ok(None) => {}
            }
        }
        if self.catalog_io_task.is_none()
            && self.session_catalog.is_none()
            && !self.catalog_write_blocked
        {
            match cef_sessions_catalog_path() {
                Ok(path) => match super::super::jobs_poll::Task::spawn(
                    "sites-browser-sessions-load",
                    ctx.clone(),
                    move || {
                        let result = browser_sessions::load(&path);
                        Ok(CatalogIoResult {
                            operation: CatalogIoOperation::Load,
                            result,
                        })
                    },
                ) {
                    Ok(task) => {
                        self.catalog_io_operation = Some(CatalogIoOperation::Load);
                        self.catalog_io_task = Some(task);
                    }
                    Err(error) => {
                        self.catalog_write_blocked = true;
                        self.set_error_feedback(format!(
                            "Impossible de démarrer la lecture du catalogue : {error}"
                        ));
                    }
                },
                Err(error) => {
                    self.catalog_write_blocked = true;
                    self.set_error_feedback(format!("Chemin du catalogue indisponible : {error}"));
                }
            }
        }
        if self.catalog_io_task.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn schedule_catalog_save(
        &mut self,
        expected: Catalog,
        catalog: Catalog,
        action: Option<CatalogAction>,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        if self.catalog_write_blocked {
            return Err("Le catalogue invalide ou inconnu est conservé; aucune modification ne sera écrite.".into());
        }
        if self.catalog_io_task.is_some() {
            return Err("La sauvegarde des sessions est déjà en cours.".into());
        }
        let path = cef_sessions_catalog_path()?;
        let expected_catalog = expected.clone();
        let operation_catalog = catalog.clone();
        let operation = CatalogIoOperation::Save {
            action: action.clone(),
        };
        let task = super::super::jobs_poll::Task::spawn(
            "sites-browser-sessions-save",
            ctx.clone(),
            move || {
                let result =
                    browser_sessions::save_if_current(&path, &expected_catalog, &operation_catalog)
                        .map(|()| operation_catalog);
                if let (Ok(_), Some(CatalogAction::Delete(session_id))) = (&result, &action) {
                    browser_sessions::unlink_from_channels(session_id);
                }
                Ok(CatalogIoResult {
                    operation: CatalogIoOperation::Save { action },
                    result,
                })
            },
        )?;
        self.catalog_io_operation = Some(operation);
        self.catalog_io_task = Some(task);
        Ok(())
    }

    pub fn create_browser_session(
        &mut self,
        name: &str,
        ctx: &HostWakeup,
    ) -> Result<String, String> {
        let expected = self
            .session_catalog
            .clone()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        let mut catalog = expected.clone();
        let session = catalog.create(name)?;
        let id = session.id.clone();
        self.pending_activate_session_id = Some(id.clone());
        self.state_push_pending = true;
        if let Err(error) = self.schedule_catalog_save(
            expected,
            catalog,
            Some(CatalogAction::Create(id.clone())),
            ctx,
        ) {
            self.pending_activate_session_id = None;
            return Err(error);
        }
        Ok(id)
    }

    pub fn rename_browser_session(
        &mut self,
        id: &str,
        name: &str,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        let expected = self
            .session_catalog
            .clone()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        let mut catalog = expected.clone();
        catalog.rename(id, name)?;
        self.schedule_catalog_save(expected, catalog, None, ctx)
    }

    pub fn delete_browser_session(
        &mut self,
        id: &str,
        ctx: &HostWakeup,
    ) -> Result<bool, String> {
        let expected = self
            .session_catalog
            .clone()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        let mut catalog = expected.clone();
        catalog.delete(id)?;
        let was_active = self.active_session_id() == Some(id)
            || self.pending_activate_session_id.as_deref() == Some(id);
        self.schedule_catalog_save(
            expected,
            catalog,
            Some(CatalogAction::Delete(id.to_owned())),
            ctx,
        )?;
        self.state_push_pending = true;
        Ok(was_active)
    }

    pub(in crate::sites) fn clear_pending_session_switch(&mut self) {
        self.pending_activate_session_id = None;
        self.state_push_pending = true;
    }

    pub fn retry_browser_sessions_catalog(&mut self) {
        if self.catalog_io_task.is_none() {
            self.session_catalog = None;
            self.catalog_write_blocked = false;
            self.error_feedback = None;
            self.state_push_pending = true;
        }
    }

    pub fn browser_sessions_need_retry(&self) -> bool {
        self.catalog_write_blocked && self.catalog_io_task.is_none()
    }

    pub fn browser_sessions_busy(&self) -> bool {
        self.catalog_io_task.is_some()
    }

    pub fn sessions(&self) -> &[BrowserSession] {
        self.session_catalog
            .as_ref()
            .map(Catalog::sessions)
            .unwrap_or(&[])
    }

    pub fn page_session_id(&self, page_id: PageId) -> Option<&str> {
        self.pages
            .iter()
            .find(|page| page.id == page_id)
            .map(|page| page.session_id.as_str())
    }

    pub fn active_session_id(&self) -> Option<&str> {
        if let Some(pending) = self.pending_activate_session_id.as_deref() {
            return Some(pending);
        }
        if let Some(active) = self.active_page_id
            && let Some(session_id) = self.page_session_id(active)
        {
            return Some(session_id);
        }
        self.startup_pages
            .get(self.startup_active_index)
            .map(|page| page.state.session_id.as_str())
    }

    pub fn switch_browser_session(&mut self, session_id: &str) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine l’action en cours avant de changer de session.".into());
        }
        if !self
            .session_catalog
            .as_ref()
            .is_some_and(|catalog| catalog.contains(session_id))
        {
            return Err("Session navigateur inconnue; aucune page n’a été ouverte.".into());
        }
        let last_used = self
            .last_page_by_session
            .get(session_id)
            .copied()
            .filter(|page_id| {
                self.pages
                    .iter()
                    .any(|page| page.id == *page_id && page.session_id == session_id)
            });
        let result = if let Some(page_id) = last_used.or_else(|| {
            self.pages
                .iter()
                .rev()
                .find(|page| page.session_id == session_id)
                .map(|page| page.id)
        }) {
            self.last_page_by_session
                .insert(session_id.to_owned(), page_id);
            self.activate_page(page_id)
        } else if let Some(session) = self.session.as_mut() {
            session
                .component
                .open_url_in_session(BROWSER_HOME_URL, session_id, false)
        } else {
            self.reopen_cached_page_in_session(BROWSER_HOME_URL, session_id)
        };
        if result.is_ok() {
            self.pending_activate_session_id = Some(session_id.to_owned());
            self.state_push_pending = true;
        }
        result
    }
}
