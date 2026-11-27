//! Agent commands use the same native browser lifecycle as the address controls.
use super::Workspace;
use crate::agent_runtime::contract::{BrowserControlOperation, BrowserNavDirection};
use eframe::egui;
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

    #[cfg(windows)]
    pub fn agent_browser_control(
        &mut self,
        ctx: &egui::Context,
        operation: &BrowserControlOperation,
    ) -> Result<(), String> {
        match operation {
            BrowserControlOperation::NewTab {} => {
                if self.flow_browser.navigation_locked() {
                    return Err(
                        "Le navigateur termine un import ou une transition; réessayer après son résultat."
                            .into(),
                    );
                }
                self.flow_browser.switch_mode(true)?;
                self.flow_mode = true;
                self.flow_browser.new_page()
            }
            BrowserControlOperation::ActivateTab { page_id } => {
                let page = self
                    .flow_browser
                    .pages()
                    .iter()
                    .find(|page| page.id.to_string() == *page_id)
                    .map(|page| page.id)
                    .ok_or_else(|| format!("Onglet inconnu : {page_id}."))?;
                self.flow_browser.activate_page(page)
            }
            BrowserControlOperation::CloseTab { page_id } => {
                let page = self
                    .flow_browser
                    .pages()
                    .iter()
                    .find(|page| page.id.to_string() == *page_id)
                    .map(|page| page.id)
                    .ok_or_else(|| format!("Onglet inconnu : {page_id}."))?;
                self.flow_browser.close_page(page)
            }
            BrowserControlOperation::Navigation { direction } => {
                if !self.flow_browser.navigation_ready() {
                    return Err("La navigation n’est pas encore prête dans cet onglet.".into());
                }
                let action = match direction {
                    BrowserNavDirection::Back => "back",
                    BrowserNavDirection::Forward => "forward",
                    BrowserNavDirection::Reload => "reload",
                };
                self.flow_browser.navigation(action)
            }
            BrowserControlOperation::FocusAddress {} => self.flow_browser.focus_native_address(),
            BrowserControlOperation::CreateSession { name } => {
                self.flow_browser
                    .create_browser_session(name, ctx)
                    .map(|_| ())
            }
            BrowserControlOperation::RenameSession { session_id, name } => {
                self.flow_browser.rename_browser_session(session_id, name, ctx)
            }
            BrowserControlOperation::SwitchSession { session_id } => {
                self.flow_browser.switch_browser_session(session_id)
            }
            BrowserControlOperation::EnsureBookmarkFolder { request_id } => self
                .flow_browser
                .ensure_site_content_folder(request_id.clone())
                .map(|_| ()),
        }
    }

    #[cfg(windows)]
    pub fn agent_browser_pages_state(&self) -> Value {
        json!({
            "controls_ready": !self.flow_browser.navigation_locked(),
            "navigation_ready": self.flow_browser.navigation_ready(),
            "active_page_id": self.flow_browser.active_page_id().map(|id| id.to_string()),
            "active_session_id": self.flow_browser.active_session_id(),
            "sessions": self.flow_browser.sessions().iter().map(|session| json!({
                "id": session.id,
                "name": session.name,
            })).collect::<Vec<_>>(),
            "pages": self.flow_browser.pages().iter().map(|page| json!({
                "page_id": page.id.to_string(),
                "url": page.url,
                "title": page.title,
                "session_id": page.session_id,
                "is_active": self.flow_browser.active_page_id() == Some(page.id),
            })).collect::<Vec<_>>(),
        })
    }

    #[cfg(not(windows))]
    pub fn agent_browser_control(
        &mut self,
        _ctx: &egui::Context,
        _operation: &BrowserControlOperation,
    ) -> Result<(), String> {
        Err("Navigateur intégré Windows requis.".into())
    }

    #[cfg(not(windows))]
    pub fn agent_browser_pages_state(&self) -> Value {
        json!({
            "controls_ready": false,
            "navigation_ready": false,
            "active_page_id": null,
            "active_session_id": null,
            "sessions": [],
            "pages": [],
        })
    }
}
