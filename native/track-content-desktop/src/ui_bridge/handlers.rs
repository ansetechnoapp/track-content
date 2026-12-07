//! Routeur RPC UI v2 et contexte de session partagé.
//!
//! Les handlers métiers sont organisés par domaine dans les sous-modules dédiés :
//! - `handlers/browser_dispatch.rs` : commandes navigateur intégré (`browser.*`)
//! - `handlers/shell_handlers.rs`   : bootstrap, fenêtre, navigation, layout, réglages
//! - `handlers/projects_handlers.rs`: registre projets Desktop (`projects.*`)
//! - `handlers/studio_dispatch.rs`  : Studio de montage, timeline, ateliers & artefacts

mod browser_dispatch;
mod projects_handlers;
mod shell_handlers;
mod studio_dispatch;

pub(super) use projects_handlers::{load_project_lists, project_title_for};

use super::browser::{BrowserUiCommand, SharedBrowserHostState};
use super::hyperframes::SharedHyperframesHostState;
use super::protocol::{PushEvent, RpcRequest, RpcResponse, WindowCommand};
use super::render_controller::RenderController;
use super::studio_silence::SilenceJobManager;
use super::ws::EventHub;
use super::{home, motion, production, scripts, workspace_data};
use crate::storage::Database;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc::Sender};

#[derive(Default)]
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
    pub browser_tx: Sender<BrowserUiCommand>,
    pub browser_state: SharedBrowserHostState,
    pub hyperframes_state: SharedHyperframesHostState,
    pub bridge_port: u16,
    pub render_controller: RenderController,
    pub silence_jobs: SilenceJobManager,
    /// État de monitoring audio de l'UI v2, par projet (session locale).
    pub audio_monitor: Mutex<HashMap<String, Value>>,
    /// Mode Motion courant; les brouillons eux-mêmes restent dans SQLite par projet.
    pub motion_state: Arc<Mutex<motion::MotionUiState>>,
    /// État de l'atelier Nouvelle production (`Screen::Production`).
    pub production_state: Arc<Mutex<production::ProductionUiState>>,
    /// Pont JSON-lines vers le registre de scripts agents (headless, sans egui).
    /// Partagé et sérialisé : le processus Node porte un unique pipe.
    pub script_bridge: Mutex<Option<Arc<Mutex<crate::script_bridge::ScriptBridge>>>>,
    pub script_router: Mutex<Option<Arc<super::scripts::ScriptBridgeRouter>>>,
    /// Hub de diffusion, pour les jobs longs (Audacity) qui publient en tâche de fond.
    pub hub: Option<Arc<EventHub>>,
}

impl BridgeContext {
    #[cfg(test)]
    pub fn new(window_tx: Sender<WindowCommand>, bridge_port: u16) -> Self {
        let (browser_tx, _browser_rx) = std::sync::mpsc::channel();
        let browser_state = Arc::new(Mutex::new(super::browser::UiV2BrowserHostState {
            snapshot: super::browser::initial_snapshot(),
            ..Default::default()
        }));
        Self::build(
            window_tx,
            browser_tx,
            bridge_port,
            None,
            browser_state,
            super::hyperframes::shared_initial_state(),
        )
    }

    pub fn with_hub(
        window_tx: Sender<WindowCommand>,
        browser_tx: Sender<BrowserUiCommand>,
        bridge_port: u16,
        hub: Arc<EventHub>,
        browser_state: SharedBrowserHostState,
        hyperframes_state: SharedHyperframesHostState,
    ) -> Self {
        Self::build(
            window_tx,
            browser_tx,
            bridge_port,
            Some(hub),
            browser_state,
            hyperframes_state,
        )
    }

    fn build(
        window_tx: Sender<WindowCommand>,
        browser_tx: Sender<BrowserUiCommand>,
        bridge_port: u16,
        hub: Option<Arc<EventHub>>,
        browser_state: SharedBrowserHostState,
        hyperframes_state: SharedHyperframesHostState,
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
        Self {
            session: Mutex::new(initial),
            window_tx,
            browser_tx,
            browser_state,
            hyperframes_state,
            bridge_port,
            silence_jobs: SilenceJobManager::new(hub.clone()),
            render_controller: RenderController::new(hub.clone()),
            audio_monitor: Mutex::new(HashMap::new()),
            motion_state: Arc::new(Mutex::new(motion::MotionUiState::default())),
            production_state: Arc::new(Mutex::new(production::ProductionUiState::default())),
            script_bridge: Mutex::new(None),
            script_router: Mutex::new(None),
            hub,
        }
    }

    /// Pont vers le registre de scripts agents, démarré à la première demande.
    /// Aucune partie de ce chemin ne dépend d'egui : il réutilise le runtime
    /// existant (`script-bridge.mjs` + `tools/agent-script-registry.mjs`).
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

    fn active_project_and_folder(&self) -> (String, String) {
        let state = self
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (
            state.active_project_id.clone(),
            state.active_folder_id.clone(),
        )
    }
}

pub fn dispatch(
    request: &RpcRequest,
    context: &BridgeContext,
) -> (RpcResponse, Vec<PushEvent>) {
    let mut events = Vec::new();
    if request.method.starts_with("hyperframes.") {
        return super::hyperframes::dispatch(request, context);
    }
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
        browser_dispatch::dispatch(method, &request.params, context)
            .unwrap_or_else(|| Err(("unknown_method", format!("Méthode UI v2 inconnue : {method}"))))
    } else if method.starts_with("studio.") || method.starts_with("artifacts.") {
        let pid = resolve_pid(&request.params);
        studio_dispatch::dispatch(method, &pid, &request.params, context, &mut events)
            .unwrap_or_else(|| Err(("unknown_method", format!("Méthode UI v2 inconnue : {method}"))))
    } else {
        match method {
            "app.bootstrap" => shell_handlers::handle_bootstrap(context),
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
            "settings.update" => {
                shell_handlers::handle_settings_update(&request.params, &mut events)
            }
            "system.open_data_dir" => shell_handlers::handle_open_data_dir(),
            "system.diagnostics" => {
                Ok(workspace_data::handle_system_diagnostics(context.bridge_port))
            }
            "work_panel.terminal.exec" => {
                shell_handlers::handle_work_panel_terminal_exec(&request.params)
            }
            "work_panel.open_media_file" => {
                shell_handlers::handle_work_panel_open_media_file(&request.params)
            }
            "search.clear_all" => shell_handlers::handle_search_clear_all(&mut events),
            "project.media_gallery" => {
                let pid = resolve_pid(&request.params);
                workspace_data::handle_project_media_gallery(&pid)
            }
            m if m.starts_with("drive.") => {
                match super::drive::dispatch_drive(m, &request.params, context, &mut events) {
                    Some(res) => res,
                    None => Err(("unknown_method", format!("Méthode Drive inconnue : {m}"))),
                }
            }
            // Home / Copilote & Sites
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
            // Dossiers projets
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
            // Domaines dédiés avec préfixe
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

    if let Ok(ref value) = result
        && request.method.starts_with("studio.")
        && request.method != "studio.media.pick_import"
        && let Some(composition) = value.get("composition")
    {
        let pid = resolve_pid(&request.params);
        events.push(PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": pid, "composition": composition }),
        ));
    }

    match result {
        Ok(value) => (RpcResponse::success(&request.id, value), events),
        Err((code, message)) => (RpcResponse::failure(&request.id, code, message), events),
    }
}
