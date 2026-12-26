//! Reopen visible tabs after the CEF session has gone away.
use super::super::browser_sessions::DEFAULT_SESSION_ID;
use super::super::browser_tabs::MAX_PAGES;
use super::{BROWSER_HOME_URL, FlowBrowser, PageId, PageState, Snapshot, SnapshotIoRequest};

/// Refus passager : la même demande passera quand l’action en cours sera finie.
pub(in crate::sites) const TABS_BUSY: &str =
    "Termine l’action en cours avant d’ouvrir une page dans une autre session.";

impl FlowBrowser {
    /// `background` : la page se charge sans remplacer l’onglet affiché.
    pub fn open_page_in_session(
        &mut self,
        url: &str,
        session_id: &str,
        background: bool,
    ) -> Result<(), String> {
        // Le moteur se ferme pour redémarrer : la page rejoint les onglets à rouvrir.
        let restarting = self.closing_started.is_some() && self.pending_open;
        if !restarting && self.tab_actions_locked() {
            return Err(TABS_BUSY.into());
        }
        if !self
            .session_catalog
            .as_ref()
            .is_some_and(|catalog| catalog.contains(session_id))
        {
            return Err("Session navigateur inconnue; aucune page n’a été ouverte.".into());
        }
        if !restarting && let Some(session) = self.session.as_mut() {
            return session
                .component
                .open_url_in_session(url, session_id, background);
        }
        self.queue_page_in_session(url, session_id, background)
    }

    /// Numéros des onglets que le moteur garde ; aucun s’il redémarre, car il les renumérote.
    pub(in crate::sites) fn kept_page_ids(&self) -> Vec<PageId> {
        if self.session.is_none() || self.closing_started.is_some() {
            return Vec::new();
        }
        self.pages.iter().map(|page| page.id).collect()
    }

    /// Les onglets enregistrés sont relus, ou absents : les pages demandées les suivent.
    pub(super) fn append_waiting_pages(&mut self, restored: bool) {
        let waiting = std::mem::take(&mut self.waiting_pages);
        if waiting.is_empty() {
            return;
        }
        if !restored {
            // Page d’accueil provisoire, inutile dès qu’une vraie page est demandée.
            self.startup_pages.retain(|page| page.url != BROWSER_HOME_URL);
            self.startup_active_index = 0;
        }
        for (page, shown) in waiting {
            if self.startup_pages.len() >= MAX_PAGES {
                self.set_error_feedback("Le navigateur est limité à 32 pages ouvertes.");
                break;
            }
            if shown {
                self.startup_active_index = self.startup_pages.len();
            }
            self.startup_pages.push(page);
        }
        if let Some(page) = self.startup_pages.get(self.startup_active_index) {
            self.requested_url = page.url.clone();
        }
    }

    /// Ce programme n’a pas encore lu les onglets enregistrés : ouvrir une page sans eux
    /// les effacerait à la sauvegarde suivante.
    fn saved_tabs_unread(&self) -> bool {
        self.restore_tabs_enabled && self.restore_on_next_open && !self.saved_tabs_known
    }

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
        self.queue_page_in_session(url, session_id, false)
    }

    /// En arrière-plan, l’onglet affiché avant l’arrêt du moteur le reste.
    fn queue_page_in_session(
        &mut self,
        url: &str,
        session_id: &str,
        background: bool,
    ) -> Result<(), String> {
        let page = PageState {
            url: super::saved_page_url(url)
                .ok_or("L’adresse doit être un site HTTP ou HTTPS valide.")?,
            session_id: session_id.to_owned(),
        };
        if self.snapshot_restore_generation.is_some() {
            self.waiting_pages.push((page, !background));
            return Ok(());
        }
        let mut pages = self.cached_page_states();
        let displayed = if background {
            self.displayed_cached_index()
        } else {
            Some(pages.len())
        };
        pages.push(page);
        self.queue_page_recovery(pages, displayed)
    }

    /// Position de l’onglet affiché dans `cached_page_states`.
    fn displayed_cached_index(&self) -> Option<usize> {
        if self.pending_open && !self.startup_pages.is_empty() {
            return Some(self.startup_active_index);
        }
        self.pages
            .iter()
            .position(|page| Some(page.id) == self.active_page_id)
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
        self.queue_page_recovery(self.cached_page_states(), Some(active_index))
    }

    /// `displayed` absent : aucune de ces pages ne passe devant un onglet enregistré.
    fn queue_page_recovery(
        &mut self,
        pages: Vec<PageState>,
        displayed: Option<usize>,
    ) -> Result<(), String> {
        let active_index = displayed.unwrap_or(pages.len().saturating_sub(1));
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

        if self.saved_tabs_unread() {
            self.queue_snapshot_restore(BROWSER_HOME_URL);
            // Sans adresse, entrer dans le Navigateur n’ajoute aucune navigation.
            self.requested_url.clear();
            self.closing_error = None;
            self.waiting_pages = snapshot
                .pages
                .into_iter()
                .enumerate()
                .map(|(index, page)| (page, displayed == Some(index)))
                .collect();
            self.set_status("Réouverture des onglets du Navigateur…");
            return Ok(());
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
        self.waiting_pages.clear();
        self.pending_open = true;
        self.closing_error = None;
        self.set_status("Réouverture des onglets du Navigateur…");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FlowBrowser, PageInfo, SnapshotIoResult, browser_sessions};
    use super::{BROWSER_HOME_URL, PageState, Snapshot, SnapshotIoRequest, TABS_BUSY};
    use std::time::Instant;

    /// Navigateur déjà ouvert une fois : ses onglets enregistrés ont été lus.
    fn opened_before() -> FlowBrowser {
        FlowBrowser {
            saved_tabs_known: true,
            ..FlowBrowser::default()
        }
    }

    fn tab(url: &str, session_id: &str) -> PageState {
        PageState {
            url: url.into(),
            session_id: session_id.into(),
        }
    }

    fn finish_reading(browser: &mut FlowBrowser, saved: Option<Snapshot>) {
        let generation = browser.snapshot_restore_generation.expect("lecture demandée");
        browser.apply_snapshot_io_result(SnapshotIoResult {
            request: SnapshotIoRequest::Load { generation },
            result: Ok(saved),
        });
    }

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
            ..opened_before()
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
            ..opened_before()
        };
        browser
            .open_page_in_session("https://example.org/first", &research.id, false)
            .unwrap();

        browser
            .open_page_in_session("https://example.org/second", "default", false)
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
    fn a_background_page_never_replaces_the_displayed_tab_after_a_recovery() {
        let mut catalog = browser_sessions::Catalog::default();
        let tiktok = catalog.create("TikTok").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            pages: vec![
                cached_page(41, "https://example.org/kept", "default"),
                cached_page(42, "https://example.org/other", "default"),
            ],
            active_page_id: Some(41),
            ..opened_before()
        };

        browser
            .open_page_in_session("https://example.org/probe", &tiktok.id, true)
            .unwrap();
        assert_eq!(browser.startup_pages.len(), 3);
        assert_eq!(browser.startup_pages[2].session_id, tiktok.id);
        assert_eq!(browser.startup_active_index, 0);

        // Une seconde sonde pendant le démarrage garde le même onglet affiché.
        browser
            .open_page_in_session("https://example.org/second-probe", &tiktok.id, true)
            .unwrap();
        assert_eq!(browser.startup_pages.len(), 4);
        assert_eq!(browser.startup_active_index, 0);
    }

    #[test]
    fn a_page_asked_before_the_first_opening_joins_the_saved_tabs() {
        let mut catalog = browser_sessions::Catalog::default();
        let tiktok = catalog.create("TikTok").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            ..FlowBrowser::default()
        };
        browser
            .open_page_in_session("https://example.org/consent", &tiktok.id, false)
            .unwrap();
        browser
            .open_page_in_session("https://example.org/probe", &tiktok.id, true)
            .unwrap();
        assert!(browser.pending_open_url().is_none(), "rien à naviguer avant la lecture");

        let saved = vec![
            tab("https://example.org/one", "default"),
            tab("https://example.org/two", "default"),
        ];
        finish_reading(&mut browser, Some(Snapshot::new(saved.clone(), 1).unwrap()));

        assert_eq!(browser.startup_pages[..2], saved);
        assert_eq!(browser.startup_pages[2], tab("https://example.org/consent", &tiktok.id));
        assert_eq!(browser.startup_pages[3], tab("https://example.org/probe", &tiktok.id));
        assert_eq!(browser.startup_active_index, 2);
        assert_eq!(browser.requested_url, "https://example.org/consent");
        assert!(browser.waiting_pages.is_empty());

        // La suite du même démarrage garde ce plan au lieu de relire le fichier.
        browser
            .open_page_in_session("https://example.org/later", "default", true)
            .unwrap();
        assert_eq!(browser.startup_pages.len(), 5);
        assert_eq!(browser.startup_active_index, 2);
    }

    #[test]
    fn a_first_background_page_leaves_the_saved_tab_displayed() {
        let open = |saved: Option<Snapshot>| {
            let mut browser = FlowBrowser {
                session_catalog: Some(browser_sessions::Catalog::default()),
                ..FlowBrowser::default()
            };
            browser
                .open_page_in_session("https://example.org/probe", "default", true)
                .unwrap();
            finish_reading(&mut browser, saved);
            browser
        };
        let saved = vec![
            tab("https://example.org/one", "default"),
            tab("https://example.org/two", "default"),
        ];
        let restored = open(Some(Snapshot::new(saved, 1).unwrap()));
        assert_eq!(restored.startup_pages.len(), 3);
        assert_eq!(restored.startup_active_index, 1);
        assert_eq!(restored.requested_url, "https://example.org/two");

        let alone = open(None);
        assert_eq!(alone.startup_pages, [tab("https://example.org/probe", "default")]);
        assert_eq!(alone.startup_active_index, 0);
    }

    #[test]
    fn a_page_asked_while_the_engine_restarts_joins_its_tabs() {
        let mut browser = FlowBrowser {
            session_catalog: Some(browser_sessions::Catalog::default()),
            closing_started: Some(Instant::now()),
            pending_open: true,
            startup_pages: vec![
                tab("https://example.org/one", "default"),
                tab("https://example.org/two", "default"),
            ],
            ..opened_before()
        };
        browser
            .open_page_in_session("https://example.org/asked", "default", false)
            .unwrap();
        assert_eq!(browser.startup_pages.len(), 3);
        assert_eq!(browser.startup_active_index, 2);
        assert!(browser.kept_page_ids().is_empty());

        browser.pending_open = false;
        assert_eq!(
            browser.open_page_in_session("https://example.org/late", "default", false),
            Err(TABS_BUSY.to_owned()),
            "fermeture sans redémarrage"
        );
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
                .open_page_in_session("https://example.org/new", "default", false)
                .is_err()
        );

        assert_eq!(browser.session_generation, generation);
        assert!(browser.startup_pages.is_empty());
        assert!(!browser.pending_open);
        assert_eq!(browser.pages[0].session_id, missing_profile);
        assert_eq!(browser.active_page_id, Some(41));
    }
}
