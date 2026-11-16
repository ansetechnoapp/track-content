//! Agent commands use the same native browser lifecycle as the address controls.
use super::Workspace;
use serde_json::{Value, json};

pub(super) fn open_provider_live(provider: &super::Provider) -> Result<Option<Value>, String> {
    use crate::agent_runtime::{
        contract::{Command, Request},
        store::Store,
    };
    let mut store = Store::open()?;
    let status = store.status()?;
    let sessions = status["sessions"]
        .as_array()
        .ok_or("Inventaire de sessions Desktop invalide.")?;
    if sessions.is_empty() {
        return Ok(None);
    }
    if sessions.len() != 1 {
        return Err(
            "Plusieurs fenêtres Desktop : utiliser desktop command avec un session_id explicite."
                .into(),
        );
    }
    let request = Request {
        schema_version: 1,
        request_id: format!("open-{}", uuid::Uuid::new_v4()),
        session_id: sessions[0]["session_id"]
            .as_str()
            .ok_or("Session sans identifiant.")?
            .to_owned(),
        agent_id: "sites-cli".into(),
        expected_project_id: None,
        timeout_ms: 15_000,
        command: Command::BrowserNavigate {
            url: provider.url.into(),
        },
    };
    let receipt = store.enqueue(&request)?;
    Ok(Some(
        json!({"schema_version":1,"provider":provider.id,"status":"queued_for_desktop","request_id":request.request_id,"session_id":request.session_id,"receipt":receipt}),
    ))
}

impl Workspace {
    #[cfg(windows)]
    pub fn agent_browser_session_catalog(&self) -> Value {
        json!({
            "active_session_id": self.flow_browser.active_session_id(),
            "sessions": self.flow_browser.sessions().iter().map(|session| json!({"id":session.id,"name":session.name})).collect::<Vec<_>>(),
            "runtime": self.flow_browser.lifecycle_diagnostics(),
            "startup_request": {
                "address_edited": self.address_edited,
                "open_requested": self.open_requested,
                "pending_navigation": self.pending_navigation.is_some(),
                "restore_snapshot_requested": self.restore_snapshot_requested,
                "restore_tabs_enabled": self.flow_browser.restore_tabs_enabled(),
                "flow_mode": self.flow_mode
            }
        })
    }

    #[cfg(not(windows))]
    pub fn agent_browser_session_catalog(&self) -> Value {
        json!({"active_session_id":null,"sessions":[]})
    }

    #[cfg(windows)]
    pub fn agent_browser_navigate(&mut self, url: &str) -> Result<(), String> {
        let url = super::normalize_navigation_url(url)?.to_string();
        if self.flow_browser.navigation_locked() {
            return Err(
                "Le navigateur termine un import ou une transition; réessayer après son résultat."
                    .into(),
            );
        }
        self.flow_browser.switch_mode(true)?;
        self.flow_mode = true;
        self.address = url.clone();
        self.address_edited = false;
        self.pending_navigation = Some(url);
        self.open_requested = true;
        Ok(())
    }

    #[cfg(windows)]
    pub fn agent_browser_navigate_in_session(
        &mut self,
        url: &str,
        browser_session_id: &str,
    ) -> Result<(), String> {
        let url = super::normalize_navigation_url(url)?.to_string();
        if self.flow_browser.navigation_locked() {
            return Err(
                "Le navigateur termine un import ou une transition; réessayer après son résultat."
                    .into(),
            );
        }
        self.flow_browser.switch_mode(true)?;
        self.flow_mode = true;
        self.flow_browser
            .open_page_in_session(&url, browser_session_id)?;
        self.address = url;
        self.address_edited = false;
        self.pending_navigation = None;
        self.open_requested = false;
        Ok(())
    }

    #[cfg(windows)]
    pub fn agent_browser_mode(&mut self, controlled: bool) -> Result<(), String> {
        if self.flow_browser.navigation_locked() {
            return Err("Le navigateur termine un import ou une transition.".into());
        }
        let request_initial_home = self.should_request_initial_browser_home();
        self.flow_browser.switch_mode(controlled)?;
        self.flow_mode = true;
        if request_initial_home {
            if !self.open_requested && self.flow_browser.pending_open_url().is_none() {
                self.flow_browser.request_background_start();
            }
            self.request_browser_home_if_missing();
        }
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn agent_browser_navigate(&mut self, _url: &str) -> Result<(), String> {
        Err("Navigateur intégré Windows requis.".into())
    }
    #[cfg(not(windows))]
    pub fn agent_browser_navigate_in_session(
        &mut self,
        _url: &str,
        _browser_session_id: &str,
    ) -> Result<(), String> {
        Err("Navigateur intégré Windows requis.".into())
    }
    #[cfg(not(windows))]
    pub fn agent_browser_mode(&mut self, _controlled: bool) -> Result<(), String> {
        Err("Navigateur intégré Windows requis.".into())
    }
}
