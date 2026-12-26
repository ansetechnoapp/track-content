//! Reopen visible tabs after the CEF session has gone away.
use super::super::browser_sessions::DEFAULT_SESSION_ID;
use super::{BROWSER_HOME_URL, FlowBrowser, PageId, PageState, Snapshot, SnapshotIoRequest};

impl FlowBrowser {
    fn cached_page_states(&self) -> Vec<PageState> {
        // Keep pages queued by an earlier recovery action while its canceled
        // start is still releasing the profile. No CEF IDs enter this plan.
        if self.pending_open && !self.startup_pages.is_empty() {
            return self.startup_pages.clone();
        }
        self.pages
            .iter()
            .map(|page| PageState {
                url: super::saved_page_url(&page.url).unwrap_or_else(|| page.url.clone()),
                session_id: page.session_id.clone(),
            })
            .collect()
    }

    /// Append a requested page without discarding tabs in the other profiles.
    pub(super) fn reopen_cached_page_in_session(
        &mut self,
        url: &str,
        session_id: &str,
    ) -> Result<(), String> {
        let url = super::saved_page_url(url)
            .ok_or("L’adresse doit être un site HTTP ou HTTPS valide.")?;
        let mut pages = self.cached_page_states();
        pages.push(PageState {
            url,
            session_id: session_id.to_owned(),
        });
        let active_index = pages.len() - 1;
        self.queue_page_recovery(pages, active_index)
    }

    /// A cached CEF page ID is only a selection key, never sent to a new process.
    /// `None` appends a home tab in the currently selected profile.
    pub(super) fn reopen_cached_pages(&mut self, selected: Option<PageId>) -> Result<(), String> {
        let Some(id) = selected else {
            let session_id = self
                .active_session_id()
                .unwrap_or(DEFAULT_SESSION_ID)
                .to_owned();
            return self.reopen_cached_page_in_session(BROWSER_HOME_URL, &session_id);
        };
        let active_index = self
            .pages
            .iter()
            .position(|page| page.id == id)
            .ok_or("Cet onglet n’est plus disponible dans le Navigateur.")?;
        self.queue_page_recovery(self.cached_page_states(), active_index)
    }

    fn queue_page_recovery(
        &mut self,
        pages: Vec<PageState>,
        active_index: usize,
    ) -> Result<(), String> {
        let snapshot = Snapshot::new(pages, active_index)?;
        let catalog = self
            .session_catalog
            .as_ref()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        if snapshot
            .pages
            .iter()
            .any(|page| !catalog.contains(&page.session_id))
        {
            return Err(
                "Session d’un onglet inconnue; le profil ne sera pas remplacé par défaut.".into(),
            );
        }

        // Cancel any older start/load without dropping its supervisor or profile
        // lock. The lifecycle waits for its confirmed exit before starting again.
        self.advance_session_generation();
        self.startup_retry_used = false;
        self.restore_on_next_open = false;
        self.snapshot_restore_generation = None;
        if matches!(
            self.pending_snapshot_io,
            Some(SnapshotIoRequest::Load { .. })
        ) {
            self.pending_snapshot_io = None;
        }
        self.requested_url = snapshot.pages[snapshot.active_index].url.clone();
        self.startup_pages = snapshot.pages;
        self.startup_active_index = snapshot.active_index;
        self.pending_open = true;
        self.closing_error = None;
        self.set_status("Réouverture des onglets du Navigateur…");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FlowBrowser, PageInfo, browser_sessions};
    use super::BROWSER_HOME_URL;

    fn cached_page(id: i32, url: &str, session_id: &str) -> PageInfo {
        PageInfo {
            id,
            title: "Page conservée".into(),
            url: url.into(),
            session_id: session_id.into(),
            target_id: None,
            discarded: false,
            detached: false,
            favicon_key: None,
        }
    }

    #[test]
    fn switching_to_an_empty_profile_after_exit_keeps_other_profiles_tabs() {
        let mut catalog = browser_sessions::Catalog::default();
        let research = catalog.create("Recherche").unwrap();
        let empty = catalog.create("Nouveau compte").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            pages: vec![
                cached_page(41, "https://example.org/personal", "default"),
                cached_page(42, "https://example.org/research", &research.id),
            ],
            active_page_id: Some(42),
            ..FlowBrowser::default()
        };

        browser.switch_browser_session(&empty.id).unwrap();

        assert_eq!(browser.startup_pages.len(), 3);
        assert_eq!(browser.startup_pages[0].url, "https://example.org/personal");
        assert_eq!(browser.startup_pages[0].session_id, "default");
        assert_eq!(browser.startup_pages[1].url, "https://example.org/research");
        assert_eq!(browser.startup_pages[1].session_id, research.id);
        assert_eq!(browser.startup_pages[2].url, BROWSER_HOME_URL);
        assert_eq!(browser.startup_pages[2].session_id, empty.id);
        assert_eq!(browser.startup_active_index, 2);
        assert!(browser.pending_open);
    }

    #[test]
    fn opening_in_a_profile_during_recovery_keeps_cached_and_queued_tabs() {
        let mut catalog = browser_sessions::Catalog::default();
        let research = catalog.create("Recherche").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            pages: vec![cached_page(41, "https://example.org/kept", "default")],
            active_page_id: Some(41),
            ..FlowBrowser::default()
        };
        browser
            .open_page_in_session("https://example.org/first", &research.id)
            .unwrap();

        browser
            .open_page_in_session("https://example.org/second", "default")
            .unwrap();

        assert_eq!(browser.startup_pages.len(), 3);
        assert_eq!(browser.startup_pages[0].url, "https://example.org/kept");
        assert_eq!(browser.startup_pages[1].url, "https://example.org/first");
        assert_eq!(browser.startup_pages[1].session_id, research.id);
        assert_eq!(browser.startup_pages[2].url, "https://example.org/second");
        assert_eq!(browser.startup_pages[2].session_id, "default");
        assert_eq!(browser.startup_active_index, 2);
        assert_eq!(browser.requested_url, "https://example.org/second");
    }

    #[test]
    fn a_missing_cached_profile_refuses_recovery_without_replacing_it() {
        let missing_profile = "731f4165-c4b5-488e-9d15-3fda5023c183";
        let mut browser = FlowBrowser {
            session_catalog: Some(browser_sessions::Catalog::default()),
            pages: vec![cached_page(41, "https://example.org/kept", missing_profile)],
            active_page_id: Some(41),
            ..FlowBrowser::default()
        };
        let generation = browser.session_generation;

        assert!(
            browser
                .open_page_in_session("https://example.org/new", "default")
                .is_err()
        );

        assert_eq!(browser.session_generation, generation);
        assert!(browser.startup_pages.is_empty());
        assert!(!browser.pending_open);
        assert_eq!(browser.pages[0].session_id, missing_profile);
        assert_eq!(browser.active_page_id, Some(41));
    }
}
