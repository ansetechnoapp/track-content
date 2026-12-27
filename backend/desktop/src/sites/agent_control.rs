//! Agent commands use the same native browser lifecycle as the address controls.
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
