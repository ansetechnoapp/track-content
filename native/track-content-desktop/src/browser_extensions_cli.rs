//! `browser extensions …` : état réel et gestion des extensions partagées.

use crate::agent_cli::desktop_rpc;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const USAGE: &str = "Attendu : browser extensions status | sync | apply | install <dossier|fichier.crx> | enable <id> | disable <id> | remove <id> | update [<id> [--accept-permissions]]";
const RPC_TIMEOUT: Duration = Duration::from_secs(15);
/// Un téléchargement peut durer deux minutes par extension.
const WORK_TIMEOUT: Duration = Duration::from_secs(300);

pub fn dispatch(args: &[String]) -> Result<Value, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (method, params) = match words.as_slice() {
        [] | ["status"] => return status(),
        ["sync"] => ("sync", json!({})),
        ["apply"] => ("apply_restart", json!({})),
        ["install", path] => ("install_local", json!({"path": absolute(path)?})),
        ["enable", id] => ("set_enabled", json!({"id": id, "enabled": true})),
        ["disable", id] => ("set_enabled", json!({"id": id, "enabled": false})),
        ["remove", id] => ("remove", json!({"id": id})),
        ["update"] => ("update", json!({})),
        ["update", id] => ("update", json!({"id": id})),
        ["update", id, "--accept-permissions"] => {
            ("update", json!({"id": id, "acceptPermissions": true}))
        }
        _ => return Err(USAGE.to_owned()),
    };
    desktop_rpc::call_confirmed(&format!("browser.extensions.{method}"), params, RPC_TIMEOUT)?;
    wait_until_idle()?;
    status()
}

fn absolute(path: &str) -> Result<String, String> {
    std::path::absolute(path)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|error| format!("Chemin {path} invalide : {error}"))
}

fn wait_until_idle() -> Result<(), String> {
    let deadline = Instant::now() + WORK_TIMEOUT;
    loop {
        // Laisse au fil principal le temps de publier le nouvel état.
        std::thread::sleep(Duration::from_millis(300));
        let state = desktop_rpc::call("browser.state", json!({}), RPC_TIMEOUT)?;
        let extensions = &state["extensions"];
        if extensions["busy"] != true {
            return match extensions["lastError"].as_str() {
                Some(error) => Err(error.to_owned()),
                None => Ok(()),
            };
        }
        if Instant::now() >= deadline {
            return Err("L’opération sur les extensions continue après 5 minutes; relire `browser extensions status`.".into());
        }
    }
}

/// Lit le disque, donc fonctionne aussi logiciel fermé.
fn status() -> Result<Value, String> {
    let mut report = crate::sites::browser_extensions_report()?;
    let live = desktop_rpc::call("browser.state", json!({}), RPC_TIMEOUT).ok();
    report["live"] = match live {
        Some(state) => json!({
            "active_session_id": state["activeSessionId"],
            "pending_restart": state["extensions"]["pendingRestart"],
            "busy": state["extensions"]["busy"],
            "last_error": state["extensions"]["lastError"],
        }),
        None => Value::Null,
    };
    Ok(report)
}
