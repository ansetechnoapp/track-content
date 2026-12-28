//! Accès des agents au pont interne de l’interface (`/api/rpc`).
//!
//! Tout ce que l’interface sait faire est appelable ici, sans exception. Les
//! actions qui valent décision de l’utilisateur, ou qui sont irréversibles,
//! demandent seulement de citer ses mots; la citation est enregistrée.

use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const CATALOG: &str = include_str!("../../schemas/ui-rpc-methods.v1.json");
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const MAX_TIMEOUT_MS: u64 = 600_000;
const MAX_PARAMS_BYTES: u64 = 1024 * 1024;
const COMMAND_WAIT: Duration = Duration::from_secs(10);
const USAGE: &str = "Attendu : desktop rpc list [filtre] | desktop rpc <méthode> [--params <json> | --params-file <fichier.json>] [--timeout-ms <1000..600000>] [--user-authorization \"<mots de l’utilisateur>\"]";

fn catalog() -> Result<Vec<Value>, String> {
    serde_json::from_str::<Value>(CATALOG)
        .ok()
        .and_then(|value| value.get("methods")?.as_array().cloned())
        .ok_or_else(|| "Catalogue des actions internes illisible.".to_owned())
}

pub fn dispatch(args: &[String]) -> Result<Value, String> {
    match args {
        [action] if action == "list" => list(""),
        [action, filter] if action == "list" => list(filter),
        [method, rest @ ..] if method.contains('.') => run(method, rest),
        _ => Err(USAGE.to_owned()),
    }
}

fn list(filter: &str) -> Result<Value, String> {
    let needle = filter.to_lowercase();
    let methods: Vec<Value> = catalog()?
        .into_iter()
        .filter(|entry| {
            entry["method"]
                .as_str()
                .is_some_and(|method| method.contains(&needle))
        })
        .collect();
    Ok(json!({
        "schema_version": 1,
        "count": methods.len(),
        "methods": methods,
        "call": "desktop rpc <method> --params-file <fichier.json>",
        "params_note": "Noms relevés dans le code; un refus « invalid_params » précise le champ attendu.",
    }))
}

struct CallOptions {
    params: Value,
    timeout: Duration,
    authorization: Option<String>,
}

fn parse_options(args: &[String]) -> Result<CallOptions, String> {
    let mut options = CallOptions {
        params: json!({}),
        timeout: Duration::from_millis(DEFAULT_TIMEOUT_MS),
        authorization: None,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest
            .next()
            .ok_or_else(|| format!("Valeur manquante après {flag}. {USAGE}"))?;
        match flag.as_str() {
            "--params" | "--params-file" => {
                let raw = if flag == "--params" {
                    value.clone()
                } else {
                    let mut raw = String::new();
                    std::fs::File::open(value)
                        .and_then(|file| file.take(MAX_PARAMS_BYTES + 1).read_to_string(&mut raw))
                        .map_err(|error| format!("Paramètres {value} illisibles : {error}"))?;
                    if raw.len() as u64 > MAX_PARAMS_BYTES {
                        return Err("Paramètres supérieurs à 1 Mio.".into());
                    }
                    raw
                };
                options.params = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
                    .map_err(|error| {
                        format!("Paramètres JSON invalides : {error}. Sous PowerShell, préférer --params-file.")
                    })?;
                if !options.params.is_object() {
                    return Err("Les paramètres doivent former un objet JSON.".into());
                }
            }
            "--timeout-ms" => {
                options.timeout = value
                    .parse()
                    .ok()
                    .filter(|ms| (1_000..=MAX_TIMEOUT_MS).contains(ms))
                    .map(Duration::from_millis)
                    .ok_or("--timeout-ms attend une valeur entre 1000 et 600000.")?;
            }
            "--user-authorization" => {
                options.authorization =
                    Some(value.trim().to_owned()).filter(|text| !text.is_empty());
            }
            other => return Err(format!("Option inconnue : {other}. {USAGE}")),
        }
    }
    Ok(options)
}

fn run(method: &str, args: &[String]) -> Result<Value, String> {
    let options = parse_options(args)?;
    crate::local_chat::guard::assert_rpc_allowed_in_chat_mode(method, &options.params)?;
    authorize(method, options.authorization.as_deref())?;
    let result = call_confirmed(method, options.params, options.timeout)?;
    Ok(json!({"schema_version": 1, "method": method, "result": result}))
}

/// Refuse avant tout envoi si la citation manque, puis la conserve.
pub fn authorize(method: &str, authorization: Option<&str>) -> Result<(), String> {
    let methods = catalog()?;
    let Some(entry) = methods.iter().find(|entry| entry["method"] == method) else {
        let family = method.split('.').next().unwrap_or(method);
        return Err(format!(
            "Action inconnue : {method}. Lister les actions proches avec `desktop rpc list {family}`."
        ));
    };
    let Some(gate) = entry["gate"].as_str() else {
        return Ok(());
    };
    let reason = match gate {
        "user_decision" => "vaut décision de l’utilisateur",
        _ => "est irréversible",
    };
    let Some(words) = authorization else {
        return Err(format!(
            "AUTHORIZATION_REQUIRED: {method} {reason}. Rien n’a été envoyé. Si l’utilisateur l’a demandée dans la conversation, ajouter --user-authorization \"<ses mots exacts>\"."
        ));
    };
    let path = crate::desktop_data::root()?.join("agent-authorizations.jsonl");
    let at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0);
    let line = json!({"at_ms": at_ms, "method": method, "gate": gate, "user_words": words});
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| writeln!(file, "{line}"))
        .map_err(|error| {
            format!(
                "Autorisation non enregistrée ({}) : {error}",
                path.display()
            )
        })
}

/// Appelle une action et, pour le navigateur, attend son résultat réel : le pont
/// répond dès la réception, avant que le fil principal n’agisse.
pub fn call_confirmed(method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
    let mut result = call(method, params, timeout)?;
    let Some(seq) = result.get("commandSeq").and_then(Value::as_u64) else {
        return Ok(result);
    };
    let deadline = Instant::now() + COMMAND_WAIT.min(timeout);
    loop {
        let outcome = call(
            "browser.command.result",
            json!({"commandSeq": seq}),
            Duration::from_secs(3),
        )?;
        match outcome["state"].as_str() {
            Some("refused") => {
                return Err(outcome["error"]
                    .as_str()
                    .unwrap_or("Commande refusée sans motif.")
                    .to_owned());
            }
            Some("pending") if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(60));
            }
            state => {
                if let Some(object) = result.as_object_mut() {
                    object.remove("ok");
                    object.insert("state".into(), json!(state.unwrap_or("unknown")));
                }
                return Ok(result);
            }
        }
    }
}

pub fn call(method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
    let path = crate::desktop_data::root()?.join("ui-v2-session.json");
    let session: Value = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or("desktop_not_running: le logiciel n’est pas ouvert sur ce profil. Le lancer avec `agent-control.mjs start`, ou `sandbox-start` pour un essai isolé.")?;
    let port = session["port"]
        .as_u64()
        .and_then(|port| u16::try_from(port).ok())
        .ok_or("Session du logiciel sans port valide.")?;
    let token = session["token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .ok_or("Session du logiciel sans jeton.")?;
    let body = json!({
        "id": format!("cli-{}", uuid::Uuid::new_v4()),
        "method": method,
        "params": params,
    })
    .to_string();
    let failed =
        |step: &str, error: std::io::Error| format!("{method} : {step} impossible ({error}).");
    let mut stream = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(800),
    )
    .map_err(|error| format!("desktop_not_running: pont interne injoignable ({error})."))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|()| stream.set_write_timeout(Some(Duration::from_secs(5))))
        .map_err(|error| failed("réglage du délai", error))?;
    write!(
        stream,
        "POST /api/rpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Ui-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .and_then(|()| stream.flush())
    .map_err(|error| failed("envoi", error))?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| failed("lecture de la réponse", error))?;
    let response = String::from_utf8_lossy(&response);
    let parsed: Value = response
        .split_once("\r\n\r\n")
        .and_then(|(_, body)| serde_json::from_str(body).ok())
        .ok_or_else(|| format!("{method} : réponse illisible du logiciel."))?;
    if parsed["ok"] == true {
        return Ok(parsed.get("result").cloned().unwrap_or(Value::Null));
    }
    let message = parsed
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or("échec sans message");
    match parsed.pointer("/error/code").and_then(Value::as_str) {
        Some(code) => Err(format!("{code}: {message}")),
        None => Err(message.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bridge_method_is_listed_and_unknown_ones_are_explained() {
        let methods = catalog().unwrap();
        let listed = |name: &str| methods.iter().any(|entry| entry["method"] == name);
        let mut folders =
            vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/ui_bridge")];
        let mut found = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                if !name.ends_with(".rs") || name.ends_with("tests.rs") || name.ends_with("test.rs")
                {
                    continue;
                }
                let source = std::fs::read_to_string(&path).unwrap();
                for line in source.lines().take_while(|line| *line != "#[cfg(test)]") {
                    let line = line.trim().trim_start_matches("| ");
                    let Some((method, after)) =
                        line.strip_prefix('"').and_then(|rest| rest.split_once('"'))
                    else {
                        continue;
                    };
                    if after.trim_start().starts_with("=>") && method.contains('.') {
                        found += 1;
                        assert!(
                            listed(method),
                            "{method} ({name}) absent du catalogue : pnpm run desktop:rpc-catalog"
                        );
                    }
                }
            }
        }
        assert!(found > 400, "seulement {found} actions relevées");
        let error = authorize("browser.inconnue", None).unwrap_err();
        assert!(error.contains("desktop rpc list browser"), "{error}");
    }

    #[test]
    fn sensitive_actions_need_the_user_words_and_the_others_do_not() {
        for method in [
            "studio.design.approve_board",
            "artifacts.purge",
            "browser.session.delete",
        ] {
            let error = authorize(method, None).unwrap_err();
            assert!(error.starts_with("AUTHORIZATION_REQUIRED"), "{error}");
        }
        for method in [
            "browser.state",
            "browser.extensions.sync",
            "studio.composition.add_text",
        ] {
            authorize(method, None).unwrap();
        }
    }
}
