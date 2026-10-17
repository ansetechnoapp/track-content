//! Workspace activity controls lifetime; overlays only mask the native viewport.
use super::FlowBrowser;
use serde_json::{Value, json};

#[derive(Clone, Copy, Default)]
pub(super) struct Presentation {
    pub workspace_active: bool,
    pub viewport_visible: bool,
}

impl Presentation {
    pub fn new(workspace_active: bool, viewport_visible: bool) -> Self {
        Self {
            workspace_active,
            viewport_visible: workspace_active && viewport_visible,
        }
    }
}

impl FlowBrowser {
    pub(in crate::sites) fn lifecycle_diagnostics(&self) -> Value {
        let session = self.session.as_ref();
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
            "workspace_active": self.presentation.workspace_active,
            "viewport_visible": self.presentation.viewport_visible,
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
            "pages": self.pages.iter().map(|p| json!({"page_id":p.id,"session_id":p.session_id,"title":p.title})).collect::<Vec<_>>(),
            "status": self.status,
            "error": self.error_feedback,
            "closing_error": self.closing_error,
            "retry_available": self.can_retry_open(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FlowBrowser, PageInfo, SessionStartTask, browser_sessions};
    use super::Presentation;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };

    #[test]
    fn an_overlay_keeps_the_pending_browser_start_current() {
        let mut browser = FlowBrowser::default();
        browser.session_generation = 7;
        let (_sender, receiver) = mpsc::sync_channel(1);
        let canceled = Arc::new(AtomicBool::new(false));
        browser.startup_task = Some(SessionStartTask {
            generation: 7,
            cancel: Arc::clone(&canceled),
            receiver,
        });
        let presentation = Presentation::new(true, false);
        browser
            .poll_session_start(
                presentation.workspace_active,
                &eframe::egui::Context::default(),
            )
            .unwrap();
        assert_eq!(browser.session_generation, 7);
        assert!(!canceled.load(Ordering::Acquire));
        assert!(browser.startup_task.is_some());

        // Leaving the workspace still invalidates its pending start.
        let presentation = Presentation::new(false, false);
        browser
            .poll_session_start(
                presentation.workspace_active,
                &eframe::egui::Context::default(),
            )
            .unwrap();
        assert_eq!(browser.session_generation, 8);
        assert!(canceled.load(Ordering::Acquire));
    }

    #[test]
    fn an_inactive_workspace_cannot_expose_its_native_child() {
        assert!(!Presentation::new(false, true).viewport_visible);
        assert!(Presentation::new(true, true).viewport_visible);
        assert!(!Presentation::new(true, false).viewport_visible);
    }

    #[test]
    fn selecting_a_cached_tab_reopens_all_urls_in_their_original_profiles() {
        let mut browser = FlowBrowser::default();
        let mut catalog = browser_sessions::Catalog::default();
        let profile = catalog.create("Recherche test").unwrap();
        browser.session_catalog = Some(catalog);
        browser.pages = vec![
            PageInfo {
                id: 41,
                title: "Page personnelle".into(),
                url: "https://example.org/first".into(),
                session_id: "default".into(),
            },
            PageInfo {
                id: 42,
                title: "Recherche".into(),
                url: "https://example.org/second".into(),
                session_id: profile.id.clone(),
            },
        ];
        browser.active_page_id = Some(42);
        browser.activate_page(42).unwrap();
        assert!(browser.pending_open);
        assert_eq!(browser.startup_pages.len(), 2);
        assert_eq!(browser.startup_active_index, 1);
        assert_eq!(browser.startup_pages[1].session_id, profile.id);
        assert_eq!(browser.requested_url, "https://example.org/second");
        assert!(browser.session.is_none());
        assert_eq!(browser.lifecycle_diagnostics()["state"], "open_requested");
    }

    #[test]
    fn a_new_tab_during_recovery_preserves_existing_pages_and_selected_profile() {
        let mut browser = FlowBrowser::default();
        let mut catalog = browser_sessions::Catalog::default();
        let profile = catalog.create("Recherche test").unwrap();
        browser.session_catalog = Some(catalog);
        browser.pages = vec![PageInfo {
            id: 73,
            title: "Recherche".into(),
            url: "https://example.org/kept".into(),
            session_id: profile.id.clone(),
        }];
        browser.active_page_id = Some(73);
        browser.new_page().unwrap();
        assert_eq!(browser.startup_pages.len(), 2);
        assert_eq!(browser.startup_pages[0].url, "https://example.org/kept");
        assert_eq!(browser.startup_pages[1].session_id, profile.id);
        assert_eq!(browser.startup_active_index, 1);
    }
}
