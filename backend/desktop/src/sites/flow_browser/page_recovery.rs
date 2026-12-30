//! Reopen visible tabs after the CEF session has gone away.
use super::super::browser_sessions::DEFAULT_SESSION_ID;
use super::super::browser_tabs::{self, MAX_PAGE_URL_BYTES, MAX_PAGES};
use super::{BROWSER_HOME_URL, FlowBrowser, PageId, PageInfo, PageState, Snapshot, SnapshotIoRequest};
use std::collections::{HashMap, HashSet};

/// In-memory startup tab entry carrying whether CEF must eagerly load it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StartupPage {
    pub state: PageState,
    pub load: bool,
}

impl StartupPage {
    pub(super) fn lazy(state: PageState) -> Self {
        Self { state, load: false }
    }

    pub(super) fn eager(state: PageState) -> Self {
        Self { state, load: true }
    }
}

/// Shared constructor converting live pages into a sanitized `PageState` list
/// and active index, preserving titles and `last_in_session` while skipping
/// empty URLs (avoiding `saved_page_url("") -> chrome://bookmarks/`).
pub(super) fn build_page_states_from_live(
    pages: &[PageInfo],
    active_page_id: Option<PageId>,
    last_page_by_session: &HashMap<String, PageId>,
) -> (Vec<PageState>, usize) {
    let mut entries: Vec<(PageState, bool)> = Vec::new();
    let mut sessions_marked: HashSet<String> = HashSet::new();

    for page in pages {
        if page.url.trim().is_empty() {
            continue;
        }
        let Some(url) = super::saved_page_url(&page.url) else {
            continue;
        };
        if url.len() > MAX_PAGE_URL_BYTES
            || !super::super::browser_sessions::valid_session_id(&page.session_id)
        {
            continue;
        }
        let is_active = active_page_id == Some(page.id);
        let is_last = is_active
            || last_page_by_session
                .get(&page.session_id)
                .copied()
                .is_some_and(|id| id == page.id);
        entries.push((
            PageState {
                url,
                session_id: page.session_id.clone(),
                title: browser_tabs::sanitize_title(&page.title),
                last_in_session: is_last,
            },
            is_active,
        ));
    }

    if entries.len() > MAX_PAGES {
        if let Some(active_pos) = entries.iter().position(|(_, active)| *active)
            && active_pos >= MAX_PAGES
        {
            let active_entry = entries.remove(active_pos);
            entries.truncate(MAX_PAGES - 1);
            entries.push(active_entry);
        } else {
            entries.truncate(MAX_PAGES);
        }
    }

    // Ensure at most one `last_in_session` flag per session, prioritizing the active tab.
    for (state, is_active) in &entries {
        if *is_active {
            sessions_marked.insert(state.session_id.clone());
        }
    }
    let mut active_index = 0usize;
    let mut states = Vec::with_capacity(entries.len());
    for (idx, (mut state, is_active)) in entries.into_iter().enumerate() {
        if is_active {
            active_index = idx;
            state.last_in_session = true;
        } else if state.last_in_session && !sessions_marked.insert(state.session_id.clone()) {
            state.last_in_session = false;
        }
        states.push(state);
    }

    if !states.is_empty() && active_index >= states.len() {
        active_index = states.len() - 1;
    }
    (states, active_index)
}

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
            self.startup_pages
                .retain(|page| page.state.url != BROWSER_HOME_URL);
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
            self.requested_url = page.state.url.clone();
        }
    }

    /// Ce programme n’a pas encore lu les onglets enregistrés : ouvrir une page sans eux
    /// les effacerait à la sauvegarde suivante.
    fn saved_tabs_unread(&self) -> bool {
        self.restore_tabs_enabled && self.restore_on_next_open && !self.saved_tabs_known
    }

    fn cached_page_states(&self) -> Vec<StartupPage> {
        // Keep pages queued by an earlier recovery action while its canceled
        // start is still releasing the profile. No CEF IDs enter this plan.
        if self.pending_open && !self.startup_pages.is_empty() {
            return self.startup_pages.clone();
        }
        let (states, _) =
            build_page_states_from_live(&self.pages, self.active_page_id, &self.last_page_by_session);
        if states.is_empty() && !self.pages.is_empty() {
            return self
                .pages
                .iter()
                .map(|page| {
                    StartupPage::lazy(PageState {
                        url: super::saved_page_url(&page.url).unwrap_or_else(|| page.url.clone()),
                        session_id: page.session_id.clone(),
                        title: browser_tabs::sanitize_title(&page.title),
                        last_in_session: false,
                    })
                })
                .collect();
        }
        states.into_iter().map(StartupPage::lazy).collect()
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
        let page = StartupPage::eager(PageState::new(
            super::saved_page_url(url)
                .ok_or("L’adresse doit être un site HTTP ou HTTPS valide.")?,
            session_id,
        ));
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
        pages: Vec<StartupPage>,
        displayed: Option<usize>,
    ) -> Result<(), String> {
        let active_index = displayed.unwrap_or(pages.len().saturating_sub(1));
        let raw_states: Vec<PageState> = pages.iter().map(|page| page.state.clone()).collect();
        let snapshot = Snapshot::new(raw_states, active_index)?;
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

        let startup_pages: Vec<StartupPage> = snapshot
            .pages
            .into_iter()
            .zip(pages.iter().map(|p| p.load))
            .map(|(state, load)| StartupPage { state, load })
            .collect();

        if self.saved_tabs_unread() {
            self.queue_snapshot_restore(BROWSER_HOME_URL);
            // Sans adresse, entrer dans le Navigateur n’ajoute aucune navigation.
            self.requested_url.clear();
            self.closing_error = None;
            self.waiting_pages = startup_pages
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
        self.requested_url = startup_pages[active_index].state.url.clone();
        self.startup_pages = startup_pages;
        self.startup_active_index = active_index;
        self.waiting_pages.clear();
        self.pending_open = true;
        self.closing_error = None;
        self.set_status("Réouverture des onglets du Navigateur…");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FlowBrowser, PageInfo, SnapshotIoResult};
    use crate::sites::browser_sessions;
    use super::{
        BROWSER_HOME_URL, PageState, Snapshot, SnapshotIoRequest, StartupPage, TABS_BUSY,
        build_page_states_from_live,
    };
    use std::collections::HashMap;
    use std::time::Instant;

    /// Navigateur déjà ouvert une fois : ses onglets enregistrés ont été lus.
    fn opened_before() -> FlowBrowser {
        FlowBrowser {
            saved_tabs_known: true,
            ..FlowBrowser::default()
        }
    }

    fn tab(url: &str, session_id: &str) -> PageState {
        PageState::new(url, session_id)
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
        assert_eq!(browser.startup_pages[0].state.url, "https://example.org/personal");
        assert_eq!(browser.startup_pages[0].state.session_id, "default");
        assert_eq!(browser.startup_pages[1].state.url, "https://example.org/research");
        assert_eq!(browser.startup_pages[1].state.session_id, research.id);
        assert_eq!(browser.startup_pages[2].state.url, BROWSER_HOME_URL);
        assert_eq!(browser.startup_pages[2].state.session_id, empty.id);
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
        assert_eq!(browser.startup_pages[0].state.url, "https://example.org/kept");
        assert_eq!(browser.startup_pages[1].state.url, "https://example.org/first");
        assert_eq!(browser.startup_pages[1].state.session_id, research.id);
        assert_eq!(browser.startup_pages[2].state.url, "https://example.org/second");
        assert_eq!(browser.startup_pages[2].state.session_id, "default");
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
        assert_eq!(browser.startup_pages[2].state.session_id, tiktok.id);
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

        assert_eq!(
            browser.startup_pages[..2]
                .iter()
                .map(|p| p.state.clone())
                .collect::<Vec<_>>(),
            saved
        );
        assert_eq!(browser.startup_pages[2].state, tab("https://example.org/consent", &tiktok.id));
        assert!(browser.startup_pages[2].load);
        assert_eq!(browser.startup_pages[3].state, tab("https://example.org/probe", &tiktok.id));
        assert!(browser.startup_pages[3].load);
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
        assert_eq!(
            alone.startup_pages,
            [StartupPage::eager(tab("https://example.org/probe", "default"))]
        );
        assert_eq!(alone.startup_active_index, 0);
    }

    #[test]
    fn a_page_asked_while_the_engine_restarts_joins_its_tabs() {
        let mut browser = FlowBrowser {
            session_catalog: Some(browser_sessions::Catalog::default()),
            closing_started: Some(Instant::now()),
            pending_open: true,
            startup_pages: vec![
                StartupPage::lazy(tab("https://example.org/one", "default")),
                StartupPage::lazy(tab("https://example.org/two", "default")),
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
    fn background_agent_page_queued_during_startup_sets_load_true() {
        let mut catalog = browser_sessions::Catalog::default();
        let probe_session = catalog.create("Probe").unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(catalog),
            ..FlowBrowser::default()
        };
        browser
            .open_page_in_session("https://example.org/agent-probe", &probe_session.id, true)
            .unwrap();
        let saved = vec![
            tab("https://example.org/restored-0", "default"),
            tab("https://example.org/restored-1", "default"),
        ];
        finish_reading(&mut browser, Some(Snapshot::new(saved, 1).unwrap()));

        assert_eq!(browser.startup_pages.len(), 3);
        assert!(!browser.startup_pages[0].load);
        assert!(!browser.startup_pages[1].load);
        assert!(browser.startup_pages[2].load);
        assert_eq!(browser.startup_pages[2].state.session_id, probe_session.id);
    }

    #[test]
    fn build_page_states_skips_empty_url_and_preserves_titles_and_last_in_session() {
        let other = "e77b1d4e-e305-4cae-8ec4-0d76ba24aa11";
        let pages = vec![
            PageInfo {
                id: 1,
                title: "Blank".into(),
                url: "   ".into(),
                session_id: "default".into(),
                ..PageInfo::default()
            },
            PageInfo {
                id: 2,
                title: "Accueil".into(),
                url: "https://example.org/home".into(),
                session_id: "default".into(),
                ..PageInfo::default()
            },
            PageInfo {
                id: 3,
                title: "Travail".into(),
                url: "https://example.org/work".into(),
                session_id: other.into(),
                ..PageInfo::default()
            },
        ];
        let last = HashMap::from([(other.to_owned(), 3)]);
        let (states, active_idx) = build_page_states_from_live(&pages, Some(2), &last);
        assert_eq!(states.len(), 2);
        assert_eq!(active_idx, 0);
        assert_eq!(states[0].url, "https://example.org/home");
        assert_eq!(states[0].title, "Accueil");
        assert!(states[0].last_in_session);
        assert_eq!(states[1].url, "https://example.org/work");
        assert_eq!(states[1].title, "Travail");
        assert!(states[1].last_in_session);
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
