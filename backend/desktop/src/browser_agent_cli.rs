//! Self-healing native agent CLI for the integrated CEF browser
//! (`browser ensure|targets|open|screenshot|capture-target|eval`).
use crate::agent_runtime::{
    contract::{Command, Request},
    store::Store,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_TIMEOUT_MS: u64 = 90_000;
const MIN_TIMEOUT_MS: u64 = 15_000;
const MAX_TIMEOUT_MS: u64 = 180_000;
const DEFAULT_WAIT_MS: u64 = 1_200;
const MAX_WAIT_MS: u64 = 30_000;
const DEFAULT_WAKE_URL: &str = "https://www.google.com/";
const CAPTURE_VIEWPORT_W: u32 = 1920;
const CAPTURE_VIEWPORT_H: u32 = 1080;

pub fn dispatch(args: &[String]) -> Result<Value, String> {
    match args {
        [action] if action == "cdp" => crate::browser_cdp::status(),
        [action, rest @ ..] if action == "extensions" => {
            crate::browser_extensions_cli::dispatch(rest)
        }
        [action, rest @ ..] if action == "session" => cmd_session(rest),
        [action, rest @ ..] if action == "ensure" => cmd_ensure(rest),
        [action, rest @ ..] if action == "targets" => cmd_targets(rest),
        [action, rest @ ..] if action == "open" => cmd_open(rest),
        [action, rest @ ..] if action == "screenshot" => cmd_screenshot(rest),
        [action, rest @ ..] if action == "capture-target" => cmd_capture_target(rest),
        [action, rest @ ..] if action == "eval" => cmd_eval(rest),
        _ => Err(
            "Sous-commande browser inconnue. Attendu : browser cdp | extensions <status|sync|apply|install|enable|disable|remove|update> | session <list|select|create|rename|detach|delete> | ensure [--url <url>] [--session <profil> [--background]] [--reveal] [--force] [--restart] [--timeout-ms <ms>] | targets [--surface <id>] [--no-ensure] | open <url> [--session <profil>] [--screenshot <out.png>] [--wait-ms <ms>] [--reveal] [--allow-gate-screenshot] | screenshot <out.png> [--url <url>] [--session <profil> [--background]] [--target-id <id>] [--wait-ms <ms>] | capture-target <out.png> [--url <url>] [--session <profil> [--background]] [--selector <css> | --text <texte>] [--exact] [--index <n>] [--label <libellé>] [--pad-px <n>] [--no-scroll] [--wait-ms <ms>] | eval <js> [--url <url>] [--session <profil> [--background]] [--target-id <id>]"
                .to_owned(),
        ),
    }
}

fn cmd_session(args: &[String]) -> Result<Value, String> {
    use crate::agent_cli::desktop_rpc;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (method, params) = match words.as_slice() {
        [] | ["list"] => ("", json!({})),
        ["select", id] => ("browser.session.select", json!({"view": "session", "sessionId": id})),
        ["create", name] => ("browser.session.create", json!({"name": name})),
        ["rename", id, name] => ("browser.session.rename", json!({"sessionId": id, "name": name})),
        ["detach", id] => ("browser.session.detach", json!({"sessionId": id})),
        ["delete", id] | ["delete", id, "--user-authorization", _] => {
            desktop_rpc::authorize("browser.session.delete", words.get(3).copied())?;
            ("browser.session.delete", json!({"sessionId": id}))
        }
        _ => {
            return Err("Attendu : browser session list | select <id> | create <nom> | rename <id> <nom> | detach <id> | delete <id> --user-authorization \"<mots de l’utilisateur>\"".into());
        }
    };
    let timeout = Duration::from_secs(10);
    let command = if method.is_empty() {
        Value::Null
    } else {
        desktop_rpc::call_confirmed(method, params, timeout)?
    };
    let state = desktop_rpc::call("browser.state", json!({}), timeout)?;
    Ok(json!({
        "schema_version": 1,
        "command": command,
        "active_session_id": state["activeSessionId"],
        "sessions": state["sessions"],
    }))
}

#[derive(Debug, Default)]
struct EnsureOpts {
    url: Option<String>,
    session: Option<String>,
    window_session_id: Option<String>,
    background: bool,
    reveal: bool,
    force: bool,
    restart: bool,
    timeout_ms: u64,
}

#[derive(Debug, Default)]
struct CaptureTargetOpts {
    out_path: PathBuf,
    url: Option<String>,
    session: Option<String>,
    background: bool,
    target_id: Option<String>,
    selector: Option<String>,
    text: Option<String>,
    exact: bool,
    index: usize,
    label: Option<String>,
    wait_ms: u64,
    pad_px: u32,
    scroll: bool,
    allow_gate: bool,
}

struct CdpActionSpec<'a> {
    target_url: Option<&'a str>,
    wait_ms: u64,
    screenshot_out: Option<&'a Path>,
    eval_expr: Option<&'a str>,
    measure_target_js: Option<&'a str>,
    allow_gate_screenshot: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TrackContentProcess {
    pid: u32,
    name: String,
    executable_path: String,
}

fn is_track_content_executable_path(executable_path: &str, expected_exe: Option<&Path>) -> bool {
    let trimmed = executable_path.trim();
    if trimmed.is_empty() {
        return false;
    }
    let normalized = trimmed.replace('/', "\\").to_ascii_lowercase();
    if let Some(expected) = expected_exe {
        let expected_norm = expected
            .to_string_lossy()
            .replace('/', "\\")
            .to_ascii_lowercase();
        if normalized == expected_norm {
            return true;
        }
    }
    let parent_dir = normalized
        .rsplit_once('\\')
        .map(|(dir, _)| dir)
        .unwrap_or_default();
    parent_dir.contains("track_content")
        || parent_dir.contains("track-content")
        || parent_dir.contains("trackcontent")
}

fn filter_restartable_processes(
    rows: &[Value],
    current_pid: u32,
    expected_exe: Option<&Path>,
) -> Vec<TrackContentProcess> {
    rows.iter()
        .filter_map(|row| {
            let pid = row
                .get("ProcessId")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())?;
            if pid == 0 || pid == current_pid {
                return None;
            }
            let name = row
                .get("Name")
                .and_then(Value::as_str)?
                .trim()
                .to_ascii_lowercase();
            if name != "track-content-desktop.exe" && name != "track-content-browser.exe" {
                return None;
            }
            let executable_path = row
                .get("ExecutablePath")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned();
            if !is_track_content_executable_path(&executable_path, expected_exe) {
                return None;
            }
            Some(TrackContentProcess {
                pid,
                name,
                executable_path,
            })
        })
        .collect()
}

#[cfg(windows)]
fn list_track_content_processes(expected_exe: Option<&Path>) -> Result<Vec<TrackContentProcess>, String> {
    let script = "Get-CimInstance Win32_Process -Filter \"Name='track-content-desktop.exe' OR Name='track-content-browser.exe'\" | Select-Object ProcessId,Name,ExecutablePath | ConvertTo-Json -Compress";
    let output = crate::system_command::background_command("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("Énumération des processus Track Content impossible : {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            format!("Énumération PowerShell échouée ({}).", output.status)
        } else {
            stderr
        });
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|error| format!("Réponse processus Windows illisible : {error}"))?;
    let rows = match parsed {
        Value::Array(items) => items,
        single @ Value::Object(_) => vec![single],
        _ => Vec::new(),
    };
    Ok(filter_restartable_processes(
        &rows,
        std::process::id(),
        expected_exe,
    ))
}

#[cfg(windows)]
fn force_restart_track_content_processes(store: &Store) -> Result<Value, String> {
    let expected_exe = std::env::current_exe().ok();
    let initial = list_track_content_processes(expected_exe.as_deref())?;
    if initial.is_empty() {
        return Ok(json!({ "closed_pids": [], "forced_pids": [] }));
    }
    let verified_pids: HashSet<u32> = initial.iter().map(|p| p.pid).collect();
    let desktop_pids: Vec<u32> = initial
        .iter()
        .filter(|p| p.name == "track-content-desktop.exe")
        .map(|p| p.pid)
        .collect();
    if !desktop_pids.is_empty() {
        let pid_list = desktop_pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let close_script = format!(
            "Get-Process -Id {pid_list} -ErrorAction SilentlyContinue | ForEach-Object {{ if ($_.MainWindowHandle -ne 0) {{ $_.CloseMainWindow() | Out-Null }} }}"
        );
        let _ = crate::system_command::background_command("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &close_script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    let graceful_deadline = Instant::now() + Duration::from_millis(3_500);
    let mut remaining = initial;
    let mut closed_pids = Vec::new();
    while Instant::now() < graceful_deadline {
        std::thread::sleep(Duration::from_millis(250));
        remaining = list_track_content_processes(expected_exe.as_deref())?
            .into_iter()
            .filter(|p| verified_pids.contains(&p.pid))
            .collect();
        if remaining.is_empty() {
            closed_pids = desktop_pids;
            break;
        }
    }

    let mut forced_pids = Vec::new();
    if !remaining.is_empty() {
        for proc in &remaining {
            let _ = crate::system_command::background_command("taskkill.exe")
                .args(["/PID", &proc.pid.to_string(), "/T", "/F"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            forced_pids.push(proc.pid);
        }
        let kill_deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < kill_deadline {
            std::thread::sleep(Duration::from_millis(250));
            let still_alive: Vec<u32> = list_track_content_processes(expected_exe.as_deref())?
                .into_iter()
                .filter(|p| verified_pids.contains(&p.pid))
                .map(|p| p.pid)
                .collect();
            if still_alive.is_empty() {
                remaining.clear();
                break;
            }
        }
        if !remaining.is_empty() {
            let pids = remaining
                .iter()
                .map(|p| p.pid.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "Impossible d’arrêter proprement certains processus Track Content ({pids})."
            ));
        }
    }

    // Wait for stale SQLite desktop session heartbeats belonging to stopped PIDs to clear.
    let purge_deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < purge_deadline {
        let still_ghost = store
            .status()
            .ok()
            .and_then(|st| st.get("sessions").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .into_iter()
            .any(|s| {
                s.get("process_id")
                    .and_then(Value::as_u64)
                    .and_then(|pid| u32::try_from(pid).ok())
                    .is_none_or(|pid| verified_pids.contains(&pid))
            });
        if !still_ghost {
            break;
        }
        std::thread::sleep(Duration::from_millis(350));
    }

    Ok(json!({
        "closed_pids": closed_pids,
        "forced_pids": forced_pids,
    }))
}

#[cfg(not(windows))]
fn force_restart_track_content_processes(_store: &Store) -> Result<Value, String> {
    Ok(json!({ "closed_pids": [], "forced_pids": [] }))
}

fn validate_http_url(raw: &str) -> Result<String, String> {
    let parsed = url::Url::parse(raw.trim())
        .map_err(|e| format!("URL HTTP/HTTPS invalide ({raw}) : {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("Une URL HTTP/HTTPS valide sans identifiants intégrés est requise.".to_owned());
    }
    Ok(parsed.to_string())
}

fn parse_u64_range(raw: &str, label: &str, min: u64, max: u64) -> Result<u64, String> {
    let val: u64 = raw
        .parse()
        .map_err(|_| format!("{label} invalide : {raw}"))?;
    if val < min || val > max {
        return Err(format!("{label} doit être compris entre {min} et {max}."));
    }
    Ok(val)
}

fn utc_date_strings(secs_since_epoch: u64) -> (String, String) {
    let days = (secs_since_epoch / 86_400) as i64;
    let rem = secs_since_epoch % 86_400;
    let hh = rem / 3_600;
    let mm = (rem % 3_600) / 60;
    let ss = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (
        format!("{year:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z"),
        format!("{d:02}.{m:02}.{year:04}"),
    )
}

fn companion_meta_path_for(png_path: &Path) -> PathBuf {
    let stem = png_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("capture");
    png_path.with_file_name(format!("{stem}.meta.json"))
}

fn build_target_rect_js(
    selector: Option<&str>,
    text: Option<&str>,
    exact: bool,
    match_index: usize,
    pad_px: u32,
    scroll: bool,
) -> Result<String, String> {
    let sel_json = serde_json::to_string(&selector).map_err(|e| e.to_string())?;
    let txt_json = serde_json::to_string(&text).map_err(|e| e.to_string())?;
    Ok(format!(
        r#"(() => {{
  const selector = {sel_json};
  const textQuery = {txt_json};
  const exactOnly = {exact};
  const wantedIndex = {match_index};
  const pad = {pad_px};
  const shouldScroll = {scroll};
  const vw = {vw};
  const vh = {vh};
  const escapeRe = (s) => s.replace(/[.*+?^${{}}()|[\]\\]/g, '\\$&');
  let target = null;
  if (selector) {{
    const all = Array.from(document.querySelectorAll(selector));
    target = all[wantedIndex] || all[0] || null;
  }} else if (textQuery) {{
    const needle = String(textQuery).trim().toLowerCase().replace(/\s+/g, ' ');
    const boundaryRe = new RegExp('(^|[^a-z0-9])' + escapeRe(needle) + '($|[^a-z0-9])', 'i');
    const candidates = Array.from(document.querySelectorAll('h1,h2,h3,h4,h5,p,span,div,strong,b,td,th,a,button,li'));
    const scored = [];
    for (const el of candidates) {{
      const st = window.getComputedStyle(el);
      if (st.display === 'none' || st.visibility === 'hidden' || parseFloat(st.opacity || '1') < 0.05) continue;
      const raw = (el.innerText || el.textContent || '').trim().replace(/\s+/g, ' ');
      if (!raw) continue;
      const lower = raw.toLowerCase();
      const isExact = lower === needle;
      if (exactOnly && !isExact) continue;
      if (!isExact && !lower.includes(needle)) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 6 || r.height < 6) continue;
      const hasBoundary = boundaryRe.test(lower);
      // Prefer exact match, then word/currency boundary ("$50", "50 €") over partial ("50K", "500")
      const tierPenalty = isExact ? 0 : (hasBoundary ? 5000 : 250000);
      const area = r.width * r.height;
      const score = tierPenalty + area + raw.length * 40;
      scored.push({{ el, score }});
    }}
    scored.sort((a, b) => a.score - b.score);
    const chosen = scored[wantedIndex] || scored[0] || null;
    target = chosen ? chosen.el : null;
  }}
  if (!target) {{
    return {{ found: false, matchedText: null, targetRectPx: null }};
  }}
  if (shouldScroll && typeof target.scrollIntoView === 'function') {{
    target.scrollIntoView({{ block: 'center', inline: 'center', behavior: 'instant' }});
  }}
  const r = target.getBoundingClientRect();
  const x = Math.max(0, Math.round(r.left - pad));
  const y = Math.max(0, Math.round(r.top - pad));
  const right = Math.min(vw, Math.round(r.right + pad));
  const bottom = Math.min(vh, Math.round(r.bottom + pad));
  const w = Math.max(16, right - x);
  const h = Math.max(16, bottom - y);
  const matched = (target.innerText || target.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 140);
  return {{ found: true, matchedText: matched, targetRectPx: {{ x, y, w, h }} }};
}})()"#,
        vw = CAPTURE_VIEWPORT_W,
        vh = CAPTURE_VIEWPORT_H,
    ))
}

fn parse_ensure_opts(args: &[String]) -> Result<EnsureOpts, String> {
    let mut opts = EnsureOpts {
        timeout_ms: DEFAULT_TIMEOUT_MS,
        ..Default::default()
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--url" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --url.")?;
                opts.url = Some(validate_http_url(raw)?);
                i += 2;
            }
            "--session" | "--browser-profile" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --session.")?;
                opts.session = Some(raw.clone());
                i += 2;
            }
            "--window-session-id" | "--session-id" => {
                let raw = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --window-session-id.")?;
                opts.window_session_id = Some(raw.clone());
                i += 2;
            }
            "--background" => {
                opts.background = true;
                i += 1;
            }
            "--reveal" => {
                opts.reveal = true;
                i += 1;
            }
            "--force" => {
                opts.force = true;
                i += 1;
            }
            "--restart" => {
                opts.restart = true;
                i += 1;
            }
            "--timeout-ms" => {
                let raw = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --timeout-ms.")?;
                opts.timeout_ms =
                    parse_u64_range(raw, "--timeout-ms", MIN_TIMEOUT_MS, MAX_TIMEOUT_MS)?;
                i += 2;
            }
            other => return Err(format!("Option inconnue pour browser ensure : {other}")),
        }
    }
    Ok(opts)
}

fn parse_capture_target_opts(args: &[String]) -> Result<CaptureTargetOpts, String> {
    let Some(out_raw) = args.first() else {
        return Err("Usage : browser capture-target <out.png> [--url <url>] [--session <profil> [--background]] [--selector <css> | --text <texte>] [--exact] [--index <n>] [--label <libellé>] [--pad-px <n>] [--no-scroll] [--wait-ms <ms>]".to_owned());
    };
    if out_raw.contains("..") {
        return Err("Le chemin de sortie ne peut pas contenir '..'.".to_owned());
    }
    let mut opts = CaptureTargetOpts {
        out_path: PathBuf::from(out_raw),
        wait_ms: DEFAULT_WAIT_MS,
        pad_px: 14,
        scroll: true,
        ..Default::default()
    };
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--url" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --url.")?;
                opts.url = Some(validate_http_url(raw)?);
                i += 2;
            }
            "--session" | "--browser-profile" => {
                opts.session = Some(args.get(i + 1).ok_or("Valeur manquante après --session.")?.clone());
                i += 2;
            }
            "--background" => {
                opts.background = true;
                i += 1;
            }
            "--target-id" => {
                opts.target_id = Some(args.get(i + 1).ok_or("Valeur manquante après --target-id.")?.clone());
                i += 2;
            }
            "--selector" => {
                opts.selector = Some(args.get(i + 1).ok_or("Valeur manquante après --selector.")?.clone());
                i += 2;
            }
            "--text" => {
                opts.text = Some(args.get(i + 1).ok_or("Valeur manquante après --text.")?.clone());
                i += 2;
            }
            "--exact" => {
                opts.exact = true;
                i += 1;
            }
            "--index" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --index.")?;
                opts.index = parse_u64_range(raw, "--index", 0, 50)? as usize;
                i += 2;
            }
            "--label" => {
                opts.label = Some(args.get(i + 1).ok_or("Valeur manquante après --label.")?.clone());
                i += 2;
            }
            "--wait-ms" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --wait-ms.")?;
                opts.wait_ms = parse_u64_range(raw, "--wait-ms", 0, MAX_WAIT_MS)?;
                i += 2;
            }
            "--pad-px" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --pad-px.")?;
                opts.pad_px = parse_u64_range(raw, "--pad-px", 0, 120)? as u32;
                i += 2;
            }
            "--no-scroll" => {
                opts.scroll = false;
                i += 1;
            }
            "--allow-gate-screenshot" => {
                opts.allow_gate = true;
                i += 1;
            }
            other => return Err(format!("Option inconnue pour browser capture-target : {other}")),
        }
    }
    Ok(opts)
}

fn classify_gate(url: &str, title: &str) -> Option<&'static str> {
    #[cfg(windows)]
    {
        crate::sites::flow_browser::human_verification::classify_active_gate(url, title)
    }
    #[cfg(not(windows))]
    {
        let _ = (url, title);
        None
    }
}

fn active_human_gate_from_state(state: &Value) -> Option<&'static str> {
    let browser = state.get("browser")?;
    let pages = browser.get("pages").and_then(Value::as_array);
    let active_id = browser.get("activePageId").and_then(Value::as_i64);
    let active_page = pages
        .zip(active_id)
        .and_then(|(arr, id)| arr.iter().find(|p| p.get("id").and_then(Value::as_i64) == Some(id)));
    let url = active_page
        .and_then(|p| p.get("url"))
        .and_then(Value::as_str)
        .or_else(|| browser.pointer("/flow/requested_url").and_then(Value::as_str))
        .unwrap_or_default();
    let title = active_page
        .and_then(|p| p.get("title"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    classify_gate(url, title)
}

/// `None` : la liste des sessions n’est pas encore chargée. Un nom inconnu est refusé :
/// ouvrir la page dans une autre session mélangerait les comptes.
fn resolve_profile_id(state: &Value, requested: &str) -> Result<Option<String>, String> {
    let wanted = requested.trim().to_lowercase();
    if wanted.is_empty() {
        return Err("--session attend le nom ou l’identifiant d’une session.".to_owned());
    }
    let sessions = state
        .pointer("/browser/sessions")
        .and_then(Value::as_array)
        .filter(|sessions| !sessions.is_empty());
    let Some(sessions) = sessions else {
        return Ok(None);
    };
    sessions
        .iter()
        .find_map(|session| {
            let id = session.get("id").and_then(Value::as_str)?;
            let name = session.get("name").and_then(Value::as_str).unwrap_or_default();
            (id.eq_ignore_ascii_case(&wanted) || name.trim().to_lowercase() == wanted)
                .then(|| Some(id.to_owned()))
        })
        .ok_or_else(|| {
            format!(
                "SESSION_NOT_FOUND: la session « {} » n’existe pas dans le Navigateur ; aucune page n’a été ouverte.",
                requested.trim()
            )
        })
}

/// Le Desktop range son motif en texte simple dans `result.error`.
fn refusal_message(receipt: &Value) -> String {
    receipt["result"]["error"]
        .as_str()
        .or_else(|| receipt["result"]["error"]["message"].as_str())
        .or_else(|| receipt["error"]["message"].as_str())
        .unwrap_or("La commande navigateur Desktop a échoué.")
        .to_owned()
}

/// Page que la commande vient d’ouvrir : la dernière de la session, hors `known_page_ids`.
/// Rien tant que le Navigateur rouvre ses onglets, car il les renumérote.
fn opened_target_id<'a>(
    state: &'a Value,
    profile_id: &str,
    known_page_ids: &[Value],
) -> Option<&'a str> {
    let browser = state.get("browser")?;
    if browser["tabsLocked"] != json!(false) {
        return None;
    }
    browser["pages"]
        .as_array()?
        .iter()
        .rfind(|page| page["sessionId"] == profile_id && !known_page_ids.contains(&page["id"]))?["targetId"]
        .as_str()
}

fn enqueue_and_wait(
    store: &mut Store,
    session_id: &str,
    command: Command,
    timeout_ms: u64,
) -> Result<Value, String> {
    let request_id = format!("browser-cli-{}", uuid::Uuid::new_v4());
    let req = Request {
        schema_version: 1,
        request_id: request_id.clone(),
        session_id: session_id.to_owned(),
        agent_id: "browser-cli".to_owned(),
        expected_project_id: None,
        timeout_ms: timeout_ms.min(60_000) as i64,
        command,
    };
    store.enqueue(&req)?;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms.min(30_000));
    while Instant::now() < deadline {
        let res = store.result(&request_id)?;
        match res.get("status").and_then(Value::as_str) {
            Some("completed") => return Ok(res),
            Some("failed" | "cancelled") => return Err(refusal_message(&res)),
            _ => std::thread::sleep(Duration::from_millis(120)),
        }
    }
    Err(format!(
        "Délai dépassé en attendant l’exécution de {request_id}."
    ))
}

fn start_desktop_if_needed(store: &Store, deadline: Instant) -> Result<bool, String> {
    let status = store.status()?;
    if status
        .get("sessions")
        .and_then(Value::as_array)
        .is_some_and(|s| !s.is_empty())
    {
        return Ok(false);
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Impossible de résoudre le binaire courant : {e}"))?;
    #[cfg(windows)]
    let mut cmd = crate::system_command::background_command_with_creation_flags(&exe, 0x0000_0200);
    #[cfg(not(windows))]
    let mut cmd = crate::system_command::background_command(&exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Impossible de démarrer Track Content Desktop : {e}"))?;
    let wait_until = deadline.min(Instant::now() + Duration::from_secs(35));
    while Instant::now() < wait_until {
        std::thread::sleep(Duration::from_millis(300));
        if let Ok(st) = store.status()
            && st
                .get("sessions")
                .and_then(Value::as_array)
                .is_some_and(|s| !s.is_empty())
        {
            return Ok(true);
        }
    }
    Err("Track Content Desktop s’est lancé mais aucune session live n’a répondu.".to_owned())
}

fn pick_live_session(store: &Store, wanted: Option<&str>) -> Result<Value, String> {
    let status = store.status()?;
    let sessions = status
        .get("sessions")
        .and_then(Value::as_array)
        .ok_or("Statut Desktop invalide (champ sessions absent).")?;
    if sessions.is_empty() {
        return Err("Aucune session Desktop active.".to_owned());
    }
    if let Some(id) = wanted {
        return sessions
            .iter()
            .find(|s| s.get("session_id").and_then(Value::as_str) == Some(id))
            .cloned()
            .ok_or_else(|| format!("Session Desktop introuvable : {id}"));
    }
    if sessions.len() > 1 {
        return Err(
            "Plusieurs fenêtres Desktop ouvertes : passer --window-session-id <id>.".to_owned(),
        );
    }
    Ok(sessions[0].clone())
}

fn surface_entry(surface_id: &str) -> Result<Value, String> {
    let status = crate::browser_cdp::status()?;
    status
        .get("surfaces")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(surface_id))
                .cloned()
        })
        .ok_or_else(|| format!("Surface CDP inconnue : {surface_id}"))
}

fn fetch_cdp_pages(endpoint: &str) -> Result<Vec<Value>, String> {
    let parsed = url::Url::parse(endpoint).map_err(|_| "Endpoint CDP invalide.".to_owned())?;
    if parsed.scheme() != "http"
        || !matches!(parsed.host_str(), Some("127.0.0.1" | "localhost"))
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("Endpoint CDP loopback requis.".to_owned());
    }
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_millis(500))
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| format!("Client HTTP CDP invalide : {e}"))?;
    let resp = client
        .get(format!("{}/json/list", endpoint.trim_end_matches('/')))
        .send()
        .map_err(|e| format!("Inventaire CDP inaccessible : {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Inventaire CDP HTTP {}.", resp.status()));
    }
    let mut bytes = Vec::new();
    resp.take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Lecture inventaire CDP échouée : {e}"))?;
    if bytes.len() > 1024 * 1024 {
        return Err("Inventaire CDP trop volumineux.".to_owned());
    }
    let list: Vec<Value> =
        serde_json::from_slice(&bytes).map_err(|e| format!("JSON CDP invalide : {e}"))?;
    Ok(list
        .into_iter()
        .filter(|item| item.get("type").and_then(Value::as_str) == Some("page"))
        .map(|item| {
            json!({
                "id": item.get("id").cloned().unwrap_or(Value::Null),
                "title": item.get("title").cloned().unwrap_or(Value::Null),
                "url": item.get("url").cloned().unwrap_or(Value::Null),
                "webSocketDebuggerUrl": item.get("webSocketDebuggerUrl").cloned().unwrap_or(Value::Null),
            })
        })
        .collect())
}

fn target_matches_host(target: &Value, requested_url: &str) -> bool {
    let Ok(wanted) = url::Url::parse(requested_url) else {
        return false;
    };
    let Some(raw) = target.get("url").and_then(Value::as_str) else {
        return false;
    };
    let Ok(actual) = url::Url::parse(raw) else {
        return false;
    };
    actual.host_str() == wanted.host_str()
}

fn run_ensure(opts: &EnsureOpts) -> Result<Value, String> {
    let deadline = Instant::now() + Duration::from_millis(opts.timeout_ms);
    let mut store = Store::open()?;
    let forced_recovery = if opts.restart {
        Some(force_restart_track_content_processes(&store)?)
    } else {
        None
    };
    let started_desktop = start_desktop_if_needed(&store, deadline)?;
    let mut session = pick_live_session(&store, opts.window_session_id.as_deref())?;
    let session_id = session["session_id"]
        .as_str()
        .ok_or("Session Desktop sans identifiant.")?
        .to_owned();
    let mut action_taken = if opts.restart {
        "forced_restart"
    } else if started_desktop {
        "started_desktop_and_browser"
    } else {
        "reused"
    };

    if !opts.force
        && let Some(gate) = active_human_gate_from_state(&session["state"])
    {
        return Ok(json!({
            "schema_version": 1,
            "ok": false,
            "status": "human_verification_required",
            "gate": gate,
            "session_id": session_id,
            "message": "Une vérification humaine ou une connexion est active dans le navigateur CEF. Terminez-la avant de reprendre le pilotage agent.",
        }));
    }

    if opts.background && opts.session.is_none() {
        return Err("--background exige --session <profil>.".to_owned());
    }
    let mut profile_id = None;
    if let Some(requested) = opts.session.as_deref() {
        while profile_id.is_none() {
            profile_id = resolve_profile_id(&session["state"], requested)?;
            if profile_id.is_none() {
                if Instant::now() >= deadline {
                    return Err("La liste des sessions du Navigateur n’est pas disponible.".to_owned());
                }
                std::thread::sleep(Duration::from_millis(250));
                session = pick_live_session(&store, Some(&session_id))?;
            }
        }
    }

    if opts.reveal {
        let _ = enqueue_and_wait(
            &mut store,
            &session_id,
            Command::Navigate {
                destination: "browser".to_owned(),
            },
            10_000,
        );
    }

    let initial_surface = surface_entry("chrome_sites")?;
    let initial_conn = initial_surface
        .get("connection_status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let initial_ready = matches!(
        initial_conn,
        "available" | "recorded_endpoint_process_verified"
    );
    let initial_pages = if initial_ready {
        initial_surface
            .get("endpoint")
            .and_then(Value::as_str)
            .and_then(|ep| fetch_cdp_pages(ep).ok())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let initial_pages = match profile_id.as_deref() {
        Some(profile) => targets_in_session(initial_pages, profile, &session["state"]),
        None => initial_pages,
    };
    let matched_initial = opts
        .url
        .as_deref()
        .and_then(|u| initial_pages.iter().find(|t| target_matches_host(t, u)));
    let needs_wake = !initial_ready
        || initial_pages.is_empty()
        || (opts.url.is_some() && matched_initial.is_none());

    let mut known_page_ids = Vec::new();
    if needs_wake {
        if action_taken == "reused" {
            action_taken = if initial_conn == "manual_browser" {
                "resumed_controlled"
            } else {
                "started_browser"
            };
        }
        let wake_url = opts
            .url
            .clone()
            .unwrap_or_else(|| DEFAULT_WAKE_URL.to_owned());
        let nav_cmd = match profile_id.clone() {
            Some(browser_session_id) => Command::BrowserNavigateInSession {
                url: wake_url,
                browser_session_id,
                background: opts.background,
            },
            None => Command::BrowserNavigate { url: wake_url },
        };
        let outcome = loop {
            match enqueue_and_wait(&mut store, &session_id, nav_cmd.clone(), 25_000) {
                // Le moteur rouvre ses onglets : la même demande passera dans un instant.
                Err(err) if err.starts_with("BROWSER_BUSY") && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(500));
                }
                outcome => break outcome,
            }
        };
        match outcome {
            Ok(receipt) => {
                known_page_ids = receipt["result"]["value"]["known_page_ids"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
            }
            Err(err) if err.contains("BROWSER_HUMAN_VERIFICATION_ACTIVE") => {
                return Ok(json!({
                    "schema_version": 1,
                    "ok": false,
                    "status": "human_verification_required",
                    "session_id": session_id,
                    "message": err,
                }));
            }
            Err(err) => return Err(err),
        }
    }

    while Instant::now() < deadline {
        session = pick_live_session(&store, Some(&session_id))?;
        let surface = surface_entry("chrome_sites")?;
        let conn = surface
            .get("connection_status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(conn, "available" | "recorded_endpoint_process_verified")
            && let Some(endpoint) = surface.get("endpoint").and_then(Value::as_str)
            && let Ok(pages) = fetch_cdp_pages(endpoint)
            && !pages.is_empty()
        {
            let mut pages = pages;
            let mut opened = None;
            if let Some(profile) = profile_id.as_deref() {
                pages = targets_in_session(pages, profile, &session["state"]);
                // Ni un onglet rouvert ni une page du même site ne remplace la page demandée.
                if needs_wake {
                    opened = opened_target_id(&session["state"], profile, &known_page_ids)
                        .and_then(|id| pages.iter().find(|page| page["id"] == id))
                        .cloned();
                }
                if pages.is_empty() || (needs_wake && opened.is_none()) {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
            }
            let active_target = opened
                .or_else(|| {
                    let url = opts.url.as_deref()?;
                    pages.iter().find(|t| target_matches_host(t, url)).cloned()
                })
                .or_else(|| pages.first().cloned());
            let gate = active_target.as_ref().and_then(|t| {
                let u = t.get("url").and_then(Value::as_str).unwrap_or_default();
                let title = t.get("title").and_then(Value::as_str).unwrap_or_default();
                classify_gate(u, title)
            });
            if !opts.force
                && let Some(g) = gate
            {
                return Ok(json!({
                    "schema_version": 1,
                    "ok": false,
                    "status": "human_verification_required",
                    "gate": g,
                    "session_id": session_id,
                    "endpoint": endpoint,
                    "active_target": active_target,
                    "message": "Une vérification humaine ou une connexion est affichée dans la page CEF.",
                }));
            }
            return Ok(json!({
                "schema_version": 1,
                "ok": true,
                "status": "ready",
                "action_taken": action_taken,
                "forced_recovery": forced_recovery,
                "session_id": session_id,
                "browser_session_id": profile_id,
                "endpoint": endpoint,
                "websocket_endpoint": surface.get("websocket_endpoint").cloned().unwrap_or(Value::Null),
                "active_target": active_target,
                "targets_count": pages.len(),
                "targets": pages,
            }));
        }
        if conn == "manual_browser"
            && !opts.force
            && let Some(gate) = active_human_gate_from_state(&session["state"])
        {
            return Ok(json!({
                "schema_version": 1,
                "ok": false,
                "status": "human_verification_required",
                "gate": gate,
                "session_id": session_id,
                "message": "Le navigateur a rendu la main à l’utilisateur pour une vérification humaine ou une connexion.",
            }));
        }
        std::thread::sleep(Duration::from_millis(350));
    }
    if let Some(profile) = profile_id {
        return Err(format!(
            "SESSION_TARGET_NOT_FOUND: aucune page de la session « {profile} » n’est prête en {} ms. Aucune page d’une autre session n’a été utilisée.",
            opts.timeout_ms
        ));
    }
    Err(format!(
        "Le navigateur CEF n’a pas atteint l’état CDP prêt en {} ms.",
        opts.timeout_ms
    ))
}

fn cmd_ensure(args: &[String]) -> Result<Value, String> {
    let opts = parse_ensure_opts(args)?;
    run_ensure(&opts)
}

fn cmd_targets(args: &[String]) -> Result<Value, String> {
    let mut surface = "chrome_sites".to_owned();
    let mut auto_ensure = true;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--surface" => {
                surface = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --surface.")?
                    .clone();
                i += 2;
            }
            "--no-ensure" => {
                auto_ensure = false;
                i += 1;
            }
            other => return Err(format!("Option inconnue pour browser targets : {other}")),
        }
    }
    if surface == "chrome_sites" && auto_ensure {
        let ensured = run_ensure(&EnsureOpts {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            ..Default::default()
        })?;
        if ensured.get("ok") != Some(&Value::Bool(true)) {
            return Ok(ensured);
        }
    }
    let entry = surface_entry(&surface)?;
    let endpoint = entry
        .get("endpoint")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Surface {surface} sans endpoint CDP actif."))?;
    let pages = fetch_cdp_pages(endpoint)?;
    Ok(json!({
        "schema_version": 1,
        "ok": true,
        "surface": surface,
        "endpoint": endpoint,
        "targets_count": pages.len(),
        "targets": pages,
    }))
}

#[cfg(windows)]
fn connect_and_run_cdp(ws_url: &str, spec: &CdpActionSpec<'_>) -> Result<Value, String> {
    use base64::Engine;
    let mut client = crate::sites::flow_browser::cdp::Client::connect(ws_url)?;
    let _ = client.call("Page.enable", json!({}));

    if let Some(url) = spec.target_url {
        let cur = client
            .call(
                "Runtime.evaluate",
                json!({ "expression": "location.href", "returnByValue": true }),
            )
            .ok()
            .and_then(|r| r.pointer("/result/value").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_default();
        let same_url = url::Url::parse(&cur)
            .ok()
            .zip(url::Url::parse(url).ok())
            .is_some_and(|(a, b)| {
                a.scheme() == b.scheme()
                    && a.host_str() == b.host_str()
                    && a.port() == b.port()
                    && a.path().trim_end_matches('/') == b.path().trim_end_matches('/')
                    && a.query() == b.query()
            });
        if !same_url {
            let _ = client.call("Page.navigate", json!({ "url": url }))?;
            std::thread::sleep(Duration::from_millis(250));
        }
        let load_deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < load_deadline {
            let ready = client
                .call(
                    "Runtime.evaluate",
                    json!({ "expression": "document.readyState", "returnByValue": true }),
                )
                .ok()
                .and_then(|r| r.pointer("/result/value").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            if ready == "complete" {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    if spec.wait_ms > 0 {
        std::thread::sleep(Duration::from_millis(spec.wait_ms));
    }

    let meta = client
        .call(
            "Runtime.evaluate",
            json!({
                "expression": "({ title: document.title || '', url: location.href || '' })",
                "returnByValue": true
            }),
        )
        .ok()
        .and_then(|r| r.pointer("/result/value").cloned())
        .unwrap_or_else(|| json!({ "title": "", "url": "" }));
    let final_url = meta.get("url").and_then(Value::as_str).unwrap_or_default();
    let final_title = meta.get("title").and_then(Value::as_str).unwrap_or_default();

    if let Some(gate) = classify_gate(final_url, final_title)
        && !spec.allow_gate_screenshot
    {
        return Ok(json!({
            "schema_version": 1,
            "ok": false,
            "status": "human_verification_required",
            "gate": gate,
            "url": final_url,
            "title": final_title,
            "message": "Page de vérification humaine ou de connexion détectée : aucune capture ni interaction automatisée n’a été effectuée.",
        }));
    }

    let mut out = json!({
        "schema_version": 1,
        "ok": true,
        "status": "ready",
        "url": final_url,
        "title": final_title,
    });

    if let Some(expr) = spec.eval_expr {
        let eval = client.call(
            "Runtime.evaluate",
            json!({
                "expression": expr,
                "returnByValue": true,
                "awaitPromise": true
            }),
        )?;
        out["value"] = eval
            .pointer("/result/value")
            .cloned()
            .unwrap_or(Value::Null);
    }

    if let Some(dest) = spec.screenshot_out {
        let _ = client.call(
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": CAPTURE_VIEWPORT_W,
                "height": CAPTURE_VIEWPORT_H,
                "deviceScaleFactor": 1,
                "mobile": false
            }),
        );
        std::thread::sleep(Duration::from_millis(220));
        if let Some(target_js) = spec.measure_target_js {
            let measured = client
                .call(
                    "Runtime.evaluate",
                    json!({ "expression": target_js, "returnByValue": true }),
                )
                .ok()
                .and_then(|r| r.pointer("/result/value").cloned())
                .unwrap_or(Value::Null);
            out["targetMeasure"] = measured;
            std::thread::sleep(Duration::from_millis(120));
        }
        let shot_res = client.call("Page.captureScreenshot", json!({ "format": "png" }));
        let _ = client.call("Emulation.clearDeviceMetricsOverride", json!({}));
        let shot = shot_res?;
        let b64 = shot
            .get("data")
            .and_then(Value::as_str)
            .ok_or("Réponse Page.captureScreenshot vide.")?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| format!("Décodage PNG base64 échoué : {e}"))?;
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Création dossier {} échouée : {e}", parent.display()))?;
        }
        std::fs::write(dest, &bytes)
            .map_err(|e| format!("Écriture PNG {} échouée : {e}", dest.display()))?;
        out["screenshot"] = json!(dest.to_string_lossy());
        out["bytes"] = json!(bytes.len());
    }

    Ok(out)
}

#[cfg(not(windows))]
fn connect_and_run_cdp(_ws_url: &str, _spec: &CdpActionSpec<'_>) -> Result<Value, String> {
    Err("Le pilotage CDP direct du navigateur CEF n’est disponible que sous Windows.".to_owned())
}

fn pick_target_ws(ensured: &Value, wanted_id: Option<&str>) -> Result<(String, String), String> {
    let targets = ensured
        .get("targets")
        .and_then(Value::as_array)
        .ok_or("Aucun onglet CEF disponible.")?;
    let chosen = if let Some(id) = wanted_id {
        targets
            .iter()
            .find(|t| t.get("id").and_then(Value::as_str) == Some(id))
            .ok_or_else(|| format!("Onglet CEF introuvable : {id}"))?
    } else {
        ensured
            .get("active_target")
            .filter(|v| !v.is_null())
            .or_else(|| targets.first())
            .ok_or("Aucun onglet CEF actif.")?
    };
    let tid = chosen
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let ws = chosen
        .get("webSocketDebuggerUrl")
        .and_then(Value::as_str)
        .ok_or("Onglet CEF sans webSocketDebuggerUrl.")?
        .to_owned();
    Ok((tid, ws))
}

fn is_transient_cdp_error(err: &str) -> bool {
    err.contains("Connexion au navigateur refusée.")
        || err.contains("Le navigateur ne répond pas au contrôle local.")
        || err.contains("Le contrôle du navigateur a été fermé.")
        || err.contains("Le navigateur a interrompu le contrôle local.")
}

fn execute_cdp_action(
    initial_ensured: &Value,
    wanted_target_id: Option<&str>,
    spec: &CdpActionSpec<'_>,
) -> Result<Value, String> {
    let retry_deadline = Instant::now() + Duration::from_secs(5);
    let (mut tid, mut ws) = pick_target_ws(initial_ensured, wanted_target_id)?;
    loop {
        match connect_and_run_cdp(&ws, spec) {
            Ok(mut res) => {
                res["target_id"] = json!(tid);
                return Ok(res);
            }
            Err(err) if is_transient_cdp_error(&err) && Instant::now() < retry_deadline => {
                std::thread::sleep(Duration::from_millis(250));
                if let Ok(surface) = surface_entry("chrome_sites")
                    && let Some(ep) = surface.get("endpoint").and_then(Value::as_str)
                    && let Ok(pages) = fetch_cdp_pages(ep)
                {
                    let pages = retry_targets(pages, initial_ensured);
                    if pages.is_empty() {
                        continue;
                    }
                    let matched = spec
                        .target_url
                        .and_then(|u| pages.iter().find(|t| target_matches_host(t, u)))
                        .cloned();
                    let refreshed = json!({
                        "targets": pages,
                        "active_target": matched,
                    });
                    if let Ok((new_tid, new_ws)) = pick_target_ws(&refreshed, wanted_target_id) {
                        tid = new_tid;
                        ws = new_ws;
                    }
                }
            }
            Err(err) => return Err(err),
        }
    }
}

/// Une reprise reste dans la session demandée : seules ses pages déjà vérifiées comptent.
fn retry_targets(pages: Vec<Value>, ensured: &Value) -> Vec<Value> {
    if ensured["browser_session_id"].is_null() {
        return pages;
    }
    let verified = ensured["targets"].as_array().map(Vec::as_slice).unwrap_or_default();
    pages
        .into_iter()
        .filter(|page| verified.iter().any(|known| known["id"] == page["id"]))
        .collect()
}

fn cmd_open(args: &[String]) -> Result<Value, String> {
    let Some(raw_url) = args.first() else {
        return Err("Usage : browser open <url> [--session <profil>] [--wait-ms <ms>] [--screenshot <out.png>] [--reveal] [--allow-gate-screenshot] [--timeout-ms <ms>]".to_owned());
    };
    let url = validate_http_url(raw_url)?;
    let mut opts = EnsureOpts {
        url: Some(url.clone()),
        timeout_ms: DEFAULT_TIMEOUT_MS,
        ..Default::default()
    };
    let mut wait_ms = DEFAULT_WAIT_MS;
    let mut screenshot_out: Option<PathBuf> = None;
    let mut allow_gate = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--session" | "--browser-profile" => {
                opts.session = Some(args.get(i + 1).ok_or("Valeur manquante après --session.")?.clone());
                i += 2;
            }
            "--wait-ms" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --wait-ms.")?;
                wait_ms = parse_u64_range(raw, "--wait-ms", 0, MAX_WAIT_MS)?;
                i += 2;
            }
            "--screenshot" | "--out" => {
                let raw = args.get(i + 1).ok_or("Chemin manquant après --screenshot.")?;
                screenshot_out = Some(PathBuf::from(raw));
                i += 2;
            }
            "--reveal" => {
                opts.reveal = true;
                i += 1;
            }
            "--allow-gate-screenshot" => {
                allow_gate = true;
                i += 1;
            }
            "--timeout-ms" => {
                let raw = args.get(i + 1).ok_or("Valeur manquante après --timeout-ms.")?;
                opts.timeout_ms = parse_u64_range(raw, "--timeout-ms", MIN_TIMEOUT_MS, MAX_TIMEOUT_MS)?;
                i += 2;
            }
            other => return Err(format!("Option inconnue pour browser open : {other}")),
        }
    }
    let ensured = run_ensure(&opts)?;
    if ensured.get("ok") != Some(&Value::Bool(true)) {
        return Ok(ensured);
    }
    let spec = CdpActionSpec {
        target_url: Some(&url),
        wait_ms,
        screenshot_out: screenshot_out.as_deref(),
        eval_expr: None,
        measure_target_js: None,
        allow_gate_screenshot: allow_gate,
    };
    let mut res = execute_cdp_action(&ensured, None, &spec)?;
    res["action_taken"] = ensured.get("action_taken").cloned().unwrap_or(Value::Null);
    Ok(res)
}

fn cmd_screenshot(args: &[String]) -> Result<Value, String> {
    let Some(out_raw) = args.first() else {
        return Err("Usage : browser screenshot <out.png> [--url <url>] [--session <profil> [--background]] [--target-id <id>] [--wait-ms <ms>]".to_owned());
    };
    let out_path = PathBuf::from(out_raw);
    let mut url: Option<String> = None;
    let mut session: Option<String> = None;
    let mut background = false;
    let mut target_id: Option<String> = None;
    let mut wait_ms = 500u64;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--url" => {
                url = Some(validate_http_url(args.get(i + 1).ok_or("Valeur manquante après --url.")?)?);
                i += 2;
            }
            "--session" | "--browser-profile" => {
                session = Some(args.get(i + 1).ok_or("Valeur manquante après --session.")?.clone());
                i += 2;
            }
            "--background" => {
                background = true;
                i += 1;
            }
            "--target-id" => {
                target_id = Some(args.get(i + 1).ok_or("Valeur manquante après --target-id.")?.clone());
                i += 2;
            }
            "--wait-ms" => {
                wait_ms = parse_u64_range(args.get(i + 1).ok_or("Valeur manquante après --wait-ms.")?, "--wait-ms", 0, MAX_WAIT_MS)?;
                i += 2;
            }
            other => return Err(format!("Option inconnue pour browser screenshot : {other}")),
        }
    }
    let ensured = run_ensure(&EnsureOpts {
        url: url.clone(),
        session,
        background,
        timeout_ms: DEFAULT_TIMEOUT_MS,
        ..Default::default()
    })?;
    if ensured.get("ok") != Some(&Value::Bool(true)) {
        return Ok(ensured);
    }
    let spec = CdpActionSpec {
        target_url: url.as_deref(),
        wait_ms,
        screenshot_out: Some(&out_path),
        eval_expr: None,
        measure_target_js: None,
        allow_gate_screenshot: false,
    };
    execute_cdp_action(&ensured, target_id.as_deref(), &spec)
}

fn cmd_capture_target(args: &[String]) -> Result<Value, String> {
    let opts = parse_capture_target_opts(args)?;
    let ensured = run_ensure(&EnsureOpts {
        url: opts.url.clone(),
        session: opts.session.clone(),
        background: opts.background,
        timeout_ms: DEFAULT_TIMEOUT_MS,
        ..Default::default()
    })?;
    if ensured.get("ok") != Some(&Value::Bool(true)) {
        return Ok(ensured);
    }

    let measure_js = if opts.selector.is_some() || opts.text.is_some() {
        Some(build_target_rect_js(
            opts.selector.as_deref(),
            opts.text.as_deref(),
            opts.exact,
            opts.index,
            opts.pad_px,
            opts.scroll,
        )?)
    } else {
        None
    };

    let spec = CdpActionSpec {
        target_url: opts.url.as_deref(),
        wait_ms: opts.wait_ms,
        screenshot_out: Some(&opts.out_path),
        eval_expr: None,
        measure_target_js: measure_js.as_deref(),
        allow_gate_screenshot: opts.allow_gate,
    };
    let mut res = execute_cdp_action(&ensured, opts.target_id.as_deref(), &spec)?;
    if res.get("ok") != Some(&Value::Bool(true)) {
        return Ok(res);
    }

    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (captured_at, captured_date) = utc_date_strings(now_secs);
    let target_rect = res
        .pointer("/targetMeasure/targetRectPx")
        .filter(|v| !v.is_null())
        .cloned();
    let matched_text = res
        .pointer("/targetMeasure/matchedText")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let found = res
        .pointer("/targetMeasure/found")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let label = opts.label.clone().unwrap_or_else(|| {
        res.get("title")
            .and_then(Value::as_str)
            .unwrap_or("Capture UI")
            .to_owned()
    });

    let meta_path = companion_meta_path_for(&opts.out_path);
    let meta_payload = json!({
        "schemaVersion": 1,
        "imagePath": opts.out_path.to_string_lossy().to_string(),
        "url": res.get("url").cloned().unwrap_or(Value::Null),
        "title": res.get("title").cloned().unwrap_or(Value::Null),
        "label": label,
        "capturedAt": captured_at,
        "capturedDate": captured_date,
        "viewport": { "width": CAPTURE_VIEWPORT_W, "height": CAPTURE_VIEWPORT_H },
        "selector": opts.selector,
        "textQuery": opts.text,
        "exact": opts.exact,
        "index": opts.index,
        "targetFound": found,
        "matchedText": matched_text,
        "targetRectPx": target_rect,
    });
    let serialized = serde_json::to_string_pretty(&meta_payload)
        .map_err(|e| format!("Sérialisation meta.json impossible : {e}"))?;
    std::fs::write(&meta_path, format!("{serialized}\n").as_bytes())
        .map_err(|e| format!("Écriture {} échouée : {e}", meta_path.display()))?;

    res["metaPath"] = json!(meta_path.to_string_lossy().to_string());
    res["capturedDate"] = json!(captured_date);
    res["targetFound"] = json!(found);
    res["targetRectPx"] = meta_payload["targetRectPx"].clone();
    Ok(res)
}

fn cmd_eval(args: &[String]) -> Result<Value, String> {
    let Some(expr) = args.first() else {
        return Err("Usage : browser eval <expression> [--url <url>] [--session <profil> [--background]] [--target-id <id>]".to_owned());
    };
    let mut url: Option<String> = None;
    let mut session: Option<String> = None;
    let mut background = false;
    let mut target_id: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--url" => {
                url = Some(validate_http_url(args.get(i + 1).ok_or("Valeur manquante après --url.")?)?);
                i += 2;
            }
            "--session" | "--browser-profile" => {
                session = Some(args.get(i + 1).ok_or("Valeur manquante après --session.")?.clone());
                i += 2;
            }
            "--background" => {
                background = true;
                i += 1;
            }
            "--target-id" => {
                target_id = Some(args.get(i + 1).ok_or("Valeur manquante après --target-id.")?.clone());
                i += 2;
            }
            other => return Err(format!("Option inconnue pour browser eval : {other}")),
        }
    }
    let ensured = run_ensure(&EnsureOpts {
        url: url.clone(),
        session,
        background,
        timeout_ms: DEFAULT_TIMEOUT_MS,
        ..Default::default()
    })?;
    if ensured.get("ok") != Some(&Value::Bool(true)) {
        return Ok(ensured);
    }
    let spec = CdpActionSpec {
        target_url: url.as_deref(),
        wait_ms: 200,
        screenshot_out: None,
        eval_expr: Some(expr),
        measure_target_js: None,
        allow_gate_screenshot: false,
    };
    execute_cdp_action(&ensured, target_id.as_deref(), &spec)
}

/// Les cibles CDP ne disent pas à quelle session elles appartiennent : seul l’état du
/// Navigateur fait foi. Une cible qu’il ne connaît pas encore est écartée.
pub(crate) fn targets_in_session(
    targets: Vec<Value>,
    profile_id: &str,
    state: &Value,
) -> Vec<Value> {
    let pages = state
        .pointer("/browser/pages")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    targets
        .into_iter()
        .filter(|target| {
            target["id"].is_string()
                && pages.iter().any(|page| {
                    page["targetId"] == target["id"]
                        && page["sessionId"].as_str() == Some(profile_id)
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_cli_validates_http_urls_and_rejects_file_or_credentials() {
        assert_eq!(
            validate_http_url("https://zapier.com/pricing").unwrap(),
            "https://zapier.com/pricing"
        );
        assert!(validate_http_url("file:///C:/temp/a.html").is_err());
        assert!(validate_http_url("https://user:pass@example.com/").is_err());
        assert!(validate_http_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn browser_cli_parses_ensure_options_including_restart_and_rejects_bad_timeout() {
        let args = vec![
            "--url".into(),
            "https://n8n.io/pricing".into(),
            "--session".into(),
            "Personnel".into(),
            "--reveal".into(),
            "--force".into(),
            "--restart".into(),
            "--timeout-ms".into(),
            "45000".into(),
        ];
        let parsed = parse_ensure_opts(&args).unwrap();
        assert_eq!(parsed.url.as_deref(), Some("https://n8n.io/pricing"));
        assert_eq!(parsed.session.as_deref(), Some("Personnel"));
        assert!(parsed.reveal);
        assert!(parsed.force);
        assert!(parsed.restart);
        assert_eq!(parsed.timeout_ms, 45_000);

        let bad = vec!["--timeout-ms".into(), "500".into()];
        assert!(parse_ensure_opts(&bad).is_err());
    }

    #[test]
    fn force_restart_filter_excludes_current_pid_and_unrelated_paths() {
        let rows = vec![
            json!({
                "ProcessId": 1000,
                "Name": "track-content-desktop.exe",
                "ExecutablePath": "C:\\Users\\kevin\\Allproject\\track_content\\backend\\desktop\\target\\debug\\track-content-desktop.exe"
            }),
            json!({
                "ProcessId": 2000,
                "Name": "track-content-browser.exe",
                "ExecutablePath": "C:\\Users\\kevin\\Allproject\\track_content\\backend\\desktop\\runtime\\cef\\154.0.34\\track-content-browser.exe"
            }),
            json!({
                "ProcessId": 3000,
                "Name": "track-content-desktop.exe",
                "ExecutablePath": "C:\\Program Files\\OtherApp\\track-content-desktop.exe"
            }),
            json!({
                "ProcessId": 4000,
                "Name": "chrome.exe",
                "ExecutablePath": "C:\\Users\\kevin\\Allproject\\track_content\\chrome.exe"
            }),
        ];
        let filtered = filter_restartable_processes(&rows, 1000, None);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].pid, 2000);
        assert_eq!(filtered[0].name, "track-content-browser.exe");
    }

    #[test]
    fn browser_cli_detects_google_login_and_cloudflare_challenge_gates() {
        let state = json!({
            "browser": {
                "activePageId": 2,
                "pages": [
                    { "id": 1, "url": "https://n8n.io/pricing", "title": "Pricing - n8n" },
                    { "id": 2, "url": "https://www.make.com/en/pricing", "title": "Performing security verification" }
                ]
            }
        });
        assert_eq!(active_human_gate_from_state(&state), Some("security_challenge"));

        let login_state = json!({
            "browser": {
                "activePageId": 1,
                "pages": [
                    { "id": 1, "url": "https://accounts.google.com/v3/signin", "title": "Connexion" }
                ]
            }
        });
        assert_eq!(active_human_gate_from_state(&login_state), Some("google_login"));

        let clean_state = json!({
            "browser": {
                "activePageId": 1,
                "pages": [
                    { "id": 1, "url": "https://zapier.com/pricing", "title": "Plans and pricing" }
                ]
            }
        });
        assert_eq!(active_human_gate_from_state(&clean_state), None);
    }

    #[test]
    fn browser_cli_parses_capture_target_options_including_exact_and_index() {
        let args = vec![
            "medias/00000020/01_sources/ui_captures/n8n_pricing.png".into(),
            "--url".into(),
            "https://n8n.io/pricing".into(),
            "--text".into(),
            "50".into(),
            "--exact".into(),
            "--index".into(),
            "1".into(),
            "--label".into(),
            "n8n Pro · 50 €".into(),
            "--pad-px".into(),
            "18".into(),
        ];
        let parsed = parse_capture_target_opts(&args).unwrap();
        assert_eq!(parsed.text.as_deref(), Some("50"));
        assert!(parsed.exact);
        assert_eq!(parsed.index, 1);
        assert_eq!(parsed.pad_px, 18);
        assert!(parsed.scroll);

        let meta = companion_meta_path_for(&parsed.out_path);
        assert_eq!(
            meta.to_string_lossy().replace('\\', "/"),
            "medias/00000020/01_sources/ui_captures/n8n_pricing.meta.json"
        );

        let js = build_target_rect_js(None, Some("50"), true, 1, 18, true).unwrap();
        assert!(js.contains("boundaryRe"));
        assert!(js.contains("exactOnly = true"));
        assert!(js.contains("wantedIndex = 1"));

        let (iso, fr) = utc_date_strings(1_797_979_200);
        assert!(iso.starts_with("2026-12-22T"));
        assert_eq!(fr, "22.12.2026");
    }

    #[test]
    fn a_requested_session_is_used_exactly_or_refused() {
        let state = json!({ "browser": { "sessions": [
            { "id": "default", "name": "Personnel" },
            { "id": "5f0c", "name": "Labo TikTok" }
        ] } });
        for name in ["labo tiktok", " 5F0C "] {
            assert_eq!(resolve_profile_id(&state, name), Ok(Some("5f0c".to_owned())));
        }
        assert!(resolve_profile_id(&state, "Autre").unwrap_err().starts_with("SESSION_NOT_FOUND"));
        assert!(resolve_profile_id(&state, " ").is_err());
        assert_eq!(resolve_profile_id(&json!({}), "Labo TikTok"), Ok(None), "liste pas encore chargée");
    }

    #[test]
    fn a_refusal_keeps_the_reason_given_by_the_desktop() {
        let refused = json!({ "status": "failed", "result": {
            "ok": false, "error": "MANUAL_SESSION_ACTIVE: Le Navigateur est utilisé à la main."
        } });
        assert!(refusal_message(&refused).starts_with("MANUAL_SESSION_ACTIVE"));
        let detailed = json!({ "result": { "error": { "message": "Motif détaillé" } } });
        assert_eq!(refusal_message(&detailed), "Motif détaillé");
        assert_eq!(refusal_message(&json!({})), "La commande navigateur Desktop a échoué.");
    }

    #[test]
    fn the_opened_page_is_never_an_older_tab_of_the_session() {
        let state = |locked: bool, pages: Value| {
            json!({ "browser": { "tabsLocked": locked, "pages": pages } })
        };
        let page = |id: i32, session: &str, target: &str| {
            json!({ "id": id, "sessionId": session, "targetId": target })
        };
        let tabs = json!([page(1, "default", "A"), page(2, "5f0c", "B"), page(3, "5f0c", "C")]);
        let known = [json!(1), json!(2)];

        assert_eq!(opened_target_id(&state(false, tabs.clone()), "5f0c", &known), Some("C"));
        assert_eq!(
            opened_target_id(&state(false, tabs.clone()), "5f0c", &[]),
            Some("C"),
            "moteur redémarré : la page demandée est rouverte en dernier"
        );
        assert_eq!(opened_target_id(&state(true, tabs.clone()), "5f0c", &[]), None);
        assert_eq!(opened_target_id(&state(false, tabs), "default", &known), None);
        let loading = json!([page(2, "5f0c", "B"), { "id": 3, "sessionId": "5f0c", "targetId": null }]);
        assert_eq!(opened_target_id(&state(false, loading), "5f0c", &known), None);
        assert_eq!(opened_target_id(&json!({}), "5f0c", &[]), None);
    }

    #[test]
    fn a_retry_never_moves_to_a_page_of_another_session() {
        let pages = || vec![json!({ "id": "A" }), json!({ "id": "B" })];
        let isolated = json!({ "browser_session_id": "5f0c", "targets": [{ "id": "B" }] });
        assert_eq!(retry_targets(pages(), &isolated), [json!({ "id": "B" })]);
        let free = json!({ "browser_session_id": null, "targets": [{ "id": "B" }] });
        assert_eq!(retry_targets(pages(), &free).len(), 2);
        assert!(parse_ensure_opts(&["--background".to_owned()]).unwrap().background);
    }
}
