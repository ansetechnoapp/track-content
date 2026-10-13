use crate::agent_runtime::{contract, store::Store};
use std::{
    fs::File,
    io::Read,
    time::{Duration, Instant},
};

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    match args {
        [action] if action == "capabilities" => super::print_json(&contract::capabilities()),
        [action] if action == "status" => super::print_json(&Store::open()?.status()?),
        [action, path] if action == "command" => {
            let file =
                File::open(path).map_err(|e| format!("Commande {path} inaccessible : {e}"))?;
            let mut bytes = Vec::new();
            file.take(contract::MAX_REQUEST_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() as u64 > contract::MAX_REQUEST_BYTES {
                return Err("Commande supérieure à 128 Kio.".into());
            }
            let json_bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
            let request: contract::Request = serde_json::from_slice(json_bytes)
                .map_err(|e| format!("Commande Desktop invalide : {e}"))?;
            super::print_json(&Store::open()?.enqueue(&request)?)
        }
        [action, id] if action == "cancel" => super::print_json(&Store::open()?.cancel(id)?),
        [action, id] if action == "result" => {
            contract::validate_id(id, "request_id")?;
            super::print_json(&Store::open()?.result(id)?)
        }
        [action, session, after] if action == "events" => events(session, after, "0"),
        [action, session, after, wait] if action == "events" => events(session, after, wait),
        _ => Err("Commande desktop inconnue; consulter desktop capabilities.".into()),
    }
}

fn events(session: &str, after: &str, wait: &str) -> Result<(), String> {
    contract::validate_id(session, "session_id")?;
    let after: i64 = after
        .parse()
        .map_err(|_| "Curseur d’événements invalide.")?;
    let wait: u64 = wait.parse().map_err(|_| "Durée d’attente invalide.")?;
    if after < 0 || wait > 30_000 {
        return Err("Curseur positif et wait_ms entre 0 et 30000 requis.".into());
    }
    let store = Store::open()?;
    let start = Instant::now();
    loop {
        let page = store.events(session, after)?;
        if !page["events"]
            .as_array()
            .is_none_or(|events| events.is_empty())
            || page["session_live"] == false
            || start.elapsed() >= Duration::from_millis(wait)
        {
            return super::print_json(&page);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
