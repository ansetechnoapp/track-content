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
    pub fn agent_browser_mode(&mut self, controlled: bool) -> Result<(), String> {
        if self.flow_browser.navigation_locked() {
            return Err("Le navigateur termine un import ou une transition.".into());
        }
        self.flow_browser.switch_mode(controlled)?;
        self.flow_mode = true;
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn agent_browser_navigate(&mut self, _url: &str) -> Result<(), String> {
        Err("Navigateur intégré Windows requis.".into())
    }
    #[cfg(not(windows))]
    pub fn agent_browser_mode(&mut self, _controlled: bool) -> Result<(), String> {
        Err("Navigateur intégré Windows requis.".into())
    }
}
