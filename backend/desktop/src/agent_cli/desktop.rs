use crate::agent_runtime::{contract, store::Store};
use std::{
    fs::File,
    io::Read,
    time::{Duration, Instant},
};

pub fn dispatch(args: &[String]) -> Result<(), String> {
    match args {
        [action] if action == "capabilities" => super::print_json(&contract::capabilities()),
        [action] if action == "status" => super::print_json(&Store::open()?.status()?),
        [action, rest @ ..] if action == "inspect" => super::print_json(&inspect(rest)?),
        [action, rest @ ..] if action == "screenshot" => screenshot(rest),
        [action, rest @ ..] if action == "rpc" => {
            super::print_json(&super::desktop_rpc::dispatch(rest)?)
        }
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

fn parse_inspect_cli_args(
    args: &[String],
) -> Result<crate::ui_bridge::inspect::InspectOptions, String> {
    let mut depth: Option<&str> = None;
    let mut domains: Option<Vec<String>> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--depth" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --depth attend 'summary' ou 'full'.".to_owned())?;
                depth = Some(val.as_str());
            }
            "--domains" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --domains attend une liste séparée par des virgules.".to_owned())?;
                domains = Some(vec![val.clone()]);
            }
            other => {
                return Err(format!(
                    "Argument inconnu pour desktop inspect : '{other}'. Utiliser [--depth summary|full] [--domains <d1,d2,...>]."
                ));
            }
        }
        i += 1;
    }
    crate::ui_bridge::inspect::parse_inspect_options(depth, domains.as_deref())
}

fn inspect(args: &[String]) -> Result<serde_json::Value, String> {
    let options = parse_inspect_cli_args(args)?;
    let status = Store::open()?.status()?;
    if let Some(mut live) = try_inspect_live_bridge(&options) {
        if let Some(obj) = live.as_object_mut() {
            obj.insert("store_status".to_owned(), status);
        }
        return Ok(live);
    }
    let mut headless =
        crate::ui_bridge::inspect::build_headless_inspect_with_status(&options, Some(&status))?;
    if let Some(obj) = headless.as_object_mut() {
        obj.insert("store_status".to_owned(), status);
    }
    Ok(headless)
}

fn try_inspect_live_bridge(
    options: &crate::ui_bridge::inspect::InspectOptions,
) -> Option<serde_json::Value> {
    use std::io::Write;
    use std::net::{SocketAddr, TcpStream};

    let root = crate::desktop_data::root().ok()?;
    let raw = std::fs::read_to_string(root.join("ui-v2-session.json")).ok()?;
    let session = serde_json::from_str::<serde_json::Value>(&raw).ok()?;
    let port = session.get("port").and_then(serde_json::Value::as_u64)?;
    let token = session.get("token").and_then(serde_json::Value::as_str)?;
    let body = serde_json::json!({
        "id": "cli-inspect",
        "method": "desktop.inspect",
        "params": {
            "depth": options.depth.as_str(),
            "domains": options.domains,
        }
    })
    .to_string();
    let addr = SocketAddr::from(([127, 0, 0, 1], port as u16));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(150)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(150)));
    let request = format!(
        "POST /api/rpc HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Ui-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).ok()?;
    let _ = stream.flush();
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    let (_, json_body) = response.split_once("\r\n\r\n")?;
    let parsed = serde_json::from_str::<serde_json::Value>(json_body).ok()?;
    if parsed.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        parsed.get("result").cloned()
    } else {
        None
    }
}

pub fn screenshot(args: &[String]) -> Result<(), String> {
    let mut zone = "full".to_owned();
    let mut output_path: Option<String> = None;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--zone" => {
                let raw = args.get(idx + 1).ok_or("Valeur manquante après --zone")?;
                zone = raw.clone();
                idx += 2;
            }
            "--out" => {
                let raw = args.get(idx + 1).ok_or("Chemin manquant après --out")?;
                output_path = Some(raw.clone());
                idx += 2;
            }
            other => return Err(format!("Option inconnue pour desktop screenshot : {other}")),
        }
    }
    if !matches!(
        zone.as_str(),
        "full" | "preview" | "timeline" | "work_panel" | "sidebar" | "planner"
    ) {
        return Err(format!("Zone invalide : {zone}"));
    }

    let mut params = serde_json::json!({ "zone": zone });
    if let Some(out) = output_path {
        params["outputPath"] = serde_json::json!(out);
    }
    let result =
        super::desktop_rpc::call("desktop.screenshot", params, Duration::from_secs(6)).map_err(
            |error| {
                if error.starts_with("desktop_not_running") {
                    format!("{error} Hors ligne, `editing-studio preview capture` inspecte une composition.")
                } else {
                    error
                }
            },
        )?;
    super::print_json(&serde_json::json!({"schema_version": 1, "result": result}))
}

pub fn browser_page_action(action: &str, page_id: &str) -> Result<(), String> {
    let method = match action {
        "discard" => "browser.page.discard",
        "detach" => "browser.page.detach",
        "reattach" => "browser.page.reattach",
        _ => return Err("Action navigateur attendue : discard, detach ou reattach.".into()),
    };
    let page_id = page_id
        .parse::<i32>()
        .ok()
        .filter(|page_id| *page_id > 0)
        .ok_or_else(|| "Identifiant de page invalide.".to_owned())?;
    let result = super::desktop_rpc::call_confirmed(
        method,
        serde_json::json!({ "pageId": page_id }),
        Duration::from_secs(10),
    )?;
    super::print_json(&serde_json::json!({"schema_version": 1, "result": result}))
}
