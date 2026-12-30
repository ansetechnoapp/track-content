//! Workspace activity controls lifetime; overlays only mask the native viewport.
use super::{
    BROWSER_HOME_URL, Command, FlowBrowser, PageId, PageState,
    embed::protocol::MAX_PAGES,
    page_recovery::{StartupPage, build_page_states_from_live},
    saved_page_url,
};
use std::time::{Duration, Instant};
#[cfg(test)]
use serde_json::{Value, json};

#[derive(Clone, Copy, Default)]
pub(super) struct Presentation {
    pub viewport_visible: bool,
}

impl Presentation {
    pub fn new(workspace_active: bool, viewport_visible: bool) -> Self {
        Self {
            viewport_visible: workspace_active && viewport_visible,
        }
    }
}

pub(super) const AGENT_CONTROLLED_IDLE_TIMEOUT: std::time::Duration =
    std::time::Duration::from_secs(300);
const AGENT_RECENT_ACTIVITY_HOLD: std::time::Duration = std::time::Duration::from_secs(60);
/// Délai minimal entre deux synchronisations automatiques d’extensions au changement de session.
const EXTENSIONS_AUTO_RESTART_COOLDOWN: Duration = Duration::from_secs(2);

fn is_extension_management_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("chrome://extensions")
        || lower.starts_with("https://chromewebstore.google.com/")
        || lower.starts_with("https://chrome.google.com/webstore")
}

/// Surfaces de création ou de mise en ligne où un redémarrage automatique du
/// moteur CEF risquerait d’interrompre un envoi YouTube/TikTok ou une génération Flow.
fn is_active_creation_or_upload_url(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url.trim()) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    let path = parsed.path().to_ascii_lowercase();
    host == "studio.youtube.com"
        || matches!(host.as_str(), "flow.google.com" | "flow.google")
        // Flow insère parfois la langue : /fx/fr/tools/flow.
        || (host == "labs.google" && path.starts_with("/fx/") && path.contains("/tools/flow"))
        || ((host == "tiktok.com" || host.ends_with(".tiktok.com"))
            && (path.starts_with("/tiktokstudio") || path.starts_with("/creator-center")))
}

/// Ajoute une page cible en respectant strictement `MAX_PAGES` (32) afin de ne
/// jamais dépasser le contrat `StartupRestore` lors d’un redémarrage d’extensions.
fn push_bounded_startup_page(
    startup_pages: &mut Vec<StartupPage>,
    page: StartupPage,
    mut protected_index: Option<usize>,
) -> usize {
    while startup_pages.len() >= MAX_PAGES {
        let evict_idx = (0..startup_pages.len())
            .find(|&idx| Some(idx) != protected_index)
            .unwrap_or(0);
        startup_pages.remove(evict_idx);
        if let Some(protected) = protected_index.as_mut() {
            if evict_idx < *protected {
                *protected -= 1;
            } else if evict_idx == *protected {
                protected_index = None;
            }
        }
    }
    let idx = startup_pages.len();
    startup_pages.push(page);
    idx
}

impl FlowBrowser {
    pub(in crate::sites) fn is_process_running(&self) -> bool {
        self.session.is_some() || self.startup_task.is_some()
    }

    /// Quelqu’un navigue à la main, ou le Navigateur s’ouvre pour lui : une sonde
    /// ne doit alors ni fermer ni relancer Chromium.
    pub(in crate::sites) fn manual_session_active(&self) -> bool {
        !self.controlled && (self.is_process_running() || self.pending_open)
    }

    pub(in crate::sites) fn is_busy_for_idle_reaper(&self) -> bool {
        self.closing_started.is_some()
            || self.startup_task.is_some()
            || self.resume_picker_after_mode_switch
            || self.import_busy()
            || self
                .controller
                .as_ref()
                .is_some_and(|c| c.state.phase.picking())
            || self
                .session
                .as_ref()
                .is_some_and(|s| s.component.restore_pending())
            || (self.background_requested && !self.controlled)
            || self
                .last_agent_activity_at
                .is_some_and(|at| at.elapsed() < AGENT_RECENT_ACTIVITY_HOLD)
    }

    pub(in crate::sites) fn idle_timeout_override(&self) -> Option<std::time::Duration> {
        (self.controlled && !self.is_busy_for_idle_reaper())
            .then_some(AGENT_CONTROLLED_IDLE_TIMEOUT)
    }

    pub(in crate::sites) fn sleep_idle_session(&mut self) -> bool {
        if !self.is_process_running() {
            return false;
        }
        self.restore_on_next_open = true;
        if let Some(task) = self.startup_task.take() {
            task.cancel.store(true, std::sync::atomic::Ordering::Release);
        }
        self.session = None;
        self.controller = None;
        self.closing_started = None;
        true
    }

    pub(in crate::sites) fn pending_open_url(&self) -> Option<&str> {
        if self.pending_open && !self.requested_url.trim().is_empty() {
            Some(&self.requested_url)
        } else {
            None
        }
    }

    /// Ouvre ou met au premier plan une fenêtre détachée autonome pour `session_id`.
    /// Retourne `Ok(true)` si une page existante a été détachée ou réactivée,
    /// ou `Ok(false)` lorsqu’un nouvel onglet vient d’être demandé (à détacher dès sa création).
    pub(in crate::sites) fn detach_browser_session(&mut self, session_id: &str) -> Result<bool, String> {
        if self.tab_actions_locked() || self.native_downloads.busy() {
            return Err("Termine la sélection ou l’import Flow avant de détacher une session.".into());
        }
        if !self
            .session_catalog
            .as_ref()
            .is_some_and(|catalog| catalog.contains(session_id))
        {
            return Err("Session navigateur inconnue; aucune fenêtre n’a été détachée.".into());
        }

        if let Some(detached_id) = self
            .pages
            .iter()
            .rev()
            .find(|page| page.session_id == session_id && page.detached)
            .map(|page| page.id)
        {
            self.last_page_by_session
                .insert(session_id.to_owned(), detached_id);
            self.pending_activate_session_id = Some(session_id.to_owned());
            self.state_push_pending = true;
            self.activate_page_with_auto_extensions(detached_id)?;
            return Ok(self.session.is_some() && self.closing_started.is_none());
        }

        let target_page = self
            .last_page_by_session
            .get(session_id)
            .copied()
            .filter(|page_id| {
                self.pages.iter().any(|page| {
                    page.id == *page_id && page.session_id == session_id && !page.detached
                })
            })
            .or_else(|| {
                self.pages
                    .iter()
                    .rev()
                    .find(|page| page.session_id == session_id && !page.detached)
                    .map(|page| page.id)
            });

        if let Some(page_id) = target_page {
            let is_discarded = self
                .pages
                .iter()
                .any(|page| page.id == page_id && page.discarded);
            if is_discarded
                && self.session.is_some()
                && self.closing_started.is_none()
                && !self.maybe_auto_restart_extensions_for_session(session_id, Some(page_id), None)?
            {
                self.last_page_by_session
                    .insert(session_id.to_owned(), page_id);
                self.detach_page(page_id)?;
                return Ok(true);
            }
            self.switch_browser_session_with_auto_extensions(session_id)?;
            if self.session.is_some() && self.closing_started.is_none() {
                self.detach_page(page_id)?;
                return Ok(true);
            }
            return Ok(false);
        }

        self.switch_browser_session_with_auto_extensions(session_id)?;
        Ok(false)
    }

    pub(super) fn extensions_pending_restart(&self) -> bool {
        self.extensions_catalog_loaded
            && super::browser_extensions::has_pending_changes(
                &self.extensions_catalog,
                &self.loaded_extension_ids,
            )
    }

    pub(super) fn has_live_creation_or_upload_page(&self) -> bool {
        self.pages
            .iter()
            .any(|page| !page.discarded && is_active_creation_or_upload_url(&page.url))
    }

    pub(super) fn plan_extensions_restart_pages(
        &self,
        target_session_id: &str,
        preferred_page_id: Option<PageId>,
        opening_url: Option<&str>,
    ) -> (Vec<StartupPage>, usize) {
        if let Some(url) = opening_url.and_then(saved_page_url) {
            let (states, active_idx) = build_page_states_from_live(
                &self.pages,
                self.active_page_id,
                &self.last_page_by_session,
            );
            let (states, active_idx) = if states.is_empty() {
                (states, 0)
            } else {
                self.filter_startup_pages_by_catalog(states, active_idx)
            };
            let mut startup_pages: Vec<StartupPage> =
                states.into_iter().map(StartupPage::lazy).collect();
            let active_index = push_bounded_startup_page(
                &mut startup_pages,
                StartupPage::eager(PageState::new(url, target_session_id)),
                Some(active_idx),
            );
            return (startup_pages, active_index);
        }

        let target_page_id = preferred_page_id
            .filter(|page_id| {
                self.pages
                    .iter()
                    .any(|page| page.id == *page_id && page.session_id == target_session_id)
            })
            .or_else(|| {
                self.last_page_by_session
                    .get(target_session_id)
                    .copied()
                    .filter(|page_id| {
                        self.pages
                            .iter()
                            .any(|page| page.id == *page_id && page.session_id == target_session_id)
                    })
            })
            .or_else(|| {
                self.pages
                    .iter()
                    .rev()
                    .find(|page| page.session_id == target_session_id)
                    .map(|page| page.id)
            });

        let (states, active_idx) = build_page_states_from_live(
            &self.pages,
            target_page_id.or(self.active_page_id),
            &self.last_page_by_session,
        );
        let (states, active_idx) = if states.is_empty() {
            (states, 0)
        } else {
            self.filter_startup_pages_by_catalog(states, active_idx)
        };
        let matched_target = target_page_id.is_some()
            && states
                .get(active_idx)
                .is_some_and(|page| page.session_id == target_session_id);
        let mut startup_pages: Vec<StartupPage> =
            states.into_iter().map(StartupPage::lazy).collect();
        let active_index = if matched_target {
            active_idx
        } else {
            push_bounded_startup_page(
                &mut startup_pages,
                StartupPage::eager(PageState::new(BROWSER_HOME_URL, target_session_id)),
                Some(active_idx),
            )
        };
        (startup_pages, active_index)
    }

    /// Si des extensions ont été ajoutées ou retirées dans une session, applique
    /// automatiquement la mise à jour au premier basculement vers une autre session
    /// afin que l’utilisateur n’ait aucun bouton manuel « Appliquer » à cliquer.
    fn maybe_auto_restart_extensions_for_session(
        &mut self,
        target_session_id: &str,
        preferred_page_id: Option<PageId>,
        opening_url: Option<&str>,
    ) -> Result<bool, String> {
        self.refresh_extensions_catalog_if_stale();
        let current_page_session = self
            .active_page_id
            .and_then(|id| self.page_session_id(id));
        if !self.extensions_pending_restart()
            || self.controlled
            || self.closing_started.is_some()
            || self.tab_actions_locked()
            || self.native_downloads.busy()
            || self.has_live_creation_or_upload_page()
            || current_page_session == Some(target_session_id)
            || !self
                .session_catalog
                .as_ref()
                .is_some_and(|catalog| catalog.contains(target_session_id))
            || !self.session.as_ref().is_some_and(|session| {
                session.view_created
                    && session.started_at.elapsed() >= EXTENSIONS_AUTO_RESTART_COOLDOWN
            })
        {
            return Ok(false);
        }

        let (startup_pages, active_index) =
            self.plan_extensions_restart_pages(target_session_id, preferred_page_id, opening_url);
        self.advance_session_generation();
        self.startup_retry_used = false;
        self.snapshot_restore_generation = None;
        self.startup_pages = startup_pages;
        self.startup_active_index = active_index;
        if let Some(page) = self.startup_pages.get(self.startup_active_index) {
            self.requested_url = page.state.url.clone();
        }
        self.pending_activate_session_id = Some(target_session_id.to_owned());
        if let Some(session) = &self.session {
            session.component.send(Command::Close)?;
            self.controller.take();
            self.closing_started = Some(Instant::now());
            self.pending_open = true;
            self.set_status("Synchronisation automatique des extensions…");
            self.state_push_pending = true;
            return Ok(true);
        }
        Ok(false)
    }

    pub(in crate::sites) fn switch_browser_session_with_auto_extensions(
        &mut self,
        session_id: &str,
    ) -> Result<(), String> {
        if self.maybe_auto_restart_extensions_for_session(session_id, None, None)? {
            return Ok(());
        }
        self.switch_browser_session(session_id)
    }

    pub(in crate::sites) fn activate_page_with_auto_extensions(
        &mut self,
        page_id: PageId,
    ) -> Result<(), String> {
        if let Some(target_session_id) = self.page_session_id(page_id).map(str::to_owned)
            && self.maybe_auto_restart_extensions_for_session(
                &target_session_id,
                Some(page_id),
                None,
            )?
        {
            return Ok(());
        }
        self.activate_page(page_id)
    }

    pub(in crate::sites) fn open_page_in_session_with_auto_extensions(
        &mut self,
        url: &str,
        session_id: &str,
        background: bool,
    ) -> Result<(), String> {
        if !background
            && saved_page_url(url).is_some()
            && self.maybe_auto_restart_extensions_for_session(session_id, None, Some(url))?
        {
            return Ok(());
        }
        self.open_page_in_session(url, session_id, background)
    }

    /// Met en veille les onglets des sessions inactives après le délai de grâce
    /// lorsque l’utilisateur consulte une session dédiée (hors vue globale `Toutes les sessions`).
    pub(in crate::sites) fn sleep_other_sessions_if_needed(
        &mut self,
        principal_view: bool,
    ) -> Result<(), String> {
        if principal_view
            || self.session.is_none()
            || self.pending_activate_session_id.is_some()
            || self.tab_actions_locked()
            || self.native_downloads.busy()
            || self.current_page().is_some_and(is_extension_management_url)
        {
            return Ok(());
        }
        let Some(active_session_id) = self.active_session_id().map(str::to_owned) else {
            return Ok(());
        };
        let protected_ids: Vec<i32> = self
            .pages
            .iter()
            .filter_map(|page| page.detached.then_some(page.id))
            .collect();
        let page_sessions: Vec<(i32, &str)> = self
            .pages
            .iter()
            .map(|page| (page.id, page.session_id.as_str()))
            .collect();
        let discard_pages = self.tab_suspender.select_other_session_pages_to_discard(
            std::time::Instant::now(),
            self.active_page_id,
            Some(active_session_id.as_str()),
            &page_sessions,
            protected_ids.as_slice(),
        );
        if !discard_pages.is_empty()
            && let Some(session) = self.session.as_mut()
        {
            for page_id in discard_pages {
                if let Err(error) = session.component.discard_page(page_id) {
                    self.tab_suspender.cancel_discard(page_id);
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::sites) fn lifecycle_diagnostics(&self) -> Value {
        let session = self.session.as_ref();
        let background_ready = self.background_requested
            && self.startup_task.is_none()
            && self.snapshot_restore_generation.is_none()
            && session.is_some_and(|session| {
                session.view_created
                    && session.component.ipc_connected()
                    && !session.component.restore_pending()
            });
        let mut locks = Vec::new();
        if self.closing_started.is_some() {
            locks.push("closing");
        }
        if self.resume_picker_after_mode_switch {
            locks.push("picker_resume");
        }
        if self.import_busy() {
            locks.push("media_import");
        }
        if self
            .controller
            .as_ref()
            .is_some_and(|c| c.state.phase.picking())
        {
            locks.push("media_selection");
        }
        if session.is_some_and(|s| s.component.restore_pending()) {
            locks.push("tab_restore");
        }
        json!({
            "state": if self.closing_started.is_some() {"closing"}
                else if self.startup_task.is_some() {"starting"}
                else if session.is_some() {"running"}
                else if self.pending_open {"open_requested"} else {"stopped"},
            "controlled": self.controlled,
            "background_requested": self.background_requested,
            "background_ready": background_ready,
            "viewport_visible": self.presentation.viewport_visible,
            "local_tools_menu_open": session
                .map(|session| session.component.requested_bounds().local_tools_menu_open)
                .unwrap_or(false),
            "trigger_rect_dip": session
                .and_then(|session| session.component.requested_bounds().trigger_rect),
            "occlusion_rect_dip": session
                .and_then(|session| session.component.requested_bounds().occlusion),
            "presentation_phase": session
                .map(|session| serde_json::to_value(session.component.presentation_phase()).unwrap_or(Value::Null))
                .unwrap_or_else(|| json!("hidden")),
            "presentation_revision": session.map(|session| session.component.presentation_revision()).unwrap_or(0),
            "presentation_evidence": "native_window_state_only",
            "controller_target_id": self.controller.as_ref().map(|controller| controller.target_id()),
            "controller_connected": self.controller.as_ref().is_some_and(|controller| controller.state.connected),
            "controller_error": self.controller.as_ref().and_then(|controller| controller.state.error.as_deref()),
            "attempt_log_directory": session.map(|session| session.component.attempt_log_directory().to_string_lossy().to_string()),
            "runtime_identity": super::embed::verified_runtime_identity().map(|runtime| json!({
                "root": runtime.root,
                "cef": runtime.cef,
                "chromium": runtime.chromium,
                "protocol_version": runtime.protocol_version,
                "files": runtime.hashes,
            })),
            "runtime_identity_validation": super::embed::runtime_identity_validation(),
            "pending_open": self.pending_open,
            "generation": self.session_generation,
            "snapshot_restore_generation": self.snapshot_restore_generation,
            "pending_snapshot_load": matches!(self.pending_snapshot_io, Some(super::SnapshotIoRequest::Load { .. })),
            "restore_tabs_enabled": self.restore_tabs_enabled,
            "restore_on_next_open": self.restore_on_next_open,
            "startup_generation": self.startup_task.as_ref().map(|task| task.generation),
            "process_id": session.map(|s| s.component.pid),
            "process_alive": session.is_some_and(|s| s.component.process_is_alive()),
            "ipc_connected": session.is_some_and(|s| s.component.ipc_connected()),
            "view_created": session.is_some_and(|s| s.view_created),
            "page_view_attached": self.has_page_view(),
            "tab_actions_locked": self.tab_actions_locked(),
            "tab_lock_reasons": locks,
            "restoring": session.is_some_and(|s| s.component.restore_pending()),
            "pending_startup_pages": self.startup_pages.len(),
            "active_page_id": self.active_page_id,
            "active_target_id": self.active_page_id.and_then(|id| self.pages.iter().find(|p| p.id == id)).and_then(|p| p.target_id.as_deref()),
            "pages": self.pages.iter().map(|p| json!({"page_id":p.id,"session_id":p.session_id,"title":p.title,"target_id":p.target_id})).collect::<Vec<_>>(),
            "status": self.status,
            "error": self.error_feedback,
            "closing_error": self.closing_error,
            "retry_available": self.can_retry_open(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FlowBrowser, PageInfo, SessionStartTask};
    use crate::sites::browser_sessions;
    use super::{
        MAX_PAGES, Presentation, is_active_creation_or_upload_url, is_extension_management_url,
    };
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };

    #[test]
    fn an_overlay_keeps_the_pending_browser_start_current() {
        let (_sender, receiver) = mpsc::sync_channel(1);
        let canceled = Arc::new(AtomicBool::new(false));
        let mut browser = FlowBrowser {
            session_generation: 7,
            startup_task: Some(SessionStartTask {
                generation: 7,
                cancel: Arc::clone(&canceled),
                receiver,
            }),
            ..FlowBrowser::default()
        };
        browser
            .poll_session_start(true, &crate::host_window::HostWakeup::noop())
            .unwrap();
        assert_eq!(browser.session_generation, 7);
        assert!(!canceled.load(Ordering::Acquire));
        assert!(browser.startup_task.is_some());

        // Leaving the workspace keeps an explicit hidden browser request alive.
        browser
            .poll_session_start(true, &crate::host_window::HostWakeup::noop())
            .unwrap();
        assert_eq!(browser.session_generation, 7);
        assert!(!canceled.load(Ordering::Acquire));
        assert!(browser.startup_task.is_some());
    }

    #[test]
    fn an_inactive_workspace_cannot_expose_its_native_child() {
        assert!(!Presentation::new(false, true).viewport_visible);
        assert!(Presentation::new(true, true).viewport_visible);
        assert!(!Presentation::new(true, false).viewport_visible);
    }

    #[test]
    fn selecting_a_cached_tab_reopens_all_urls_in_their_original_profiles() {
        let mut catalog = browser_sessions::Catalog::default();
        let profile = catalog.create("Recherche test").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            pages: vec![
                PageInfo {
                    id: 41,
                    title: "Page personnelle".into(),
                    url: "https://example.org/first".into(),
                    session_id: "default".into(),
                    target_id: None,
                    discarded: false,
                    detached: false,
                    favicon_key: None,
                },
                PageInfo {
                    id: 42,
                    title: "Recherche".into(),
                    url: "https://example.org/second".into(),
                    session_id: profile.id.clone(),
                    target_id: None,
                    discarded: false,
                    detached: false,
                    favicon_key: None,
                },
            ],
            active_page_id: Some(42),
            saved_tabs_known: true,
            ..FlowBrowser::default()
        };
        browser.activate_page(42).unwrap();
        assert!(browser.pending_open);
        assert_eq!(browser.startup_pages.len(), 2);
        assert_eq!(browser.startup_active_index, 1);
        assert_eq!(browser.startup_pages[1].state.session_id, profile.id);
        assert_eq!(browser.requested_url, "https://example.org/second");
        assert!(browser.session.is_none());
        assert_eq!(browser.lifecycle_diagnostics()["state"], "open_requested");
    }

    #[test]
    fn a_new_tab_during_recovery_preserves_existing_pages_and_selected_profile() {
        let mut catalog = browser_sessions::Catalog::default();
        let profile = catalog.create("Recherche test").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            pages: vec![PageInfo {
                id: 73,
                title: "Recherche".into(),
                url: "https://example.org/kept".into(),
                session_id: profile.id.clone(),
                target_id: None,
                discarded: false,
                detached: false,
                favicon_key: None,
            }],
            active_page_id: Some(73),
            saved_tabs_known: true,
            ..FlowBrowser::default()
        };
        browser.new_page().unwrap();
        assert_eq!(browser.startup_pages.len(), 2);
        assert_eq!(browser.startup_pages[0].state.url, "https://example.org/kept");
        assert_eq!(browser.startup_pages[1].state.session_id, profile.id);
        assert_eq!(browser.startup_active_index, 1);
    }

    #[test]
    fn detach_browser_session_rejects_unknown_session_and_schedules_empty_known_session() {
        let mut catalog = browser_sessions::Catalog::default();
        let profile = catalog.create("Chaîne B").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            saved_tabs_known: true,
            ..FlowBrowser::default()
        };

        assert!(browser.detach_browser_session("unknown-session").is_err());
        let detached_now = browser.detach_browser_session(&profile.id).unwrap();
        assert!(!detached_now);
        assert_eq!(
            browser.pending_activate_session_id.as_deref(),
            Some(profile.id.as_str())
        );
    }

    #[test]
    fn sleep_other_sessions_is_noop_when_principal_view_or_stopped() {
        let mut browser = FlowBrowser::default();
        assert!(browser.sleep_other_sessions_if_needed(true).is_ok());
        assert!(browser.sleep_other_sessions_if_needed(false).is_ok());
        assert!(is_extension_management_url(
            "https://chromewebstore.google.com/detail/bitwarden/nngceckbapebfimnlniiiahkandclblb"
        ));
        assert!(is_extension_management_url("chrome://extensions/"));
        assert!(!is_extension_management_url("https://www.youtube.com/"));
    }

    #[test]
    fn retry_presentation_recovers_closing_state_and_preserves_open_tabs() {
        let mut browser = FlowBrowser {
            pages: vec![
                PageInfo {
                    id: 1,
                    title: "Google".into(),
                    url: "https://www.google.com/".into(),
                    session_id: "default".into(),
                    target_id: None,
                    discarded: false,
                    detached: false,
                    favicon_key: None,
                },
                PageInfo {
                    id: 2,
                    title: "Web Store".into(),
                    url: "https://chromewebstore.google.com/".into(),
                    session_id: "default".into(),
                    target_id: None,
                    discarded: false,
                    detached: false,
                    favicon_key: None,
                },
            ],
            active_page_id: Some(2),
            closing_started: Some(std::time::Instant::now()),
            closing_error: Some("Index de restauration CEF dupliqué".into()),
            error_feedback: Some("Index de restauration CEF dupliqué".into()),
            ..FlowBrowser::default()
        };
        browser.retry_presentation_for_user().unwrap();
        assert!(browser.closing_started.is_none());
        assert!(browser.closing_error.is_none());
        assert!(browser.error_feedback.is_none());
        assert!(browser.pending_open);
        assert_eq!(browser.startup_pages.len(), 2);
        assert_eq!(browser.startup_active_index, 1);
        assert_eq!(browser.requested_url, "https://chromewebstore.google.com/");
    }

    #[test]
    fn plan_extensions_restart_selects_target_session_or_creates_home_tab() {
        let session_a = "11111111-2222-4333-8444-55555555550a";
        let session_empty = "11111111-2222-4333-8444-55555555550e";
        let mut browser = FlowBrowser {
            pages: vec![
                PageInfo {
                    id: 10,
                    title: "Store".into(),
                    url: "https://chromewebstore.google.com/".into(),
                    session_id: session_a.into(),
                    target_id: None,
                    discarded: false,
                    detached: false,
                    favicon_key: None,
                },
                PageInfo {
                    id: 20,
                    title: "YouTube".into(),
                    url: "https://www.youtube.com/".into(),
                    session_id: "default".into(),
                    target_id: None,
                    discarded: false,
                    detached: false,
                    favicon_key: None,
                },
            ],
            active_page_id: Some(10),
            ..FlowBrowser::default()
        };

        // Session cible avec un onglet existant -> réutilise tous les onglets et active celui de la cible.
        let (pages_existing, idx_existing) =
            browser.plan_extensions_restart_pages("default", None, None);
        assert_eq!(pages_existing.len(), 2);
        assert_eq!(idx_existing, 1);
        assert_eq!(pages_existing[idx_existing].state.session_id, "default");
        assert_eq!(pages_existing[idx_existing].state.url, "https://www.youtube.com/");
        assert_eq!(pages_existing[idx_existing].state.title, "YouTube");
        assert!(!pages_existing[0].load);

        // Session cible sans onglet -> préserve les onglets existants et ajoute un onglet d’accueil cible.
        let (pages_new, idx_new) = browser.plan_extensions_restart_pages(session_empty, None, None);
        assert_eq!(pages_new.len(), 3);
        assert_eq!(idx_new, 2);
        assert_eq!(pages_new[idx_new].state.session_id, session_empty);
        assert!(pages_new[idx_new].load);

        // Ouverture d’une URL précise dans la session cible -> préserve tous les onglets et active la nouvelle URL.
        let (pages_url, idx_url) = browser.plan_extensions_restart_pages(
            "default",
            None,
            Some("https://studio.youtube.com/"),
        );
        assert_eq!(pages_url.len(), 3);
        assert_eq!(idx_url, 2);
        assert_eq!(pages_url[idx_url].state.session_id, "default");
        assert_eq!(pages_url[idx_url].state.url, "https://studio.youtube.com/");
        assert!(pages_url[idx_url].load);

        // Détection pending_restart selon catalogue vs loaded_extension_ids.
        assert!(!browser.extensions_pending_restart());
        browser.extensions_catalog_loaded = true;
        browser.extensions_catalog.items.push(
            crate::sites::browser_extensions::ExtensionRecord {
                id: "nngceckbapebfimnlniiiahkandclblb".into(),
                name: "Bitwarden".into(),
                version: "2026.11.2_0".into(),
                source: crate::sites::browser_extensions::ExtensionSource::WebStore,
                enabled: true,
                relative_dir: "store/nngceckbapebfimnlniiiahkandclblb/2026.11.2_0".into(),
                discovered_from_session: Some("session-a".into()),
                installed_at_ms: 1,
            },
        );
        assert!(browser.extensions_pending_restart());
        browser
            .loaded_extension_ids
            .insert("nngceckbapebfimnlniiiahkandclblb".into());
        assert!(!browser.extensions_pending_restart());
    }

    #[test]
    fn plan_extensions_restart_caps_at_max_pages_and_filters_deleted_sessions() {
        let mut catalog = browser_sessions::Catalog::default();
        let kept_session = catalog.create("Active").unwrap();
        let deleted_session_id = "11111111-2222-4333-8444-555555555599";

        let mut pages: Vec<PageInfo> = (0..MAX_PAGES)
            .map(|idx| PageInfo {
                id: idx as i32 + 1,
                title: format!("Tab {idx}"),
                url: format!("https://example.org/{idx}"),
                session_id: "default".into(),
                target_id: None,
                discarded: idx > 0,
                detached: false,
                favicon_key: None,
            })
            .collect();
        pages[1].session_id = deleted_session_id.into();

        let browser = FlowBrowser {
            session_catalog: Some(catalog),
            pages,
            active_page_id: Some(1),
            ..FlowBrowser::default()
        };

        // 32 pages dont 1 supprimée du catalogue -> 31 retenues + 1 nouvelle = 32 (jamais 33).
        let (planned, active_idx) = browser.plan_extensions_restart_pages(
            &kept_session.id,
            None,
            Some("https://example.org/opened"),
        );
        assert_eq!(planned.len(), MAX_PAGES);
        assert_eq!(active_idx, MAX_PAGES - 1);
        assert_eq!(planned[active_idx].state.url, "https://example.org/opened");
        assert!(planned.iter().all(|p| p.state.session_id != deleted_session_id));

        // 32 pages toutes valides -> éviction d’un onglet non actif, jamais > MAX_PAGES.
        let all_valid_pages: Vec<PageInfo> = (0..MAX_PAGES)
            .map(|idx| PageInfo {
                id: idx as i32 + 1,
                title: format!("Valid {idx}"),
                url: format!("https://example.org/v/{idx}"),
                session_id: "default".into(),
                target_id: None,
                discarded: idx > 0,
                detached: false,
                favicon_key: None,
            })
            .collect();
        let browser_full = FlowBrowser {
            session_catalog: browser.session_catalog,
            pages: all_valid_pages,
            active_page_id: Some(1),
            ..FlowBrowser::default()
        };
        let (capped, capped_idx) =
            browser_full.plan_extensions_restart_pages(&kept_session.id, None, None);
        assert_eq!(capped.len(), MAX_PAGES);
        assert_eq!(capped_idx, MAX_PAGES - 1);
        assert_eq!(capped[capped_idx].state.session_id, kept_session.id);
        assert!(capped.iter().any(|p| p.state.url == "https://example.org/v/0"));
    }

    #[test]
    fn live_creation_or_upload_pages_defer_automatic_extension_restarts() {
        assert!(is_active_creation_or_upload_url(
            "https://studio.youtube.com/channel/UC123/videos"
        ));
        assert!(is_active_creation_or_upload_url("https://flow.google.com/project/abc"));
        assert!(is_active_creation_or_upload_url("https://flow.google/project/current"));
        assert!(is_active_creation_or_upload_url("https://labs.google/fx/tools/flow"));
        assert!(is_active_creation_or_upload_url(
            "https://labs.google/fx/fr/tools/flow/project/123"
        ));
        assert!(!is_active_creation_or_upload_url("https://labs.google/fx/tools/whisk"));
        assert!(!is_active_creation_or_upload_url("https://flow.google.example.com/project/abc"));
        assert!(is_active_creation_or_upload_url("https://www.tiktok.com/tiktokstudio/upload"));
        assert!(is_active_creation_or_upload_url(
            "https://www.tiktok.com/creator-center/upload"
        ));
        assert!(!is_active_creation_or_upload_url("https://www.youtube.com/watch?v=123"));
        assert!(!is_active_creation_or_upload_url("https://www.tiktok.com/@creator"));

        let mut browser = FlowBrowser {
            pages: vec![PageInfo {
                id: 1,
                title: "YouTube Studio".into(),
                url: "https://studio.youtube.com/channel/UC123/videos/upload".into(),
                session_id: "default".into(),
                target_id: None,
                discarded: false,
                detached: false,
                favicon_key: None,
            }],
            ..FlowBrowser::default()
        };
        assert!(browser.has_live_creation_or_upload_page());

        // Un onglet Studio en veille ne bloque plus le redémarrage d’extensions.
        browser.pages[0].discarded = true;
        assert!(!browser.has_live_creation_or_upload_page());
    }
}

#[cfg(test)]
mod idle_reaper_tests {
    use super::*;
    use crate::agent_runtime::contract::Command;

    #[test]
    fn a_background_probe_never_takes_over_a_manual_browser() {
        let mut workspace = crate::sites::Workspace::default();
        workspace.flow_browser.pending_open = true;
        let probe = Command::BrowserNavigateInSession {
            url: "https://www.tiktok.com/@chaine".into(),
            browser_session_id: "default".into(),
            background: true,
        };

        let error = workspace
            .execute_agent_browser_command(&crate::host_window::HostWakeup::noop(), &probe)
            .unwrap_err();

        assert!(error.starts_with("MANUAL_SESSION_ACTIVE"), "{error}");
        assert!(!workspace.flow_browser.controlled);
        assert!(workspace.flow_browser.pending_open);
        assert!(workspace.flow_browser.last_agent_activity_at.is_none());
    }

    /// Les commandes et la sonde lisent ces champs dans un autre processus : un nom différent
    /// ici et là-bas ne se voit ni à la compilation ni à l’écran.
    #[test]
    fn the_published_state_names_the_target_of_each_page_and_who_is_browsing() {
        let mut workspace = crate::sites::Workspace::default();
        let page = |id, session_id: &str, target_id: Option<&str>| crate::sites::flow_browser::PageInfo {
            id,
            title: "Connexion".into(),
            url: "https://www.tiktok.com/login".into(),
            session_id: session_id.into(),
            target_id: target_id.map(str::to_owned),
            discarded: false,
            detached: false,
            favicon_key: None,
        };
        workspace.flow_browser.pages =
            vec![page(1, "labo", Some("T1")), page(2, "autre", Some("T2")), page(3, "labo", None)];
        workspace.flow_browser.active_page_id = Some(1);
        workspace.flow_browser.pending_open = true;
        let state = serde_json::json!({ "browser": workspace.browser_snapshot() });

        let targets = ["T1", "T2", "T3"].map(|id| serde_json::json!({ "id": id })).to_vec();
        let mine = crate::browser_agent_cli::targets_in_session(targets, "labo", &state);
        assert_eq!(mine, [serde_json::json!({ "id": "T1" })]);

        let activity =
            crate::channel_analytics::probes::BrowserActivity::from_snapshot(&state["browser"])
                .expect("complete state");
        assert!(activity.manual_session_active);
        assert_eq!(activity.human_verification_gate.as_deref(), Some("tiktok_login"));
    }

    #[test]
    fn flow_browser_idle_reaper_flags_reflect_running_controlled_and_background_state() {
        let mut browser = FlowBrowser::default();
        assert!(!browser.is_process_running());
        assert!(!browser.is_busy_for_idle_reaper());

        browser.controlled = true;
        assert!(!browser.is_busy_for_idle_reaper());
        assert_eq!(
            browser.idle_timeout_override(),
            Some(std::time::Duration::from_secs(300))
        );
        browser.mark_agent_activity();
        assert!(browser.is_busy_for_idle_reaper());
        browser.last_agent_activity_at = None;
        browser.controlled = false;
        assert_eq!(browser.idle_timeout_override(), None);

        browser.background_requested = true;
        assert!(browser.is_busy_for_idle_reaper());

        assert!(!browser.sleep_idle_session());
        assert!(browser.closing_started.is_none());
    }
}
