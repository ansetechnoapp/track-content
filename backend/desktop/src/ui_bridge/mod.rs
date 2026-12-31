//! Embedded local HTTP/1.1 + WebSocket bridge serving UI v2 assets, secure media streaming, and Rust RPC.

pub mod active_planner;
pub mod analytics;
pub mod assisted;
pub mod autopilot;
pub mod browser;
pub mod capability_lab;
pub mod channel_plan;
pub mod channel_publish;
pub(crate) mod cli_notify;
pub mod connections;
pub mod creators_radar;
pub mod dispatch;
pub mod drive;
mod embedded_ui;
pub mod handlers;
pub mod home;
pub mod inspect;
pub mod local_chat;
pub mod memory;
pub mod motion;
pub mod niche_forge;
#[cfg(test)]
mod parity_contract_tests;
pub mod production;
pub mod protocol;
pub mod render_controller;
pub mod scripts;
pub mod studio_assets;
pub mod studio_audio;
pub mod studio_catalog;
pub mod studio_comparison;
pub mod studio_data;
pub mod studio_frame_review;
pub mod studio_frame_studio;
pub mod studio_proxies;
pub mod studio_motion_ops;
pub mod studio_rhythm;
pub mod studio_silence;
pub mod studio_stage_compose;
pub mod studio_stage_ops;
pub mod studio_storyboard;
pub mod studio_text_audio;
pub mod studio_timeline_ops;
pub mod studio_vault;
pub mod studio_video_review;
pub mod studio_visuals;
pub mod studio_voice;
pub mod studio_x4_ops;
pub mod studio_x5_ops;
pub mod studio_x6_ops;
pub mod studio_x7_ops;
pub mod vision;
pub mod workspace_data;
pub mod workspace_hub;
pub mod workspace_leases;
pub mod ws;

use browser::{BrowserUiCommand, SharedBrowserHostState};
use handlers::BridgeContext;
use protocol::{PushEvent, RpcRequest, RpcResponse, WindowCommand};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Condvar, Mutex, OnceLock,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, Receiver},
};
use std::thread;
use std::time::Duration;
use ws::EventHub;

const MAX_MEDIA_CHUNK_BYTES: u64 = 4 * 1024 * 1024;
const MAX_DROPPED_MEDIA_BYTES: u64 = 512 * 1024 * 1024;
const MAX_CONCURRENT_BRIDGE_CONNECTIONS: usize = 64;

struct ActiveConnectionGuard {
    counter: Arc<AtomicUsize>,
}

impl ActiveConnectionGuard {
    fn try_acquire(counter: &Arc<AtomicUsize>, limit: usize) -> Option<Self> {
        let mut current = counter.load(Ordering::Acquire);
        loop {
            if current >= limit {
                return None;
            }
            match counter.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Some(Self {
                        counter: Arc::clone(counter),
                    });
                }
                Err(observed) => current = observed,
            }
        }
    }
}

impl Drop for ActiveConnectionGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::Release);
    }
}

static INBOX_WATCHER_WAKE: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();

fn inbox_watcher_wake() -> &'static (Mutex<u64>, Condvar) {
    INBOX_WATCHER_WAKE.get_or_init(|| (Mutex::new(0), Condvar::new()))
}

pub(crate) fn notify_inbox_watchers() {
    let (lock, cv) = inbox_watcher_wake();
    let mut seq = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *seq = seq.wrapping_add(1);
    cv.notify_all();
}

fn wait_inbox_watcher(observed: &mut u64, timeout: Option<Duration>) {
    let (lock, cv) = inbox_watcher_wake();
    let guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *guard != *observed {
        *observed = *guard;
        return;
    }
    let next = match timeout {
        Some(dur) => cv
            .wait_timeout(guard, dur)
            .map(|(g, _)| g)
            .unwrap_or_else(|e| e.into_inner().0),
        None => cv
            .wait(guard)
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    };
    *observed = *next;
}

pub struct UiBridgeServer {
    pub port: u16,
    pub token: String,
    context: Arc<BridgeContext>,
    window_rx: Receiver<WindowCommand>,
    browser_rx: Receiver<(u64, BrowserUiCommand)>,
    browser_state: SharedBrowserHostState,
    shutdown: Arc<AtomicBool>,
    session_file: Option<PathBuf>,
}

impl UiBridgeServer {
    pub fn ui_live_state_snapshot(&self) -> serde_json::Value {
        self.context
            .ui_live_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn context_render_status(&self, project_id: &str) -> serde_json::Value {
        self.context
            .render_controller
            .cached_status_snapshot(project_id)
    }

    pub fn context_subrender_status(&self, project_id: &str) -> serde_json::Value {
        self.context
            .render_controller
            .subrender_snapshot(project_id)
    }

    pub fn context_silence_summary(&self, project_id: &str) -> serde_json::Value {
        self.context
            .silence_jobs
            .latest_summary_for_project(project_id)
    }

    pub fn start() -> Result<Self, String> {
        Self::start_with_options(true)
    }

    pub fn start_ephemeral() -> Result<Self, String> {
        Self::start_with_options(false)
    }

    fn start_with_options(write_session_file: bool) -> Result<Self, String> {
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
        let (browser_tx, browser_rx) = browser::BrowserCommandSender::channel();
        let browser_state = Arc::new(Mutex::new(browser::UiV2BrowserHostState {
            snapshot: browser::initial_snapshot(),
            ..Default::default()
        }));
        let hub = Arc::new(EventHub::default());
        let context = Arc::new(BridgeContext::with_hub(
            window_tx,
            browser_tx,
            port,
            Arc::clone(&hub),
            Arc::clone(&browser_state),
        ));
        let shutdown = Arc::new(AtomicBool::new(false));
        let dist_root = discover_ui_dist_root();

        if write_session_file {
            crate::dispatch_supervisor::supervisor::ensure_started(Some(Arc::clone(&hub)));
            spawn_vision_inbox_watcher(Arc::clone(&hub), Arc::clone(&shutdown));
            spawn_assisted_inbox_watcher(Arc::clone(&hub), Arc::clone(&shutdown));
        }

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

        let mut server = Self {
            port,
            token,
            context,
            window_rx,
            browser_rx,
            browser_state,
            shutdown,
            session_file: None,
        };
        if write_session_file {
            server.session_file =
                write_ui_v2_session_receipt(port, &server.token, &server.entry_url(None));
        }
        Ok(server)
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

    pub fn session_snapshot(&self) -> handlers::BridgeSessionState {
        self.context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn context(&self) -> Arc<handlers::BridgeContext> {
        Arc::clone(&self.context)
    }

    pub(crate) fn attach_host_wakeup(&self, wakeup: crate::host_window::HostWakeup) {
        self.context.set_host_wakeup(wakeup);
    }

    pub fn hub(&self) -> Arc<EventHub> {
        self.context
            .hub
            .as_ref()
            .expect("UiBridgeServer hub")
            .clone()
    }

    pub fn native_audio(&self) -> crate::ui_v2::native_audio_host::SharedNativeAudioHost {
        Arc::clone(&self.context.native_audio)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn take_ui_live_ack(&self, request_id: &str) -> Option<Result<serde_json::Value, String>> {
        self.context
            .ui_live_acks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(request_id)
    }

    pub fn record_live_ack(&self, request_id: String, outcome: Result<serde_json::Value, String>) {
        self.context
            .ui_live_acks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(request_id, outcome);
    }

    pub fn has_ws_clients(&self) -> bool {
        self.context
            .hub
            .as_ref()
            .is_some_and(|hub| hub.client_count() > 0)
    }

    pub fn set_agent_live_status(&self, status: serde_json::Value) {
        *self
            .context
            .agent_live_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
    }

    pub fn drain_window_commands(&self) -> Vec<WindowCommand> {
        self.window_rx.try_iter().collect()
    }

    pub fn drain_browser_commands(&self) -> Vec<(u64, BrowserUiCommand)> {
        self.browser_rx.try_iter().collect()
    }

    pub fn record_browser_command(&self, seq: u64, error: Option<String>) {
        self.context
            .browser_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .record_command(seq, error);
    }

    pub fn update_browser_snapshot(
        &self,
        snapshot: serde_json::Value,
        favicons: Arc<std::collections::HashMap<String, String>>,
    ) {
        let mut state = self
            .browser_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.snapshot = snapshot;
        state.favicons = favicons;
    }

    pub fn browser_viewport_request(&self) -> browser::BrowserViewportRequest {
        self.browser_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .viewport
            .clone()
    }
}

fn spawn_vision_inbox_watcher(hub: Arc<EventHub>, shutdown: Arc<AtomicBool>) {
    let _ = thread::Builder::new()
        .name("vision-inbox-watcher".to_owned())
        .spawn(move || {
            let mut tracker = crate::vision_missions::inbox_watcher::InboxStabilityTracker::default();
            let mut observed = 0_u64;
            while !shutdown.load(Ordering::Acquire) {
                let mut has_pending = false;
                if let Ok(mut store) = crate::vision_missions::store::VisionMissionStore::open() {
                    let _ = store.expire_stale_reservations(crate::vision_missions::now_ms());
                    let reports_dir = crate::vision_missions::default_reports_dir();
                    if let Ok(report) = crate::vision_missions::inbox_watcher::poll_vision_inbox_once(
                        &mut store,
                        &mut tracker,
                        reports_dir.as_deref(),
                        false,
                    ) {
                        for event in vision::inbox_events(&report) {
                            hub.broadcast(&event);
                        }
                    }
                    has_pending = store
                        .list_missions(None, None, None)
                        .map(|list| {
                            list.iter().any(|m| {
                                !matches!(
                                    m.state,
                                    crate::vision_missions::contract::MissionState::Accepted
                                        | crate::vision_missions::contract::MissionState::Applied
                                        | crate::vision_missions::contract::MissionState::Cancelled
                                )
                            })
                        })
                        .unwrap_or(false);
                }
                if shutdown.load(Ordering::Acquire) {
                    return;
                }
                let timeout = has_pending.then_some(Duration::from_secs(25));
                wait_inbox_watcher(&mut observed, timeout);
            }
        });
}

fn spawn_assisted_inbox_watcher(hub: Arc<EventHub>, shutdown: Arc<AtomicBool>) {
    let _ = thread::Builder::new()
        .name("assisted-inbox-watcher".to_owned())
        .spawn(move || {
            let mut tracker =
                crate::assisted_generation::inbox::AssistedInboxStabilityTracker::default();
            let mut observed = 0_u64;
            while !shutdown.load(Ordering::Acquire) {
                let mut has_pending = false;
                if let Ok(mut store) =
                    crate::assisted_generation::store::AssistedGenerationStore::open()
                {
                    has_pending = store.has_pending_jobs();
                    if has_pending
                        && let Ok(report) =
                            crate::assisted_generation::inbox::poll_assisted_inbox_once(
                                &mut store,
                                &mut tracker,
                                None,
                                None,
                                true,
                            )
                    {
                        for event in assisted::inbox_events(&report) {
                            hub.broadcast(&event);
                        }
                        has_pending = store.has_pending_jobs();
                    }
                }
                if shutdown.load(Ordering::Acquire) {
                    return;
                }
                let timeout = has_pending.then_some(Duration::from_secs(25));
                wait_inbox_watcher(&mut observed, timeout);
            }
        });
}

impl Drop for UiBridgeServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        notify_inbox_watchers();
        self.context.chat_manager.cancel_all();
        if let Some(path) = self.session_file.take() {
            crate::dispatch_supervisor::supervisor::request_shutdown();
            remove_ui_v2_session_receipt_if_owned(&path, std::process::id(), self.port);
        }
    }
}

pub fn run_bridge_only(dev_url: Option<String>) -> Result<(), String> {
    let server = UiBridgeServer::start_ephemeral()?;
    let entry_url = server.entry_url(dev_url.as_deref());
    let payload = serde_json::json!({
        "schema_version": 1,
        "ok": true,
        "pid": std::process::id(),
        "port": server.port,
        "token": server.token,
        "entry_url": entry_url,
    });
    println!("{payload}");
    let _ = std::io::stdout().flush();

    let mut stdin = std::io::stdin().lock();
    let mut buf = [0u8; 64];
    loop {
        match stdin.read(&mut buf) {
            Ok(0) => break,
            Ok(_) => continue,
            Err(_) => break,
        }
    }
    Ok(())
}

fn write_ui_v2_session_receipt(port: u16, token: &str, entry_url: &str) -> Option<PathBuf> {
    let root = crate::desktop_data::root().ok()?;
    let path = root.join("ui-v2-session.json");
    let payload = serde_json::json!({
        "schema_version": 1,
        "pid": std::process::id(),
        "port": port,
        "token": token,
        "entry_url": entry_url,
    });
    let bytes = serde_json::to_vec_pretty(&payload).ok()?;
    let _ = fs::write(&path, bytes);
    Some(path)
}

fn remove_ui_v2_session_receipt_if_owned(path: &Path, pid: u32, port: u16) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let same_pid = value.get("pid").and_then(serde_json::Value::as_u64) == Some(u64::from(pid));
    let same_port = value.get("port").and_then(serde_json::Value::as_u64) == Some(u64::from(port));
    if same_pid && same_port {
        let _ = fs::remove_file(path);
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
    let manifest_candidate =
        tc_core::ui_root::ui_root(Path::new(env!("CARGO_MANIFEST_DIR"))).join("dist");
    if manifest_candidate.join("index.html").is_file() {
        return Some(manifest_candidate);
    }
    None
}

struct OrderlyClose(TcpStream);

impl Drop for OrderlyClose {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Write);
        let _ = self.0.set_read_timeout(Some(Duration::from_millis(500)));
        let mut rest = [0_u8; 256];
        for _ in 0..8 {
            if !matches!(self.0.read(&mut rest), Ok(count) if count > 0) {
                break;
            }
        }
    }
}

fn accept_loop(
    listener: TcpListener,
    token: String,
    context: Arc<BridgeContext>,
    hub: Arc<EventHub>,
    dist_root: Option<PathBuf>,
    shutdown: Arc<AtomicBool>,
) {
    let active_connections = Arc::new(AtomicUsize::new(0));
    while !shutdown.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let Some(conn_guard) = ActiveConnectionGuard::try_acquire(
                    &active_connections,
                    MAX_CONCURRENT_BRIDGE_CONNECTIONS,
                ) else {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                    let _ = write_http_response(
                        &mut stream,
                        503,
                        "Service Unavailable",
                        "application/json; charset=utf-8",
                        r#"{"ok":false,"error":{"code":"too_many_connections","message":"Le pont local UI v2 est saturé (limite de 64 connexions simultanées atteinte)."}}"#.as_bytes(),
                    );
                    continue;
                };
                let conn_token = token.clone();
                let conn_context = Arc::clone(&context);
                let conn_hub = Arc::clone(&hub);
                let conn_dist = dist_root.clone();
                let conn_shutdown = Arc::clone(&shutdown);
                let _ = thread::Builder::new()
                    .name("ui-v2-bridge-conn".to_owned())
                    .spawn(move || {
                        let _guard = conn_guard;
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
    let mut raw_head = request_line.clone().into_bytes();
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
    let mut if_none_match = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        raw_head.extend_from_slice(line.as_bytes());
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
            } else if name_lower == "if-none-match" {
                if_none_match = val.to_owned();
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
        raw_head.extend_from_slice(reader.buffer());
        drop(reader);
        ws::serve_websocket(stream, raw_head, context, hub, shutdown);
        return;
    }

    let _orderly_close = stream.try_clone().map(OrderlyClose);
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
        serve_local_media(&mut out, &raw_media_path, &range_header, &if_none_match, &context);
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

    if method == "POST" && path == "/api/internal/notify" {
        if header_token != expected_token {
            let _ = write_http_response(
                &mut out,
                403,
                "Forbidden",
                "application/json; charset=utf-8",
                br#"{"ok":false,"error":{"code":"forbidden","message":"Jeton invalide"}}"#,
            );
            return;
        }
        if content_length > 64 * 1024 {
            let _ = write_http_response(
                &mut out,
                413,
                "Payload Too Large",
                "application/json; charset=utf-8",
                br#"{"ok":false,"error":{"code":"too_large","message":"Notification trop volumineuse"}}"#,
            );
            return;
        }
        let mut body = vec![0u8; content_length as usize];
        if reader.read_exact(&mut body).is_err() {
            let _ = write_http_response(
                &mut out,
                400,
                "Bad Request",
                "application/json; charset=utf-8",
                br#"{"ok":false,"error":{"code":"bad_request","message":"Corps de notification invalide"}}"#,
            );
            return;
        }
        if let Ok(payload) = serde_json::from_slice::<serde_json::Value>(&body) {
            let event_name = payload
                .get("event")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let deleted = payload
                .get("deleted")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let project_id = payload
                .get("projectId")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let composition_id = payload
                .get("compositionId")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();

            if matches!(
                event_name.as_str(),
                "dispatch.jobs.changed"
                    | "dispatch.summary.changed"
                    | "active_planner.updated"
                    | "autopilot.updated"
                    | "channel_plan.updated"
                    | "assisted.queue.changed"
                    | "vision.missions.changed"
                    | "workspace.leases.changed"
            ) {
                crate::dispatch_supervisor::notify_global_wake();
            }
            if matches!(
                event_name.as_str(),
                "assisted.queue.changed" | "vision.missions.changed"
            ) {
                notify_inbox_watchers();
            }

            if event_name == "studio.composition.updated"
                && !deleted
                && !project_id.trim().is_empty()
                && !composition_id.trim().is_empty()
            {
                context
                    .native_audio
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .invalidate_composition(composition_id);
                if let Ok(store) = crate::editing_studio::StudioStore::open()
                    && let Ok(Some(composition)) = store.get_composition(project_id, composition_id)
                {
                    let mut broadcast_payload = serde_json::json!({
                        "projectId": project_id,
                        "composition": composition,
                        "source": "cli",
                    });
                    if let Some(obj) = broadcast_payload.as_object_mut() {
                        if let Some(tc) = payload.get("focusTimecodeUs").and_then(serde_json::Value::as_i64) {
                            obj.insert("focusTimecodeUs".to_owned(), serde_json::json!(tc));
                        }
                        if let Some(s) = payload.get("summary").and_then(serde_json::Value::as_str) {
                            obj.insert("summary".to_owned(), serde_json::json!(s));
                        }
                        if let Some(a) = payload.get("agentLabel").and_then(serde_json::Value::as_str) {
                            obj.insert("agentLabel".to_owned(), serde_json::json!(a));
                        }
                        if let Some(ids) = payload.get("affectedClipIds").filter(|ids| ids.is_array()) {
                            obj.insert("affectedClipIds".to_owned(), ids.clone());
                        }
                    }
                    hub.broadcast(&protocol::PushEvent::new(
                        "studio.composition.updated",
                        broadcast_payload,
                    ));
                }
            } else if !event_name.trim().is_empty() {
                hub.broadcast(&protocol::PushEvent::new(&event_name, payload));
            }
        }
        let _ = write_http_response(
            &mut out,
            200,
            "OK",
            "application/json; charset=utf-8",
            br#"{"ok":true}"#,
        );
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
        let bytes = dist_root
            .and_then(|root| fs::read(root.join("index.html")).ok())
            .unwrap_or_else(|| embedded_ui::index_html().to_vec());
        let _ = write_http_response_with_cache(
            &mut out,
            200,
            "OK",
            "text/html; charset=utf-8",
            "no-cache",
            &bytes,
        );
        return;
    }

    if method == "GET"
        && let Some(rel) = path.strip_prefix('/')
        && let Some(bytes) = dist_root
            .and_then(|root| embedded_ui::read_safe_dist_asset(root, rel))
            .or_else(|| embedded_ui::asset(rel).map(|bytes| bytes.to_vec()))
    {
        let mime = embedded_ui::content_type_for_path(rel);
        let cache_control = embedded_ui::cache_control_for_asset(rel);
        let _ = write_http_response_with_cache(&mut out, 200, "OK", mime, cache_control, &bytes);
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
        let _ = write_http_response(
            out,
            200,
            "OK",
            "application/json; charset=utf-8",
            body.as_bytes(),
        );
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
        let _ = write_http_response(
            out,
            200,
            "OK",
            "application/json; charset=utf-8",
            body.as_bytes(),
        );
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

fn serve_local_media(
    stream: &mut TcpStream,
    raw_path: &str,
    range_header: &str,
    if_none_match: &str,
    context: &BridgeContext,
) {
    let resolved = crate::project_media_paths::resolve_existing_media_path(raw_path);
    if !resolved.is_file() || !is_allowed_ui_media_path(&resolved, context) {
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
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let etag = format!("W/\"{total}-{mtime_ns}\"");
    if range_header.trim().is_empty()
        && !if_none_match.trim().is_empty()
        && if_none_match
            .split(',')
            .any(|candidate| candidate.trim() == etag)
    {
        let header = format!(
            "HTTP/1.1 304 Not Modified\r\nETag: {etag}\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.flush();
        return;
    }
    let mime = embedded_ui::content_type_for_path(&resolved.to_string_lossy());

    if let Some((start, end)) = parse_byte_range(range_header, total) {
        let capped_end = end
            .min(start.saturating_add(MAX_MEDIA_CHUNK_BYTES - 1))
            .min(total - 1);
        let len = (capped_end - start + 1) as usize;
        if file.seek(SeekFrom::Start(start)).is_err() {
            return;
        }
        let mut buf = vec![0u8; len];
        if file.read_exact(&mut buf).is_err() {
            return;
        }
        let header = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{capped_end}/{total}\r\nContent-Length: {len}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-cache\r\nETag: {etag}\r\nConnection: close\r\n\r\n"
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
            "HTTP/1.1 206 Partial Content\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Range: bytes 0-{end}/{total}\r\nContent-Length: {len}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-cache\r\nETag: {etag}\r\nConnection: close\r\n\r\n"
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
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-cache\r\nETag: {etag}\r\nConnection: close\r\n\r\n",
        buf.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&buf);
    let _ = stream.flush();
}

pub(crate) fn is_allowed_ui_media_path(path: &Path, context: &BridgeContext) -> bool {
    if crate::project_media_paths::is_allowed_media_path(path) {
        return true;
    }
    if context.is_picked_media_path(path) {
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
        && ["editing-studio", "agent-snapshots"].iter().any(|folder| {
            desktop_root
                .join(folder)
                .canonicalize()
                .is_ok_and(|allowed| canonical.starts_with(&allowed))
        })
    {
        return true;
    }
    crate::desktop_data::root().is_ok_and(|root| {
        is_frame_studio_media_file(path, &root.join("projects"))
            || is_storyboard_cache_media_file(path, &root.join("cache").join("storyboard"))
    })
}

fn is_storyboard_cache_media_file(path: &Path, cache_root: &Path) -> bool {
    let (Ok(canonical), Ok(root)) = (path.canonicalize(), cache_root.canonicalize()) else {
        return false;
    };
    canonical.is_file() && canonical.starts_with(&root)
}

fn is_frame_studio_media_file(path: &Path, projects_root: &Path) -> bool {
    let (Ok(canonical), Ok(root)) = (path.canonicalize(), projects_root.canonicalize()) else {
        return false;
    };
    let Ok(relative) = canonical.strip_prefix(&root) else {
        return false;
    };
    let parts: Vec<_> = relative.iter().collect();
    canonical.is_file() && parts.len() >= 4 && parts[1] == "media" && parts[2] == "frame_studio"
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

fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    write_http_response_with_cache(stream, status, reason, content_type, "no-store", body)
}

fn write_http_response_with_cache(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    cache_control: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, X-Ui-Token\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nCache-Control: {cache_control}\r\nConnection: close\r\n\r\n",
        body.len(),
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::protocol::{RpcRequest, WindowCommand};
    use super::{
        ActiveConnectionGuard, UiBridgeServer, handlers, is_frame_studio_media_file,
        parse_byte_range, percent_decode, sanitize_drop_filename, studio_assets, ws,
    };
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    };

    fn http_get(port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect HTTP bridge");
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .expect("write HTTP request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("read HTTP response");
        response
    }

    #[test]
    fn connection_cap_guard_enforces_limit_and_releases_on_drop() {
        let counter = Arc::new(AtomicUsize::new(0));
        let g1 = ActiveConnectionGuard::try_acquire(&counter, 2).expect("slot 1");
        let g2 = ActiveConnectionGuard::try_acquire(&counter, 2).expect("slot 2");
        assert!(ActiveConnectionGuard::try_acquire(&counter, 2).is_none());
        assert_eq!(counter.load(Ordering::Acquire), 2);
        drop(g1);
        assert_eq!(counter.load(Ordering::Acquire), 1);
        let g3 = ActiveConnectionGuard::try_acquire(&counter, 2).expect("slot released");
        assert_eq!(counter.load(Ordering::Acquire), 2);
        drop(g2);
        drop(g3);
        assert_eq!(counter.load(Ordering::Acquire), 0);
    }

    #[test]
    fn sanitize_drop_filename_strips_traversal_and_unsafe_chars() {
        assert_eq!(
            sanitize_drop_filename("../../rush été 01.mp4"),
            "rush__t__01.mp4"
        );
        assert!(sanitize_drop_filename("C:\\Users\\demo\\clip.png").ends_with("clip.png"));
        assert_eq!(sanitize_drop_filename("..."), "media.bin");
    }

    #[test]
    fn embedded_ui_http_serves_index_and_referenced_javascript_with_cache_headers() {
        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        let index_response = http_get(server.port, "/");
        assert!(index_response.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(
            index_response
                .to_ascii_lowercase()
                .contains("cache-control: no-cache\r\n")
        );
        let (headers, html) = index_response
            .split_once("\r\n\r\n")
            .expect("HTTP response headers");

        let js_path = super::embedded_ui::javascript_asset_path(html);
        let js_response = http_get(server.port, &js_path);
        assert!(js_response.starts_with("HTTP/1.1 200 OK\r\n"));
        let js_headers = js_response
            .split_once("\r\n\r\n")
            .map(|(headers, _)| headers)
            .expect("JavaScript response headers");
        assert!(headers.contains("Cache-Control: no-cache\r\n"));
        assert!(js_headers.contains("Content-Type: application/javascript; charset=utf-8\r\n"));
        assert!(js_headers.contains("Cache-Control: public, max-age=31536000, immutable\r\n"));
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

    #[cfg(windows)]
    #[test]
    fn websocket_handshake_rpc_push_and_disconnect() {
        use std::time::{Duration, Instant};

        fn wait_until(condition: impl Fn() -> bool) -> bool {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !condition() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            condition()
        }

        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        let connect = |token: &str| {
            let stream = TcpStream::connect(("127.0.0.1", server.port)).expect("connect bridge");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let url = format!("ws://127.0.0.1:{}/ws?token={token}", server.port);
            tungstenite::client(url, stream)
        };

        match connect("mauvais") {
            Err(tungstenite::HandshakeError::Failure(tungstenite::Error::Http(response))) => {
                assert_eq!(response.status().as_u16(), 403);
            }
            other => panic!("403 attendu, obtenu : {:?}", other.map(|_| ())),
        }
        assert!(!server.has_ws_clients());

        let (mut socket, response) = connect(&server.token).expect("handshake WebSocket");
        assert_eq!(response.status().as_u16(), 101);
        assert!(wait_until(|| server.has_ws_clients()));

        let next_json = |socket: &mut tungstenite::WebSocket<TcpStream>| -> serde_json::Value {
            let message = socket.read().expect("message WebSocket");
            serde_json::from_str(message.to_text().expect("texte")).expect("JSON")
        };
        socket
            .send(tungstenite::Message::Text(
                r#"{"id":"ping-1","method":"system.ping","params":{}}"#.into(),
            ))
            .expect("envoi ping");
        let reply = next_json(&mut socket);
        assert_eq!(reply["id"], "ping-1");
        assert_eq!(reply["ok"], true);

        server.hub().broadcast(&crate::ui_bridge::protocol::PushEvent::new(
            "studio.compositions.reordered",
            json!({ "projectId": "proj-1", "compositionIds": ["b", "a"] }),
        ));
        let pushed = next_json(&mut socket);
        assert_eq!(pushed["event"], "studio.compositions.reordered");
        assert_eq!(pushed["payload"]["compositionIds"], json!(["b", "a"]));

        socket.close(None).expect("fermeture");
        let _ = socket.flush();
        drop(socket);
        assert!(wait_until(|| !server.has_ws_clients()));
    }

    #[test]
    fn internal_notify_rejects_missing_token_and_broadcasts_valid_event() {
        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        let body = r#"{"event":"projects.updated","projectId":"proj-1","source":"cli"}"#;

        let mut bad_stream =
            TcpStream::connect(("127.0.0.1", server.port)).expect("connect bad notify");
        let bad_req = format!(
            "POST /api/internal/notify HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        bad_stream.write_all(bad_req.as_bytes()).unwrap();
        let mut bad_resp = String::new();
        bad_stream.read_to_string(&mut bad_resp).unwrap();
        assert!(bad_resp.contains("403 Forbidden"));

        let rx = server.hub().subscribe();
        let mut ok_stream =
            TcpStream::connect(("127.0.0.1", server.port)).expect("connect ok notify");
        let ok_req = format!(
            "POST /api/internal/notify HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ui-Token: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            server.token,
            body.len()
        );
        ok_stream.write_all(ok_req.as_bytes()).unwrap();
        let mut ok_resp = String::new();
        ok_stream.read_to_string(&mut ok_resp).unwrap();
        assert!(ok_resp.contains("200 OK"));
        assert!(ok_resp.contains(r#""ok":true"#));
        let pushed = rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("expected PushEvent on EventHub");
        assert!(pushed.contains("projects.updated"));
        assert!(pushed.contains("proj-1"));
    }

    #[test]
    fn desktop_inspect_rpc_returns_structured_host_state() {
        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        let req = crate::ui_bridge::protocol::RpcRequest {
            id: "test-inspect".to_owned(),
            method: "desktop.inspect".to_owned(),
            params: serde_json::json!({}),
        };
        let (resp, _events) = handlers::dispatch(&req, &server.context);
        assert!(resp.ok);
        let result = resp.result.expect("desktop.inspect result");
        assert_eq!(result["schema_version"], 1);
        assert_eq!(result["ui_host"], "ui_v2_tao");
        assert_eq!(result["bridge_port"], server.port);
        assert!(result.get("active_screen").is_some());
        assert!(result.get("native_audio").is_some());
    }

    #[test]
    fn open_media_file_rejects_paths_outside_allowed_roots() {
        let tmp_path = std::env::temp_dir().join(format!(
            "track_content_s1_sandbox_{}.mp4",
            std::process::id()
        ));
        std::fs::write(&tmp_path, b"dummy").expect("write temp file");
        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        let req = crate::ui_bridge::protocol::RpcRequest {
            id: "test-open-media-forbidden".to_owned(),
            method: "work_panel.open_media_file".to_owned(),
            params: serde_json::json!({ "path": tmp_path.to_string_lossy() }),
        };
        let (resp, _events) = handlers::dispatch(&req, &server.context);
        assert!(!resp.ok);
        let err = resp.error.expect("expected error");
        assert_eq!(err.code, "forbidden_path");
        assert!(!server.context.is_picked_media_path(&tmp_path));
        let _ = std::fs::remove_file(&tmp_path);
    }

    #[test]
    fn api_media_returns_no_cache_etag_and_304_on_if_none_match() {
        let dir = std::env::temp_dir().join(format!("vs1_media_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let media_path = dir.join("sample.png");
        std::fs::write(&media_path, b"png-v1").expect("write v1");

        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        server.context.allow_picked_media_path(&media_path);
        let port = server.port();
        let token = server.token.clone();
        let encoded_path: String = media_path
            .to_string_lossy()
            .bytes()
            .flat_map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    vec![b as char]
                }
                _ => format!("%{b:02X}").chars().collect(),
            })
            .collect();

        let send_req = |extra_header: &str| -> String {
            let mut stream =
                TcpStream::connect(("127.0.0.1", port)).expect("connect bridge");
            let req = format!(
                "GET /api/media?path={encoded_path}&token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_header}Connection: close\r\n\r\n"
            );
            stream.write_all(req.as_bytes()).expect("write req");
            let mut buf = Vec::new();
            stream.read_to_end(&mut buf).expect("read resp");
            String::from_utf8_lossy(&buf).into_owned()
        };

        let resp1 = send_req("");
        assert!(resp1.starts_with("HTTP/1.1 200 OK\r\n"), "resp1={resp1}");
        assert!(resp1.contains("Cache-Control: no-cache\r\n"));
        assert!(resp1.ends_with("png-v1"));
        let etag = resp1
            .lines()
            .find_map(|line| line.strip_prefix("ETag: ").map(|v| v.trim().to_owned()))
            .expect("ETag header");

        let resp2 = send_req(&format!("If-None-Match: {etag}\r\n"));
        assert!(
            resp2.starts_with("HTTP/1.1 304 Not Modified\r\n"),
            "resp2={resp2}"
        );
        assert!(resp2.contains("Cache-Control: no-cache\r\n"));

        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&media_path, b"png-v2-updated").expect("write v2");

        let resp3 = send_req(&format!("If-None-Match: {etag}\r\n"));
        assert!(resp3.starts_with("HTTP/1.1 200 OK\r\n"), "resp3={resp3}");
        assert!(resp3.ends_with("png-v2-updated"));
        let etag3 = resp3
            .lines()
            .find_map(|line| line.strip_prefix("ETag: ").map(|v| v.trim().to_owned()))
            .expect("ETag3 header");
        assert_ne!(etag, etag3);
    }

    #[test]
    fn api_media_serves_storyboard_cache_png_with_200_ok() {
        let project_id = format!("sb-http-test-{}", uuid::Uuid::new_v4());
        let cache_dir = crate::editing_studio::storyboard::sheet::storyboard_cache_dir(&project_id);
        let desktop_root = crate::desktop_data::root().expect("desktop_data root");
        assert!(
            cache_dir.starts_with(desktop_root.join("cache").join("storyboard")),
            "storyboard_cache_dir must live under desktop_data/cache/storyboard, got {}",
            cache_dir.display()
        );
        let png_path = cache_dir.join("plan_1_fixture.png");
        let png_bytes = b"\x89PNG\r\n\x1a\nstoryboard-fixture";
        std::fs::write(&png_path, png_bytes).expect("write fixture png");

        let server = UiBridgeServer::start_ephemeral().expect("start ephemeral bridge");
        let port = server.port();
        let token = server.token.clone();
        let encoded_path: String = png_path
            .to_string_lossy()
            .bytes()
            .flat_map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    vec![b as char]
                }
                _ => format!("%{b:02X}").chars().collect(),
            })
            .collect();

        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect bridge");
        let req = format!(
            "GET /api/media?path={encoded_path}&token={token} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).expect("write req");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).expect("read resp");
        let header_end = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("http header separator");
        let headers = String::from_utf8_lossy(&buf[..header_end]);
        assert!(
            headers.starts_with("HTTP/1.1 200 OK\r\n"),
            "expected 200 OK for storyboard cache PNG, got headers={headers}"
        );
        assert_eq!(&buf[header_end + 4..], png_bytes);

        let _ = std::fs::remove_dir_all(&cache_dir);
    }

    #[test]
    fn only_frame_studio_images_are_served_from_the_projects_folder() {
        let temp = std::env::temp_dir().join(format!("tc_media_scope_{}", uuid::Uuid::new_v4()));
        let projects = temp.join("projects");
        let file = |relative: &str| {
            let path = temp.join(relative);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
            std::fs::write(&path, b"png").expect("write file");
            path
        };
        let image = file("projects/p/media/frame_studio/doc/img.png");
        let refused = [
            file("projects/p/secret.txt"),
            file("projects/p/media/autre.png"),
            file("projects/p/media/frame_studio_bis/img.png"),
            file("projects/p/autre/frame_studio/img.png"),
            file("projects/media/frame_studio/img.png"),
            file("projects/p/sous/media/frame_studio/img.png"),
            file("hors/p/media/frame_studio/img.png"),
            image.parent().expect("doc dir").to_path_buf(),
            image.with_file_name("absent.png"),
            image.with_file_name("..").join("..").join("autre.png"),
            image.with_file_name("..").join("..").join("..").join("secret.txt"),
        ];
        let allowed = is_frame_studio_media_file(&image, &projects);
        let leaked: Vec<_> = refused
            .iter()
            .filter(|path| is_frame_studio_media_file(path, &projects))
            .collect();
        assert!(allowed, "image de l'atelier refusée");
        assert!(leaked.is_empty(), "accès non prévus : {leaked:?}");
        let _ = std::fs::remove_dir_all(&temp);
    }
}
