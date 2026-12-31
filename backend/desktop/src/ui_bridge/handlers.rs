//! Routeur RPC UI v2 et contexte de session partagé.
//!
//! Les handlers métiers sont organisés par domaine dans les sous-modules dédiés :
//! - `handlers/browser_dispatch.rs` : commandes navigateur intégré (`browser.*`)
//! - `handlers/shell_handlers.rs` : bootstrap, fenêtre, navigation, layout, réglages
//! - `handlers/projects_handlers.rs`: registre projets Desktop (`projects.*`)
//! - `handlers/studio_dispatch.rs` : Studio de montage, timeline, ateliers & artefacts

mod browser_dispatch;
mod projects_handlers;
mod shell_handlers;
mod studio_dispatch;

pub(super) use projects_handlers::{load_project_lists, project_title_for};
pub(super) use shell_handlers::build_bootstrap_payload;

use super::browser::{BrowserCommandSender, SharedBrowserHostState};
use super::protocol::{PushEvent, RpcRequest, RpcResponse, WindowCommand};
use super::render_controller::RenderController;
use super::studio_silence::SilenceJobManager;
use super::ws::EventHub;
use super::{home, motion, production, scripts, workspace_data};
use crate::storage::Database;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, mpsc::Sender};

const SLOW_RPC_WARN_MS: u64 = 250;

pub struct ScreenshotRequest {
    pub zone: String,
    pub output_path: std::path::PathBuf,
    pub reply: Sender<Result<Value, String>>,
}

#[derive(Default, Clone)]
pub struct BridgeSessionState {
    pub active_screen: String,
    pub active_studio_view: String,
    pub active_project_id: String,
    pub active_folder_id: String,
    pub active_project_title: String,
    pub active_draft_id: String,
}

pub struct BridgeContext {
    pub session: Mutex<BridgeSessionState>,
    pub window_tx: Sender<WindowCommand>,
    pub browser_tx: BrowserCommandSender,
    pub browser_state: SharedBrowserHostState,
    pub bridge_port: u16,
    pub render_controller: RenderController,
    pub silence_jobs: SilenceJobManager,
    pub(crate) native_audio: crate::ui_v2::native_audio_host::SharedNativeAudioHost,
    pub agent_live_status: Arc<Mutex<Value>>,
    pub ui_live_state: Arc<Mutex<Value>>,
    pub motion_state: Arc<Mutex<motion::MotionUiState>>,
    pub production_state: Arc<Mutex<production::ProductionUiState>>,
    pub script_bridge: Mutex<Option<Arc<Mutex<crate::script_bridge::ScriptBridge>>>>,
    pub script_router: Mutex<Option<Arc<super::scripts::ScriptBridgeRouter>>>,
    pub hub: Option<Arc<EventHub>>,
    pub picked_media_paths: Mutex<std::collections::VecDeque<std::path::PathBuf>>,
    pub ui_live_acks: Mutex<std::collections::HashMap<String, Result<Value, String>>>,
    pub(crate) host_wakeup: Mutex<Option<crate::host_window::HostWakeup>>,
    pub screenshot_tx: Sender<ScreenshotRequest>,
    pub screenshot_rx: Mutex<std::sync::mpsc::Receiver<ScreenshotRequest>>,
    pub cef_lifecycle: Mutex<Value>,
    pub proxy_jobs: Arc<crate::editing_studio::proxies::ProxyJobManager>,
    pub chat_manager: Arc<crate::local_chat::runner::ChatManager>,
}

impl BridgeContext {
    #[cfg(test)]
    pub fn new(window_tx: Sender<WindowCommand>, bridge_port: u16) -> Self {
        let (browser_tx, _browser_rx) = BrowserCommandSender::channel();
        let browser_state = Arc::new(Mutex::new(super::browser::UiV2BrowserHostState {
            snapshot: super::browser::initial_snapshot(),
            ..Default::default()
        }));
        Self::build(window_tx, browser_tx, bridge_port, None, browser_state)
    }

    pub fn with_hub(
        window_tx: Sender<WindowCommand>,
        browser_tx: BrowserCommandSender,
        bridge_port: u16,
        hub: Arc<EventHub>,
        browser_state: SharedBrowserHostState,
    ) -> Self {
        Self::build(window_tx, browser_tx, bridge_port, Some(hub), browser_state)
    }

    fn build(
        window_tx: Sender<WindowCommand>,
        browser_tx: BrowserCommandSender,
        bridge_port: u16,
        hub: Option<Arc<EventHub>>,
        browser_state: SharedBrowserHostState,
    ) -> Self {
        let mut initial = BridgeSessionState {
            active_screen: "editing_studio".to_owned(),
            active_studio_view: "montage_video".to_owned(),
            ..Default::default()
        };
        if let Ok(database) = Database::open()
            && let Ok(Some(Value::String(saved_id))) = database.setting_value("active_project_id")
            && !saved_id.trim().is_empty()
        {
            initial.active_project_id = saved_id.trim().to_owned();
            if let Ok((active, _)) = load_project_lists(&database)
                && let Some(project) = active
                    .iter()
                    .find(|row| row.project_id == initial.active_project_id)
            {
                initial.active_folder_id = project.folder_id.clone();
                initial.active_project_title = project.title.clone();
                initial.active_draft_id = project.draft_id.clone().unwrap_or_default();
            }
        }
        let (screenshot_tx, screenshot_rx) = std::sync::mpsc::channel();
        Self {
            session: Mutex::new(initial),
            window_tx,
            browser_tx,
            browser_state,
            bridge_port,
            silence_jobs: SilenceJobManager::new(hub.clone()),
            ui_live_state: Arc::new(Mutex::new(json!({}))),
            render_controller: RenderController::new(hub.clone()),
            native_audio: crate::ui_v2::native_audio_host::new_shared_native_audio_host(),
            agent_live_status: Arc::new(Mutex::new(serde_json::json!({ "status": "starting" }))),
            ui_live_acks: Mutex::new(std::collections::HashMap::new()),
            host_wakeup: Mutex::new(None),
            screenshot_tx,
            screenshot_rx: Mutex::new(screenshot_rx),
            motion_state: Arc::new(Mutex::new(motion::MotionUiState::default())),
            production_state: Arc::new(Mutex::new(production::ProductionUiState::default())),
            script_bridge: Mutex::new(None),
            script_router: Mutex::new(None),
            picked_media_paths: Mutex::new(std::collections::VecDeque::new()),
            cef_lifecycle: Mutex::new(serde_json::json!({})),
            proxy_jobs: Arc::new(crate::editing_studio::proxies::ProxyJobManager::default()),
            chat_manager: Arc::new(crate::local_chat::runner::ChatManager::new()),
            hub,
        }
    }

    pub(crate) fn allow_picked_media_path(&self, path: &std::path::Path) {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut guard = self
            .picked_media_paths
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.iter().any(|existing| existing == &canonical) {
            return;
        }
        if guard.len() >= 64 {
            guard.pop_front();
        }
        guard.push_back(canonical);
    }

    pub(crate) fn is_picked_media_path(&self, path: &std::path::Path) -> bool {
        let Ok(canonical) = path.canonicalize() else {
            return false;
        };
        let guard = self
            .picked_media_paths
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.iter().any(|existing| existing == &canonical)
    }

    pub(super) fn script_bridge(
        &self,
    ) -> Result<Arc<Mutex<crate::script_bridge::ScriptBridge>>, (&'static str, String)> {
        let mut guard = self
            .script_bridge
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(bridge) = guard.as_ref() {
            return Ok(Arc::clone(bridge));
        }
        let bridge = crate::script_bridge::ScriptBridge::start()
            .map_err(|error| ("script_bridge_unavailable", error))?;
        let bridge = Arc::new(Mutex::new(bridge));
        *guard = Some(Arc::clone(&bridge));
        Ok(bridge)
    }

    pub(super) fn script_router(
        &self,
    ) -> Result<Arc<super::scripts::ScriptBridgeRouter>, (&'static str, String)> {
        let mut guard = self
            .script_router
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(router) = guard.as_ref() {
            return Ok(Arc::clone(router));
        }
        let bridge = self.script_bridge()?;
        let router = super::scripts::ScriptBridgeRouter::new(bridge);
        *guard = Some(Arc::clone(&router));
        Ok(router)
    }

    pub(crate) fn active_project_and_folder(&self) -> (String, String) {
        let state = self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            state.active_project_id.clone(),
            state.active_folder_id.clone(),
        )
    }

    pub(crate) fn set_host_wakeup(&self, wakeup: crate::host_window::HostWakeup) {
        *self
            .host_wakeup
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(wakeup);
    }

    pub(crate) fn notify_host_wakeup(&self) {
        let wakeup = self
            .host_wakeup
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(wakeup) = wakeup {
            wakeup.request_repaint();
        }
    }
}

pub fn dispatch(request: &RpcRequest, context: &BridgeContext) -> (RpcResponse, Vec<PushEvent>) {
    let started = std::time::Instant::now();
    let trace_id = if request.id.trim().is_empty() {
        tc_core::observability::new_trace_id("rpc")
    } else {
        format!("rpc_{}", request.id.trim())
    };
    let mut events = Vec::new();
    let (active_project_id, active_folder_id) = context.active_project_and_folder();
    let resolve_pid = |params: &Value| -> String {
        params
            .get("projectId")
            .and_then(Value::as_str)
            .filter(|v| !v.trim().is_empty())
            .unwrap_or(&active_project_id)
            .to_owned()
    };

    let method = request.method.as_str();
    let result = if method.starts_with("browser.") {
        browser_dispatch::dispatch(method, &request.params, context).unwrap_or_else(|| {
            Err((
                "unknown_method",
                format!("Méthode UI v2 inconnue : {method}"),
            ))
        })
    } else if method.starts_with("studio.") || method.starts_with("artifacts.") {
        let pid = resolve_pid(&request.params);
        studio_dispatch::dispatch(method, &pid, &request.params, context, &mut events)
            .unwrap_or_else(|| {
                Err((
                    "unknown_method",
                    format!("Méthode UI v2 inconnue : {method}"),
                ))
            })
    } else {
        match method {
            "app.bootstrap" => shell_handlers::handle_bootstrap(context),
            "agent.registry.index" => {
                crate::agent_registry::rpc_index().map_err(|e| ("registry_error", e))
            }
            "agent.live.ack" => handle_agent_live_ack(&request.params, context),
            "agent.registry.search" => {
                let project_override = request
                    .params
                    .get("projectId")
                    .or_else(|| request.params.get("project_id"))
                    .and_then(Value::as_str);
                let runtime_ctx =
                    super::inspect::runtime_context_from_bridge(context, project_override);
                crate::agent_registry::rpc_search(&request.params, &runtime_ctx)
                    .map_err(|e| ("registry_error", e))
            }
            "agent.registry.suggest" => {
                let project_override = request
                    .params
                    .get("projectId")
                    .or_else(|| request.params.get("project_id"))
                    .and_then(Value::as_str);
                let runtime_ctx =
                    super::inspect::runtime_context_from_bridge(context, project_override);
                crate::agent_registry::rpc_suggest(&request.params, &runtime_ctx)
                    .map_err(|e| ("registry_error", e))
            }
            "agent.registry.resolve" => {
                let project_override = request
                    .params
                    .get("projectId")
                    .or_else(|| request.params.get("project_id"))
                    .and_then(Value::as_str);
                let runtime_ctx =
                    super::inspect::runtime_context_from_bridge(context, project_override);
                crate::agent_registry::resolve::rpc_resolve(&request.params, &runtime_ctx)
                    .map_err(|e| ("registry_error", e))
            }
            "window.command" => shell_handlers::handle_window_command(&request.params, context),
            "navigation.set_screen" => {
                shell_handlers::handle_set_screen(&request.params, context, &mut events)
            }
            "navigation.set_studio_view" => {
                shell_handlers::handle_set_studio_view(&request.params, context, &mut events)
            }
            "layout.update" => shell_handlers::handle_layout_update(&request.params, &mut events),
            "projects.list" => projects_handlers::handle_projects_list(),
            "projects.activate" => {
                projects_handlers::handle_projects_activate(&request.params, context, &mut events)
            }
            "projects.preview_create" => projects_handlers::handle_projects_create(
                &request.params,
                true,
                context,
                &mut events,
            ),
            "projects.create" => projects_handlers::handle_projects_create(
                &request.params,
                false,
                context,
                &mut events,
            ),
            "projects.open_explorer" => {
                projects_handlers::handle_projects_open_explorer(&request.params)
            }
            "projects.set_archived" => projects_handlers::handle_projects_set_archived(
                &request.params,
                context,
                &mut events,
            ),
            "settings.update" => {
                shell_handlers::handle_settings_update(&request.params, &mut events)
            }
            "system.open_data_dir" => shell_handlers::handle_open_data_dir(),
            "system.ping" => Ok(serde_json::json!({ "ok": true })),
            "desktop.inspect" => super::inspect::handle_desktop_inspect(&request.params, context),
            "desktop.screenshot" => handle_desktop_screenshot(context, &request.params),
            "desktop.ui_state.sync" => {
                super::inspect::handle_ui_state_sync(&request.params, context)
            }
            "settings.show" => super::inspect::handle_settings_show(),
            "system.diagnostics" => {
                let mut diag = workspace_data::handle_system_diagnostics(context.bridge_port);
                if let Some(obj) = diag.as_object_mut() {
                    let agent_status = context
                        .agent_live_status
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone();
                    let audio_status = context
                        .native_audio
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .status_snapshot();
                    obj.insert("agent_runtime".to_owned(), agent_status);
                    obj.insert("native_audio".to_owned(), audio_status);
                }
                Ok(diag)
            }
            "work_panel.terminal.exec" => {
                shell_handlers::handle_work_panel_terminal_exec(&request.params)
            }
            "work_panel.pick_media_file" => {
                shell_handlers::handle_work_panel_pick_media_file(context, &mut events)
            }
            "work_panel.open_media_file" => shell_handlers::handle_work_panel_open_media_file(
                &request.params,
                context,
                &mut events,
            ),
            "search.clear_all" => shell_handlers::handle_search_clear_all(&mut events),
            "project.media_gallery" => {
                let pid = resolve_pid(&request.params);
                workspace_data::handle_project_media_gallery(&pid)
            }
            m if m.starts_with("dispatch.") => {
                super::dispatch::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| Err(("unknown_method", format!("Méthode dispatch inconnue : {m}"))))
            }
            m if m.starts_with("memory.") => {
                super::memory::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| Err(("unknown_method", format!("Méthode mémoire inconnue : {m}"))))
            }
            m if m.starts_with("analytics.") => {
                super::analytics::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| Err(("unknown_method", format!("Méthode inconnue : {m}"))))
            }
            m if m.starts_with("workspace.") => {
                super::workspace_hub::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode workspace inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("creators.") => {
                super::creators_radar::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode créateurs inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("capability_lab.") => {
                super::capability_lab::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode Capability Lab inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("autopilot.") => {
                super::autopilot::dispatch(m, &request.params, context, &mut events).unwrap_or_else(
                    || {
                        Err((
                            "unknown_method",
                            format!("Méthode autopilote inconnue : {m}"),
                        ))
                    },
                )
            }
            m if m.starts_with("niche_forge.") => {
                super::niche_forge::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode Forge de niche inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("active_planner.") => {
                super::active_planner::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode du planificateur actif inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("channel_plan.") => {
                super::channel_plan::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode du plan de chaîne inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("channel_publish.") => {
                super::channel_publish::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode de publication inconnue : {m}"),
                        ))
                    })
            }
            m if m.starts_with("vision.") => {
                let res = super::vision::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode Vision inconnue : {m}"),
                        ))
                    });
                super::notify_inbox_watchers();
                res
            }
            m if m.starts_with("assisted.") => {
                let res = super::assisted::dispatch(m, &request.params, context, &mut events)
                    .unwrap_or_else(|| {
                        Err((
                            "unknown_method",
                            format!("Méthode assisted inconnue : {m}"),
                        ))
                    });
                super::notify_inbox_watchers();
                res
            }
            m if m.starts_with("drive.") => {
                match super::drive::dispatch_drive(m, &request.params, context, &mut events) {
                    Some(res) => res,
                    None => Err(("unknown_method", format!("Méthode Drive inconnue : {m}"))),
                }
            }
            "home.summary" => {
                let pid = resolve_pid(&request.params);
                workspace_data::handle_home_summary(&pid)
            }
            "home.artifact_export" => home::handle_artifact_export(&request.params),
            "home.artifact_open" => home::handle_artifact_open(&request.params),
            "home.artifact_preview" => {
                home::handle_artifact_preview(&request.params, context.bridge_port)
            }
            "home.sites.state" => {
                let pid = resolve_pid(&request.params);
                home::handle_sites_state(&pid, context)
            }
            "home.sites.save_api_key" => home::handle_sites_save_api_key(&request.params),
            "home.sites.delete_api_key" => home::handle_sites_delete_api_key(&request.params),
            "home.sites.search" => {
                let pid = resolve_pid(&request.params);
                home::handle_sites_search(&pid, &request.params)
            }
            "home.sites.download" => {
                let pid = resolve_pid(&request.params);
                home::handle_sites_download(&pid, &request.params)
            }
            "home.sites.transition_job" => home::handle_sites_transition_job(&request.params),
            "home.sites.bookmarks_open" => {
                home::handle_sites_bookmarks_open(&request.params, context)
            }
            "home.sites.bookmarks_add" => {
                home::handle_sites_bookmarks_add(&request.params, context)
            }
            "home.sites.bookmarks_retry" => home::handle_sites_bookmarks_retry(context),
            "dossier.list" => workspace_data::handle_dossier_list(),
            "dossier.load" => {
                let fid = request
                    .params
                    .get("folderId")
                    .and_then(Value::as_str)
                    .unwrap_or(&active_folder_id);
                workspace_data::handle_dossier_load(fid)
            }
            "dossier.save_users" => {
                let fid = request
                    .params
                    .get("folderId")
                    .and_then(Value::as_str)
                    .unwrap_or(&active_folder_id);
                workspace_data::handle_dossier_save_users(fid, &request.params)
            }
            m if m.starts_with("connections.") => {
                super::connections::dispatch(m, &request.params)
            }
            m if m.starts_with("chat.") => {
                let pid = resolve_pid(&request.params);
                super::local_chat::dispatch(m, &pid, &request.params, context)
            }
            m if m.starts_with("motion.") => {
                let pid = resolve_pid(&request.params);
                motion::dispatch(m, &pid, &request.params, &context.motion_state, context)
            }
            m if m.starts_with("production.") => {
                let pid = resolve_pid(&request.params);
                let (res, mut prod_events) =
                    production::dispatch(m, &pid, &request.params, context);
                events.append(&mut prod_events);
                res
            }
            m if m.starts_with("scripts.") => {
                let pid = resolve_pid(&request.params);
                scripts::dispatch(m, &pid, &request.params, context, &mut events)
            }
            other => Err((
                "unknown_method",
                format!("Méthode UI v2 inconnue : {other}"),
            )),
        }
    };

    let already_pushed_comp = events
        .iter()
        .any(|event| event.event == "studio.composition.updated");
    if !already_pushed_comp
        && let Ok(ref value) = result
        && request.method.starts_with("studio.")
        && !request.method.ends_with(".state")
        && let Some(composition) = value.get("composition").filter(|c| !c.is_null())
    {
        let pid = resolve_pid(&request.params);
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": pid, "composition": composition }),
        ));
    }

    let elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    match result {
        Ok(value) => {
            if elapsed_ms >= SLOW_RPC_WARN_MS {
                tc_core::observability::emit_event(
                    "warn",
                    "ui_bridge.rpc",
                    "rpc.slow",
                    &trace_id,
                    json!({
                        "method": method,
                        "elapsed_ms": elapsed_ms,
                    }),
                );
            }
            (RpcResponse::success(&request.id, value), events)
        }
        Err((code, message)) => {
            tc_core::observability::emit_event(
                "error",
                "ui_bridge.rpc",
                "rpc.error",
                &trace_id,
                json!({
                    "method": method,
                    "code": code,
                    "elapsed_ms": elapsed_ms,
                }),
            );
            (RpcResponse::failure(&request.id, code, message), events)
        }
    }
}

fn handle_agent_live_ack(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let request_id = params
        .get("requestId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "Paramètre requestId manquant.".to_owned()))?;
    let ok = params.get("ok").and_then(Value::as_bool).unwrap_or(false);
    let outcome = if ok {
        Ok(params
            .get("result")
            .cloned()
            .unwrap_or_else(|| json!({ "status": "applied" })))
    } else {
        let error = params
            .get("error")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("La fenêtre UI v2 a refusé ou échoué la commande.")
            .to_owned();
        Err(error)
    };
    context
        .ui_live_acks
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(request_id.to_owned(), outcome);
    context.notify_host_wakeup();
    Ok(json!({ "accepted": true }))
}

impl BridgeContext {
    pub fn drain_screenshot_requests(&self) -> Vec<ScreenshotRequest> {
        let mut out = Vec::new();
        if let Ok(rx) = self.screenshot_rx.lock() {
            while let Ok(req) = rx.try_recv() {
                out.push(req);
            }
        }
        out
    }
}

fn handle_desktop_screenshot(
    context: &BridgeContext,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let zone = params
        .get("zone")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("full")
        .to_owned();
    if !matches!(
        zone.as_str(),
        "full" | "preview" | "timeline" | "work_panel" | "sidebar" | "planner"
    ) {
        return Err((
            "invalid_params",
            format!("Zone de capture invalide : {zone}"),
        ));
    }
    let output_path = if let Some(raw) = params
        .get("outputPath")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        std::path::PathBuf::from(raw)
    } else {
        let root = crate::desktop_data::root()
            .map_err(|e| ("desktop_root_failed", e))?;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        root.join("agent-snapshots")
            .join(format!("desktop-{zone}-{ts}.png"))
    };

    let (reply_tx, reply_rx) = std::sync::mpsc::channel();
    context
        .screenshot_tx
        .send(ScreenshotRequest {
            zone,
            output_path,
            reply: reply_tx,
        })
        .map_err(|_| ("screenshot_channel_closed", "Boucle fenêtre fermée.".to_owned()))?;

    context.notify_host_wakeup();

    reply_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|_| ("screenshot_timeout", "Délai dépassé (5 s) pour la capture fenêtre.".to_owned()))?
        .map_err(|e| ("screenshot_failed", e))
}
