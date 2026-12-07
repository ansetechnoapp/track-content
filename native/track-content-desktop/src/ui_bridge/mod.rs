//! Embedded local HTTP/1.1 + WebSocket bridge serving UI v2 assets, secure media streaming, and Rust RPC.

pub mod handlers;
pub mod drive;
pub mod home;
pub mod browser;
pub mod hyperframes;
pub mod protocol;
pub mod studio_audio;
pub mod render_controller;
pub mod studio_assets;
pub mod studio_comparison;
pub mod studio_data;
pub mod studio_silence;
pub mod studio_rhythm;
pub mod studio_text_audio;
pub mod studio_timeline_ops;
pub mod studio_visuals;
pub mod studio_frame_review;
pub mod studio_motion_ops;
pub mod studio_video_review;
pub mod workspace_data;
pub mod motion;
pub mod production;
pub mod scripts;
pub mod ws;
#[cfg(test)]
mod parity_contract_tests;

// Alias de compatibilité interne pour les anciens chemins historiques.

use handlers::BridgeContext;
use protocol::{PushEvent, RpcRequest, RpcResponse, WindowCommand};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
};
use std::thread;
use std::time::Duration;
use ws::EventHub;
use browser::{BrowserUiCommand, SharedBrowserHostState};
use hyperframes::SharedHyperframesHostState;

const EMBEDDED_INDEX_HTML: &str = include_str!("../../resources/ui-v2/dist/index.html");
const MAX_MEDIA_CHUNK_BYTES: u64 = 4 * 1024 * 1024;
const MAX_DROPPED_MEDIA_BYTES: u64 = 512 * 1024 * 1024;

pub struct UiBridgeServer {
    pub port: u16,
    pub token: String,
    context: Arc<BridgeContext>,
    window_rx: Receiver<WindowCommand>,
    browser_rx: Receiver<BrowserUiCommand>,
    browser_state: SharedBrowserHostState,
    hyperframes_state: SharedHyperframesHostState,
    shutdown: Arc<AtomicBool>,
}

impl UiBridgeServer {
    pub fn start() -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .map_err(|error| format!("Impossible de démarrer le serveur UI v2 : {error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("Configuration du socket UI v2 impossible : {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("Port local UI v2 indisponible : {error}"))?
            .port();
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let (window_tx, window_rx) = mpsc::channel();
        let (browser_tx, browser_rx) = mpsc::channel();
        let browser_state = Arc::new(Mutex::new(browser::UiV2BrowserHostState {
            snapshot: browser::initial_snapshot(),
            ..Default::default()
        }));
        let hyperframes_state = hyperframes::shared_initial_state();
        let hub = Arc::new(EventHub::default());
        let context = Arc::new(BridgeContext::with_hub(
            window_tx,
            browser_tx,
            port,
            Arc::clone(&hub),
            Arc::clone(&browser_state),
            Arc::clone(&hyperframes_state),
        ));
        let shutdown = Arc::new(AtomicBool::new(false));
        let dist_root = discover_ui_dist_root();

        let accept_token = token.clone();
        let accept_context = Arc::clone(&context);
        let accept_shutdown = Arc::clone(&shutdown);
        thread::Builder::new()
            .name("ui-v2-bridge-accept".to_owned())
            .spawn(move || {
                accept_loop(
                    listener,
                    accept_token,
                    accept_context,
                    hub,
                    dist_root,
                    accept_shutdown,
                );
            })
            .map_err(|error| format!("Impossible de lancer le thread UI v2 : {error}"))?;

        Ok(Self {
            port,
            token,
            context,
            window_rx,
            browser_rx,
            browser_state,
            hyperframes_state,
            shutdown,
        })
    }

    pub fn entry_url(&self, dev_url: Option<&str>) -> String {
        let ws_url = format!("ws://127.0.0.1:{}/ws", self.port);
        let http_api = format!("http://127.0.0.1:{}/api/rpc", self.port);
        let base = dev_url
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("http://127.0.0.1:{}/", self.port));
        let separator = if base.contains('?') { '&' } else { '?' };
        format!(
            "{base}{separator}token={}&ws={}&rpc={}",
            self.token, ws_url, http_api
        )
    }

    pub fn active_project_id(&self) -> String {
        self.context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active_project_id
            .clone()
    }

    pub fn active_screen(&self) -> String {
        self.context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active_screen
            .clone()
    }

    pub fn drain_window_commands(&self) -> Vec<WindowCommand> {
        self.window_rx.try_iter().collect()
    }

    pub fn drain_browser_commands(&self) -> Vec<BrowserUiCommand> {
        self.browser_rx.try_iter().collect()
    }

    pub fn update_browser_snapshot(&self, snapshot: serde_json::Value) {
        let mut state = self
            .browser_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.snapshot = snapshot;
    }

    pub fn browser_viewport_request(&self) -> browser::BrowserViewportRequest {
        self.browser_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .viewport
            .clone()
    }

    pub fn hyperframes_state(&self) -> SharedHyperframesHostState {
        Arc::clone(&self.hyperframes_state)
    }
}

impl Drop for UiBridgeServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
    }
}

fn discover_ui_dist_root() -> Option<PathBuf> {
    if let Ok(executable) = std::env::current_exe() {
        for ancestor in executable.ancestors() {
            let candidate = ancestor.join("resources/ui-v2/dist");
            if candidate.join("index.html").is_file() {
                return Some(candidate);
            }
        }
    }
    let manifest_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/ui-v2/dist");
    if manifest_candidate.join("index.html").is_file() {
        return Some(manifest_candidate);
    }
    None
}

fn accept_loop(
    listener: TcpListener,
    token: String,
    context: Arc<BridgeContext>,
    hub: Arc<EventHub>,
    dist_root: Option<PathBuf>,
    shutdown: Arc<AtomicBool>,
) {
    while !shutdown.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, _)) => {
                let conn_token = token.clone();
                let conn_context = Arc::clone(&context);
                let conn_hub = Arc::clone(&hub);
                let conn_dist = dist_root.clone();
                let conn_shutdown = Arc::clone(&shutdown);
                let _ = thread::Builder::new()
                    .name("ui-v2-bridge-conn".to_owned())
                    .spawn(move || {
                        handle_connection(
                            stream,
                            &conn_token,
                            conn_context,
                            conn_hub,
                            conn_dist.as_deref(),
                            conn_shutdown,
                        );
                    });
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

fn handle_connection(
    stream: TcpStream,
    expected_token: &str,
    context: Arc<BridgeContext>,
    hub: Arc<EventHub>,
    dist_root: Option<&Path>,
    shutdown: Arc<AtomicBool>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0];
    let target = parts[1];

    let mut content_length: u64 = 0;
    let mut upgrade_ws = false;
    let mut header_token = String::new();
    let mut range_header = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            let name_lower = name.trim().to_ascii_lowercase();
            let val = value.trim();
            if name_lower == "content-length" {
                content_length = val.parse().unwrap_or(0);
            } else if name_lower == "upgrade" && val.eq_ignore_ascii_case("websocket") {
                upgrade_ws = true;
            } else if name_lower == "x-ui-token" {
                header_token = val.to_owned();
            } else if name_lower == "range" {
                range_header = val.to_owned();
            }
        }
    }

    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query_token = query_param(query, "token").unwrap_or_default();

    if upgrade_ws && path == "/ws" {
        if query_token != expected_token {
            let mut out = stream;
            let _ = write_http_response(
                &mut out,
                403,
                "Forbidden",
                "text/plain; charset=utf-8",
                b"Invalid session token",
            );
            return;
        }
        ws::serve_websocket(stream, context, hub, shutdown);
        return;
    }

    let mut out = stream;
    if method == "OPTIONS" {
        let _ = write_http_response(&mut out, 204, "No Content", "text/plain", b"");
        return;
    }

    if path == "/api/health" {
        let _ = write_http_response(
            &mut out,
            200,
            "OK",
            "application/json; charset=utf-8",
            br#"{"ok":true,"protocol":1}"#,
        );
        return;
    }

    if method == "GET" && path == "/api/media" {
        if header_token != expected_token && query_token != expected_token {
            let _ = write_http_response(
                &mut out,
                403,
                "Forbidden",
                "text/plain; charset=utf-8",
                b"Invalid session token",
            );
            return;
        }
        let raw_media_path = query_param(query, "path").unwrap_or_default();
        serve_local_media(&mut out, &raw_media_path, &range_header);
        return;
    }

    if method == "POST" && path == "/api/media-drop" {
        if header_token != expected_token && query_token != expected_token {
            let _ = write_http_response(
                &mut out,
                403,
                "Forbidden",
                "application/json; charset=utf-8",
                br#"{"ok":false,"error":{"code":"forbidden","message":"Jeton invalide"}}"#,
            );
            return;
        }
        handle_media_drop_upload(&mut reader, &mut out, query, content_length, &hub);
        return;
    }

    if method == "POST" && path == "/api/rpc" {
        if header_token != expected_token && query_token != expected_token {
            let _ = write_http_response(
                &mut out,
                403,
                "Forbidden",
                "application/json; charset=utf-8",
                br#"{"ok":false,"error":{"code":"forbidden","message":"Jeton invalide"}}"#,
            );
            return;
        }
        if content_length > 2 * 1024 * 1024 {
            let _ = write_http_response(
                &mut out,
                413,
                "Payload Too Large",
                "application/json; charset=utf-8",
                r#"{"ok":false,"error":{"code":"too_large","message":"Requête trop volumineuse"}}"#
                    .as_bytes(),
            );
            return;
        }
        let mut body = vec![0u8; content_length as usize];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let raw = String::from_utf8_lossy(&body);
        let response_json = match serde_json::from_str::<RpcRequest>(&raw) {
            Ok(req) => {
                let (resp, events) = handlers::dispatch(&req, &context);
                for event in &events {
                    hub.broadcast(event);
                }
                serde_json::to_string(&resp).unwrap_or_default()
            }
            Err(error) => serde_json::to_string(&RpcResponse::failure(
                "",
                "invalid_json",
                format!("JSON invalide : {error}"),
            ))
            .unwrap_or_default(),
        };
        let _ = write_http_response(
            &mut out,
            200,
            "OK",
            "application/json; charset=utf-8",
            response_json.as_bytes(),
        );
        return;
    }

    if method == "GET" && (path == "/" || path == "/index.html") {
        let html = dist_root
            .and_then(|root| fs::read_to_string(root.join("index.html")).ok())
            .unwrap_or_else(|| EMBEDDED_INDEX_HTML.to_owned());
        let _ = write_http_response(
            &mut out,
            200,
            "OK",
            "text/html; charset=utf-8",
            html.as_bytes(),
        );
        return;
    }

    if method == "GET"
        && let Some(rel) = path.strip_prefix('/')
        && let Some(root) = dist_root
        && let Some(bytes) = read_safe_dist_asset(root, rel)
    {
        let mime = content_type_for_path(rel);
        let _ = write_http_response(&mut out, 200, "OK", mime, &bytes);
        return;
    }

    let _ = write_http_response(
        &mut out,
        404,
        "Not Found",
        "text/plain; charset=utf-8",
        b"Not Found",
    );
}

fn handle_media_drop_upload(
    reader: &mut BufReader<TcpStream>,
    out: &mut TcpStream,
    query: &str,
    content_length: u64,
    hub: &EventHub,
) {
    if content_length == 0 || content_length > MAX_DROPPED_MEDIA_BYTES {
        let _ = write_http_response(
            out,
            413,
            "Payload Too Large",
            "application/json; charset=utf-8",
            r#"{"ok":false,"error":{"code":"invalid_size","message":"Fichier vide ou supérieur à 512 Mo."}}"#
                .as_bytes(),
        );
        return;
    }

    let project_id = query_param(query, "projectId").unwrap_or_default();
    let composition_id = query_param(query, "compositionId").unwrap_or_default();
    let raw_filename = query_param(query, "filename").unwrap_or_else(|| "media.bin".to_owned());
    let start_us = query_param(query, "startUs")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);
    let track_id = query_param(query, "trackId").filter(|v| !v.trim().is_empty());
    let create_track = query_param(query, "createTrack")
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    let insert_on_timeline = query_param(query, "insertOnTimeline")
        .is_none_or(|v| v != "0" && !v.eq_ignore_ascii_case("false"));

    let safe_name = sanitize_drop_filename(&raw_filename);
    let temp_dir = std::env::temp_dir().join("track-content-ui-drops");
    if let Err(error) = fs::create_dir_all(&temp_dir) {
        let body = serde_json::json!({
            "ok": false,
            "error": { "code": "temp_dir_failed", "message": format!("Dossier temporaire indisponible : {error}") }
        })
        .to_string();
        let _ = write_http_response(out, 200, "OK", "application/json; charset=utf-8", body.as_bytes());
        return;
    }
    let temp_path = temp_dir.join(format!("{}_{}", uuid::Uuid::new_v4().simple(), safe_name));
    let _ = out.set_read_timeout(Some(Duration::from_secs(60)));
    let write_res = (|| -> std::io::Result<()> {
        let mut dest = File::create(&temp_path)?;
        let mut limited = reader.take(content_length);
        let copied = std::io::copy(&mut limited, &mut dest)?;
        if copied != content_length {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "Transfert interrompu avant la fin du fichier.",
            ));
        }
        dest.flush()
    })();

    if let Err(error) = write_res {
        let _ = fs::remove_file(&temp_path);
        let body = serde_json::json!({
            "ok": false,
            "error": { "code": "upload_failed", "message": format!("Lecture du fichier déposé impossible : {error}") }
        })
        .to_string();
        let _ = write_http_response(out, 200, "OK", "application/json; charset=utf-8", body.as_bytes());
        return;
    }

    let result = studio_data::handle_media_drop_import(studio_data::MediaDropImportRequest {
        project_id: &project_id,
        composition_id: &composition_id,
        temp_path: &temp_path,
        start_us,
        requested_track: track_id.as_deref(),
        create_track,
        insert_on_timeline,
    });
    let _ = fs::remove_file(&temp_path);

    let response_json = match result {
        Ok(value) => {
            if value.get("composition").is_some() {
                hub.broadcast(&PushEvent::new(
                    "studio.composition.updated",
                    serde_json::json!({
                        "projectId": project_id,
                        "composition": value["composition"]
                    }),
                ));
            }
            serde_json::json!({ "ok": true, "result": value }).to_string()
        }
        Err((code, message)) => serde_json::json!({
            "ok": false,
            "error": { "code": code, "message": message }
        })
        .to_string(),
    };
    let _ = write_http_response(
        out,
        200,
        "OK",
        "application/json; charset=utf-8",
        response_json.as_bytes(),
    );
}

fn sanitize_drop_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("media.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "media.bin".to_owned()
    } else {
        trimmed.chars().take(120).collect()
    }
}

fn serve_local_media(stream: &mut TcpStream, raw_path: &str, range_header: &str) {
    let resolved = crate::project_media_paths::resolve_existing_media_path(raw_path);
    if !resolved.is_file() || !is_allowed_ui_media_path(&resolved) {
        let _ = write_http_response(
            stream,
            404,
            "Not Found",
            "text/plain; charset=utf-8",
            b"Media not found or outside allowed root",
        );
        return;
    }
    let Ok(mut file) = File::open(&resolved) else {
        let _ = write_http_response(
            stream,
            500,
            "Internal Server Error",
            "text/plain; charset=utf-8",
            b"Cannot open media file",
        );
        return;
    };
    let Ok(meta) = file.metadata() else {
        return;
    };
    let total = meta.len();
    let mime = content_type_for_path(&resolved.to_string_lossy());

    if let Some((start, end)) = parse_byte_range(range_header, total) {
        let capped_end = end.min(start.saturating_add(MAX_MEDIA_CHUNK_BYTES - 1)).min(total - 1);
        let len = (capped_end - start + 1) as usize;
        if file.seek(SeekFrom::Start(start)).is_err() {
            return;
        }
        let mut buf = vec![0u8; len];
        if file.read_exact(&mut buf).is_err() {
            return;
        }
        let header = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{capped_end}/{total}\r\nContent-Length: {len}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: private, max-age=300\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&buf);
        let _ = stream.flush();
        return;
    }

    if total > 32 * 1024 * 1024 {
        let len = MAX_MEDIA_CHUNK_BYTES.min(total) as usize;
        let mut buf = vec![0u8; len];
        if file.read_exact(&mut buf).is_err() {
            return;
        }
        let end = len.saturating_sub(1);
        let header = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes 0-{end}/{total}\r\nContent-Length: {len}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: private, max-age=300\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&buf);
        let _ = stream.flush();
        return;
    }

    let mut buf = Vec::with_capacity(total as usize);
    if file.read_to_end(&mut buf).is_err() {
        return;
    }
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: private, max-age=300\r\nConnection: close\r\n\r\n",
        buf.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&buf);
    let _ = stream.flush();
}

fn is_allowed_ui_media_path(path: &Path) -> bool {
    if crate::project_media_paths::is_allowed_media_path(path) {
        return true;
    }
    if let Ok(canonical) = path.canonicalize()
        && let Ok(hub) = crate::worktree_runtime::templates_hub_dir()
        && let Ok(canonical_hub) = hub.canonicalize()
        && canonical.starts_with(&canonical_hub)
    {
        return true;
    }
    if let Ok(canonical) = path.canonicalize()
        && let Ok(desktop_root) = crate::desktop_data::root()
        && let Ok(studio_dir) = desktop_root.join("editing-studio").canonicalize()
        && canonical.starts_with(&studio_dir)
    {
        return true;
    }
    false
}

fn parse_byte_range(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        let start = total.saturating_sub(suffix);
        return Some((start, total - 1));
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.is_empty() {
        total - 1
    } else {
        end_s.parse::<u64>().ok()?.min(total - 1)
    };
    (start <= end).then_some((start, end))
}

fn query_param(query: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix(&prefix))
        .map(percent_decode)
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn read_safe_dist_asset(root: &Path, rel: &str) -> Option<Vec<u8>> {
    if rel.is_empty() || rel.contains("..") || rel.contains(':') || rel.contains('\\') {
        return None;
    }
    let canonical_root = root.canonicalize().ok()?;
    let candidate = canonical_root.join(rel).canonicalize().ok()?;
    if !candidate.starts_with(&canonical_root) || !candidate.is_file() {
        return None;
    }
    fs::read(candidate).ok()
}

fn content_type_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".js") || lower.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".mp4") || lower.ends_with(".m4v") {
        "video/mp4"
    } else if lower.ends_with(".mov") {
        "video/quicktime"
    } else if lower.ends_with(".mkv") {
        "video/x-matroska"
    } else if lower.ends_with(".avi") {
        "video/x-msvideo"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else if lower.ends_with(".mp3") {
        "audio/mpeg"
    } else if lower.ends_with(".wav") {
        "audio/wav"
    } else if lower.ends_with(".m4a") || lower.ends_with(".aac") {
        "audio/mp4"
    } else if lower.ends_with(".ogg") || lower.ends_with(".opus") {
        "audio/ogg"
    } else if lower.ends_with(".flac") {
        "audio/flac"
    } else {
        "application/octet-stream"
    }
}

fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, X-Ui-Token\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::protocol::{RpcRequest, WindowCommand};
    use super::{
        UiBridgeServer, handlers, parse_byte_range, percent_decode, sanitize_drop_filename,
        studio_assets, ws,
    };
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::mpsc;

    #[test]
    fn sanitize_drop_filename_strips_traversal_and_unsafe_chars() {
        assert_eq!(sanitize_drop_filename("../../rush été 01.mp4"), "rush__t__01.mp4");
        assert!(sanitize_drop_filename("C:\\Users\\demo\\clip.png").ends_with("clip.png"));
        assert_eq!(sanitize_drop_filename("..."), "media.bin");
    }

    #[test]
    fn window_command_parses_known_actions_and_rejects_unknown() {
        assert_eq!(
            WindowCommand::parse("minimize").unwrap(),
            WindowCommand::Minimize
        );
        assert_eq!(
            WindowCommand::parse("toggle_maximize").unwrap(),
            WindowCommand::ToggleMaximize
        );
        assert_eq!(
            WindowCommand::parse("enter_fullscreen").unwrap(),
            WindowCommand::SetFullscreen(true)
        );
        assert_eq!(
            WindowCommand::parse("exit_fullscreen").unwrap(),
            WindowCommand::SetFullscreen(false)
        );
        assert_eq!(WindowCommand::parse("close").unwrap(), WindowCommand::Close);
        assert_eq!(
            WindowCommand::parse("start_drag").unwrap(),
            WindowCommand::StartDrag
        );
        assert!(WindowCommand::parse("unknown_op").is_err());
    }

    #[test]
    fn rpc_dispatcher_handles_navigation_window_and_diagnostics() {
        let (tx, rx) = mpsc::channel();
        let ctx = handlers::BridgeContext::new(tx, 54321);
        let hub = ws::EventHub::default();

        let nav_req = serde_json::to_string(&json!({
            "id": "req-1",
            "method": "navigation.set_screen",
            "params": { "screen": "settings" }
        }))
        .unwrap();
        let raw_resp = ws::process_text_frame(&nav_req, &ctx, &hub);
        let parsed: serde_json::Value = serde_json::from_str(&raw_resp).unwrap();
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["result"]["activeScreen"], "settings");

        let (win_resp, _) = handlers::dispatch(
            &RpcRequest {
                id: "req-2".to_owned(),
                method: "window.command".to_owned(),
                params: json!({ "action": "minimize" }),
            },
            &ctx,
        );
        assert!(win_resp.ok);
        assert_eq!(rx.try_recv().unwrap(), WindowCommand::Minimize);

        let (diag_resp, _) = handlers::dispatch(
            &RpcRequest {
                id: "req-3".to_owned(),
                method: "system.diagnostics".to_owned(),
                params: json!({}),
            },
            &ctx,
        );
        assert!(diag_resp.ok);
        assert_eq!(diag_resp.result.unwrap()["bridgePort"], 54321);
    }

    #[test]
    fn studio_assets_catalogs_and_presets_are_exposed_cleanly() {
        let presets = studio_assets::text_presets_catalog_json();
        assert_eq!(presets.as_array().map(Vec::len), Some(6));
        assert!(studio_assets::parse_text_preset_kind("main_title").is_some());
        assert!(studio_assets::parse_text_preset_kind("highlight_yellow").is_some());
        assert!(studio_assets::parse_text_preset_kind("unknown").is_none());

        let bricks = studio_assets::load_template_bricks();
        assert!(bricks.as_array().is_some_and(|list| !list.is_empty()));

        let styles = studio_assets::load_web_styles();
        assert!(styles.is_array() || styles.is_object());

        let (tx, _rx) = mpsc::channel();
        let ctx = handlers::BridgeContext::new(tx, 54322);
        let (resp, _) = handlers::dispatch(
            &RpcRequest {
                id: "req-sourcing".to_owned(),
                method: "studio.sourcing.status".to_owned(),
                params: json!({}),
            },
            &ctx,
        );
        assert!(resp.ok);
        let result = resp.result.unwrap();
        assert!(result["pixabay"]["keySaved"].is_boolean());
        assert!(result["pexels"]["keySaved"].is_boolean());
    }

    #[test]
    fn media_range_parser_and_percent_decoder_handle_edge_cases() {
        assert_eq!(parse_byte_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_byte_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_byte_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_byte_range("bytes=1500-2000", 1000), None);
        assert_eq!(
            percent_decode("C%3A%2Fmedias%2F00000016%2Fclip%201.mp4"),
            "C:/medias/00000016/clip 1.mp4"
        );
    }

    #[test]
    fn embedded_bridge_server_serves_health_and_rejects_unauthenticated_media() {
        let server = UiBridgeServer::start().expect("start bridge server");
        let mut stream =
            TcpStream::connect(("127.0.0.1", server.port)).expect("connect bridge http");
        stream
            .write_all(b"GET /api/health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.contains("200 OK"));
        assert!(response.contains(r#""ok":true"#));

        let mut media_stream =
            TcpStream::connect(("127.0.0.1", server.port)).expect("connect media http");
        media_stream
            .write_all(
                b"GET /api/media?path=C:/secret.txt HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        let mut media_resp = String::new();
        media_stream.read_to_string(&mut media_resp).unwrap();
        assert!(media_resp.contains("403 Forbidden"));
    }
}
