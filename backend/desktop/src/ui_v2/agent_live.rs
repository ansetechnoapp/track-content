//! Pont temps réel entre `UiV2HostApp` (`tao`) et `agent_runtime::RuntimeActor`.

use crate::agent_runtime::actor::{RuntimeActorReply, UiDecision};
use crate::agent_runtime::contract::{Command, Request as PendingRequest};
use crate::agent_runtime::{
    RuntimeActor, RuntimeActorShutdownState, Workspace as AgentWorkspace,
};
use crate::host_window::{HostRect, HostWakeup};
use crate::ui_bridge::protocol::PushEvent;
use crate::ui_bridge::{UiBridgeServer, handlers};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const POLL_INTERVAL: Duration = Duration::from_millis(250);
const RETRY_DELAY: Duration = Duration::from_secs(5);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_millis(500);

fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(super) struct AgentLiveBridge {
    workspace: AgentWorkspace,
    last_poll_at: Option<Instant>,
    deferred_ui_request: Option<(PendingRequest, i64)>,
    last_published_status: Option<(bool, u64, i64, usize, Option<String>)>,
    osr_leases: super::agent_live_osr::CanvasRendererLeaseManager,
}

impl AgentLiveBridge {
    pub(super) fn new() -> Self {
        let mut workspace = AgentWorkspace::default();
        workspace.actor_generation = 1;
        match RuntimeActor::spawn(1) {
            Ok(actor) => {
                workspace.actor = Some(actor);
                workspace.error = None;
            }
            Err(error) => {
                workspace.error = Some(error);
                workspace.actor_retry_at = Some(Instant::now() + RETRY_DELAY);
            }
        }
        Self {
            workspace,
            last_poll_at: None,
            deferred_ui_request: None,
            last_published_status: None,
            osr_leases: super::agent_live_osr::CanvasRendererLeaseManager::default(),
        }
    }

    pub(super) fn needs_fast_tick(&self) -> bool {
        self.deferred_ui_request.is_some()
            || self.workspace.pending_completion.is_some()
            || self.workspace.pending_actor_decision.is_some()
    }

    pub(super) fn poll(
        &mut self,
        bridge: &UiBridgeServer,
        sites: &mut crate::sites::Workspace,
        #[cfg(windows)] webview_host: &mut crate::webview_host::EmbeddedWebViewHost,
        #[cfg(windows)] window: &tao::window::Window,
        host_rect: HostRect,
        pixels_per_point: f32,
        wakeup: &HostWakeup,
    ) {
        if self.workspace.actor.is_none()
            && self
                .workspace
                .actor_retry_at
                .is_some_and(|at| Instant::now() >= at)
        {
            self.workspace.actor_retry_at = None;
            self.workspace.actor_generation = self.workspace.actor_generation.saturating_add(1);
            let generation = self.workspace.actor_generation;
            match RuntimeActor::spawn(generation) {
                Ok(actor) => {
                    self.workspace.actor = Some(actor);
                    self.workspace.error = None;
                }
                Err(error) => {
                    self.workspace.error = Some(error);
                    self.workspace.actor_retry_at = Some(Instant::now() + RETRY_DELAY);
                }
            }
        }

        #[cfg(windows)]
        let canvas_renderer_state = {
            for (request_id, outcome) in webview_host.take_canvas_renderer_acks() {
                bridge.record_live_ack(
                    request_id,
                    outcome.map(|()| json!({ "disposition": "confirmed_by_engine" })),
                );
            }
            self.osr_leases.poll_expiry(webview_host);
            webview_host.canvas_renderer_state()
        };
        #[cfg(not(windows))]
        let canvas_renderer_state = Value::Null;

        let mut cached_snapshot: Option<Value> = None;

        if let Some((generation, pending)) = self.workspace.pending_actor_decision.take()
            && generation == self.workspace.actor_generation
            && let Some(actor) = self.workspace.actor.as_ref()
            && let Err(unsent) = actor.decide(pending)
        {
            self.workspace.pending_actor_decision = Some((generation, unsent));
        }

            if let Some((req, expires_at_ms)) = self.deferred_ui_request.take() {
                let waits_for_engine = matches!(
                    req.command,
                    Command::CanvasRendererAuthorize { .. } | Command::CanvasRendererRelease { .. }
                );
                if let Some(outcome) = bridge.take_ui_live_ack(&req.request_id) {
                    #[cfg(windows)]
                    if waits_for_engine && outcome.is_err() {
                        self.osr_leases.discard_engine(webview_host);
                    }
                    self.workspace.pending_completion = Some((req, outcome));
                } else if waits_for_engine
                    && let Some(error) = canvas_renderer_state["canvas_renderer_error"].as_str()
                {
                    self.workspace.pending_completion = Some((req, Err(error.to_owned())));
                } else if waits_for_engine && now_unix_ms() > expires_at_ms {
                    #[cfg(windows)]
                    self.osr_leases.discard_engine(webview_host);
                    self.workspace.pending_completion = Some((
                        req,
                        Err(super::agent_live_studio::refusal_error(
                            "ENGINE_ACK_TIMEOUT",
                            "Le moteur de rendu CEF n’a pas confirmé la commande à temps ; il a été fermé.",
                            Some("desktop status"),
                        )),
                    ));
                } else if now_unix_ms() > expires_at_ms {
                    self.workspace.pending_completion = Some((
                        req,
                        Err(super::agent_live_studio::refusal_error(
                            "UI_ACK_TIMEOUT",
                            "La fenêtre UI v2 n'a pas acquitté la commande dans le délai imparti.",
                            Some("desktop status"),
                        )),
                    ));
                } else {
                    self.deferred_ui_request = Some((req, expires_at_ms));
                }
            }

            let should_poll = self
            .last_poll_at
            .is_none_or(|at| at.elapsed() >= POLL_INTERVAL)
            || self.workspace.pending_completion.is_some();

        if should_poll && let Some(actor) = self.workspace.actor.as_ref() {
                let snapshot = cached_snapshot.get_or_insert_with(|| {
                    with_canvas_renderer_state(
                        build_live_state_snapshot(bridge, sites, host_rect, pixels_per_point),
                        &canvas_renderer_state,
                    )
                });
            let _ = actor.poll(
                snapshot.clone(),
                self.workspace.blocks_agent_queue(),
                self.workspace.pending_completion.clone(),
            );
            self.last_poll_at = Some(Instant::now());
        }

        let mut replies = Vec::new();
        if let Some(actor) = self.workspace.actor.as_ref() {
            while let Ok(reply) = actor.try_recv() {
                replies.push(reply);
            }
        }

        for reply in replies {
            match reply {
                RuntimeActorReply::Ready {
                    generation,
                    messages,
                    warning,
                } => {
                    if generation == self.workspace.actor_generation {
                        self.workspace.messages = messages;
                        self.workspace.error = warning;
                    }
                }
                RuntimeActorReply::Updated {
                    generation,
                    cursor,
                    messages,
                } => {
                    if generation == self.workspace.actor_generation {
                        self.workspace.cursor = cursor;
                        if let Some(msgs) = messages {
                            self.workspace.messages = msgs.clone();
                            bridge.hub().broadcast(&PushEvent::new(
                                "agent.messages.updated",
                                json!({ "messages": msgs }),
                            ));
                        }
                    }
                }
                RuntimeActorReply::CompletionPersisted {
                    generation,
                    request_id,
                } => {
                    if generation == self.workspace.actor_generation {
                        self.workspace.acknowledge_completion(&request_id);
                    }
                }
                RuntimeActorReply::CompletionRetrying {
                    generation,
                    request_id,
                    error,
                } => {
                    if generation == self.workspace.actor_generation {
                        self.workspace.error = Some(format!("{request_id}: {error}"));
                    }
                }
                RuntimeActorReply::Error { generation, error } => {
                    if generation == self.workspace.actor_generation {
                        self.workspace.error = Some(error);
                    }
                }
                RuntimeActorReply::StartupFailed { generation, error } => {
                    if generation == self.workspace.actor_generation {
                        self.workspace.actor = None;
                        self.workspace.error = Some(error);
                        self.workspace.actor_retry_at = Some(Instant::now() + RETRY_DELAY);
                    }
                }
                RuntimeActorReply::Stopped {
                    generation,
                    close_result,
                } => {
                    if generation == self.workspace.actor_generation {
                        if let Err(err) = close_result {
                            self.workspace.error = Some(err);
                        }
                        self.workspace.actor_shutdown_state = RuntimeActorShutdownState::Complete;
                    }
                }
                RuntimeActorReply::Request {
                    generation,
                    request,
                    expires_at_ms,
                } => {
                    if generation == self.workspace.actor_generation {
                        let snapshot = cached_snapshot.get_or_insert_with(|| {
                            with_canvas_renderer_state(
                                build_live_state_snapshot(
                                    bridge,
                                    sites,
                                    host_rect,
                                    pixels_per_point,
                                ),
                                &canvas_renderer_state,
                            )
                        });
                        let decision = execute_live_request(
                            request,
                            expires_at_ms,
                            snapshot,
                            bridge,
                            sites,
                            wakeup,
                            &mut self.deferred_ui_request,
                            &mut self.osr_leases,
                            #[cfg(windows)]
                            webview_host,
                            #[cfg(windows)]
                            Some(window),
                            pixels_per_point,
                        );
                        if let Some(actor) = self.workspace.actor.as_ref()
                            && let Err(unsent) = actor.decide(decision)
                        {
                            self.workspace.pending_actor_decision = Some((generation, unsent));
                        }
                    }
                }
            }
        }

        let status_key = (
            self.workspace.actor.is_some(),
            self.workspace.actor_generation,
            self.workspace.cursor,
            self.workspace.messages.len(),
            self.workspace.error.clone(),
        );
        if self.last_published_status.as_ref() != Some(&status_key) {
            bridge.set_agent_live_status(json!({
                "running": status_key.0,
                "generation": status_key.1,
                "cursor": status_key.2,
                "messages_count": status_key.3,
                "error": status_key.4,
            }));
            self.last_published_status = Some(status_key);
        }
    }

    pub(super) fn shutdown(&mut self) {
        self.workspace
            .actor_shutdown_state
            .prepare_close(self.workspace.actor.is_some());
        if let Some(actor) = self.workspace.actor.take() {
            let _ = actor.try_shutdown();
            let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
            while Instant::now() < deadline {
                match actor.try_recv() {
                    Ok(RuntimeActorReply::Stopped { .. }) => {
                        self.workspace.actor_shutdown_state = RuntimeActorShutdownState::Complete;
                        break;
                    }
                    Ok(_) => continue,
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                }
            }
        }
    }
}

pub(super) fn map_destination_to_screen(destination: &str) -> Option<&'static str> {
    match destination.trim() {
        "home" | "history" => Some("home"),
        "sites" | "browser" => Some("browser"),
        "scripts" | "agent-scripts" | "agent_scripts" => Some("agent_scripts"),
        "settings" => Some("settings"),
        "editing-studio" | "editing_studio" => Some("editing_studio"),
        "motion" | "module:motion" => Some("motion"),
        "production" => Some("production"),
        "projects" | "project-media" => Some("projects"),
        "import" => Some("import"),
        "planner-canvas" | "planner_canvas" => Some("planner_canvas"),
        "governance" | "decisions" => Some("governance"),
        "skills_hub" | "skills" => Some("skills_hub"),
        _ => None,
    }
}

pub(crate) fn map_screen_to_destination(screen: &str) -> &'static str {
    match screen.trim() {
        "home" => "home",
        "browser" => "sites",
        "agent_scripts" => "scripts",
        "settings" => "settings",
        "editing_studio" => "editing-studio",
        "motion" => "motion",
        "production" => "production",
        "projects" => "projects",
        "import" => "import",
        "planner_canvas" => "planner-canvas",
        "governance" => "governance",
        "skills_hub" => "skills_hub",
        _ => "home",
    }
}

pub(super) fn map_studio_view(view: &str) -> &'static str {
    match view.trim() {
        "design" | "frame" | "frame_review" => "frame_review",
        "video" | "video_review" => "video_review",
        "montage_video" => "montage_video",
        "comparison" | "comparaison" | "references" | "reference_comparison" => {
            "reference_comparison"
        }
        "timeline" => "timeline",
        "text" | "text_audio" | "text_audio_workbench" | "text_audio_workshop" => {
            "text_audio_workshop"
        }
        "audio" | "audio_workbench" | "audio_workshop" => "audio_workshop",
        "script_visuals" => "script_visuals",
        "rhythm" => "rhythm",
        "code_artefacts" => "code_artefacts",
        _ => "montage_video",
    }
}

pub(super) fn build_live_state_snapshot(
    bridge: &UiBridgeServer,
    sites: &mut crate::sites::Workspace,
    host_rect: HostRect,
    pixels_per_point: f32,
) -> Value {
    crate::ui_bridge::inspect::build_live_heartbeat_state(
        bridge,
        sites,
        host_rect,
        pixels_per_point,
    )
}

/// Ajoute la cible CEF du moteur de rendu, lue par `tools/canvas-desktop-browser.mjs`.
pub(super) fn with_canvas_renderer_state(mut snapshot: Value, state: &Value) -> Value {
    if let Some(object) = snapshot.as_object_mut()
        && state.is_object()
    {
        object.insert("browser_workspaces".to_owned(), state.clone());
    }
    snapshot
}

fn dispatch_bridge_rpc(
    context: &std::sync::Arc<handlers::BridgeContext>,
    hub: &std::sync::Arc<crate::ui_bridge::ws::EventHub>,
    method: &str,
    params: Value,
) -> Result<Value, String> {
    let req = crate::ui_bridge::protocol::RpcRequest {
        id: "agent_live".to_owned(),
        method: method.to_owned(),
        params,
    };
    let (response, events) = handlers::dispatch(&req, context);
    for event in events {
        hub.broadcast(&event);
    }
    if response.ok {
        Ok(response.result.unwrap_or(Value::Null))
    } else {
        Err(response
            .error
            .map(|e| e.message)
            .unwrap_or_else(|| format!("Erreur RPC {method}")))
    }
}

pub(super) fn defer_to_ui_v2(
    deferred_ui_request: &mut Option<(PendingRequest, i64)>,
    bridge: &UiBridgeServer,
    request: PendingRequest,
    expires_at_ms: i64,
    event_name: &str,
    mut payload: Value,
) -> UiDecision {
    let request_id = request.request_id.clone();
    if !bridge.has_ws_clients() {
        return UiDecision::Completed {
            request_id,
            outcome: Err(super::agent_live_studio::refusal_error(
                "NO_UI_CLIENT",
                "Aucun client WebView2 connecté pour cette action interactive.",
                Some("desktop status"),
            )),
            event: None,
        };
    }
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("request_id".to_owned(), Value::String(request_id.clone()));
    } else {
        payload = json!({ "request_id": request_id.clone(), "payload": payload });
    }
    bridge.hub().broadcast(&PushEvent::new(event_name, payload));
    *deferred_ui_request = Some((request, expires_at_ms));
    UiDecision::Deferred {
        request_id,
        blocks_queue: true,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn execute_live_request(
    request: PendingRequest,
    expires_at_ms: i64,
    live_snapshot: &Value,
    bridge: &UiBridgeServer,
    sites: &mut crate::sites::Workspace,
    wakeup: &HostWakeup,
    deferred_ui_request: &mut Option<(PendingRequest, i64)>,
    osr_leases: &mut super::agent_live_osr::CanvasRendererLeaseManager,
    #[cfg(windows)] webview_host: &mut crate::webview_host::EmbeddedWebViewHost,
    #[cfg(windows)] window: Option<&tao::window::Window>,
    pixels_per_point: f32,
) -> UiDecision {
    let request_id = request.request_id.clone();
    if crate::agent_runtime::store::now_ms() > expires_at_ms {
        return UiDecision::Completed {
            request_id,
            outcome: Err("Commande Desktop expirée avant son traitement.".to_owned()),
            event: None,
        };
    }

    let current_project_id = bridge.active_project_id();
    if let Some(expected) = request.expected_project_id.as_deref() {
        let exp = expected.trim();
        let cur = current_project_id.trim();
        if !exp.is_empty() && exp != cur {
            return UiDecision::Completed {
                request_id,
                outcome: Err("Le projet actif a changé avant exécution de la commande.".to_owned()),
                event: None,
            };
        }
    }

    let context = bridge.context();
    let hub = bridge.hub();

    let result: Result<Value, String> = match request.command.clone() {
        Command::Navigate { destination } => {
            if destination.trim() == "dossier" {
                hub.broadcast(&PushEvent::new(
                    "agent.work_panel.command",
                    json!({ "action": "open_tab", "tab": "dossier" }),
                ));
                Ok(json!({ "disposition": "applied", "tab": "dossier" }))
            } else if let Some(screen) = map_destination_to_screen(&destination) {
                dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "navigation.set_screen",
                    json!({ "screen": screen }),
                )
            } else {
                Err(format!("Destination inconnue : {destination}"))
            }
        }
        Command::SelectProject { project_id } => dispatch_bridge_rpc(
            &context,
            &hub,
            "projects.activate",
            json!({ "projectId": project_id }),
        ),
        Command::StudioReveal { project_id, view } => {
            let mut out = Ok(Value::Null);
            if !project_id.trim().is_empty() && project_id.trim() != current_project_id.trim() {
                out = dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "projects.activate",
                    json!({ "projectId": project_id }),
                );
            }
            if out.is_ok() {
                out = dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "navigation.set_screen",
                    json!({ "screen": "editing_studio" }),
                );
            }
            if out.is_ok() {
                let mapped_view = map_studio_view(&view);
                out = dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "navigation.set_studio_view",
                    json!({ "view": mapped_view }),
                );
            }
            out
        }
        Command::Panel { tab } => {
            return defer_to_ui_v2(
                deferred_ui_request,
                bridge,
                request,
                expires_at_ms,
                "agent.work_panel.command",
                json!({ "action": "open_tab", "tab": tab }),
            );
        }
        Command::WorkPanelControl { operation } => {
            let payload = serde_json::to_value(&operation).unwrap_or(Value::Null);
            return defer_to_ui_v2(
                deferred_ui_request,
                bridge,
                request,
                expires_at_ms,
                "agent.work_panel.command",
                payload,
            );
        }
        Command::ShellPreferences { preferences } => (|| -> Result<Value, String> {
            let mut results = serde_json::Map::new();
            let mut settings_params = serde_json::Map::new();
            if let Some(app) = preferences.ui_appearance {
                let s = serde_json::to_value(app).unwrap_or(Value::Null);
                settings_params.insert("appearance".to_owned(), s);
            }
            if let Some(dens) = preferences.ui_density {
                let s = serde_json::to_value(dens).unwrap_or(Value::Null);
                settings_params.insert("density".to_owned(), s);
            }
            if let Some(restore) = preferences.browser_restore_tabs {
                settings_params.insert("browserRestoreTabs".to_owned(), json!(restore));
            }
            if let Some(compact) = preferences.editing_studio_compact_layout {
                settings_params.insert("editingStudioCompactLayout".to_owned(), json!(compact));
            }
            if !settings_params.is_empty() {
                let res = dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "settings.update",
                    Value::Object(settings_params),
                )?;
                results.insert("settings".to_owned(), res);
            }

            let mut layout_params = serde_json::Map::new();
            if let Some(visible) = preferences.panel_visible {
                layout_params.insert("panelVisible".to_owned(), json!(visible));
            }
            if let Some(dock) = preferences.panel_dock {
                let d = serde_json::to_value(dock).unwrap_or(Value::Null);
                layout_params.insert("panelDock".to_owned(), d);
            }
            if let Some(expanded) = preferences.panel_expanded {
                layout_params.insert("panelExpanded".to_owned(), json!(expanded));
            }
            if preferences.reset_layout {
                layout_params.insert("reset".to_owned(), json!(true));
            }
            if !layout_params.is_empty() {
                let res = dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "layout.update",
                    Value::Object(layout_params),
                )?;
                results.insert("layout".to_owned(), res);
            }
            Ok(Value::Object(results))
        })(),
        Command::BrowserNavigate { url } => {
            sites.execute_agent_browser_command(wakeup, &Command::BrowserNavigate { url })
        }
        Command::BrowserNavigateInSession {
            url,
            browser_session_id,
            background,
        } => sites.execute_agent_browser_command(
            wakeup,
            &Command::BrowserNavigateInSession {
                url,
                browser_session_id,
                background,
            },
        ),
        Command::BrowserMode { controlled } => {
            sites.execute_agent_browser_command(wakeup, &Command::BrowserMode { controlled })
        }
        Command::BrowserControl { operation } => {
            sites.execute_agent_browser_command(wakeup, &Command::BrowserControl { operation })
        }
        Command::StudioChronology {
            project_id,
            operation,
        } => {
            use crate::agent_runtime::contract::StudioChronologyOperation;
            match operation {
                StudioChronologyOperation::Create {} => dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "studio.composition.create",
                    json!({ "projectId": project_id }),
                ),
                StudioChronologyOperation::Rename {
                    composition_id,
                    name,
                } => dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "studio.composition.update_meta",
                    json!({ "projectId": project_id, "compositionId": composition_id, "name": name }),
                ),
                StudioChronologyOperation::Duplicate { composition_id } => dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "studio.composition.duplicate",
                    json!({ "projectId": project_id, "compositionId": composition_id }),
                ),
                StudioChronologyOperation::SetPrimary { composition_id } => dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "studio.composition.pin",
                    json!({ "projectId": project_id, "compositionId": composition_id }),
                ),
                StudioChronologyOperation::Reorder { composition_ids } => dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "studio.composition.reorder",
                    json!({ "projectId": project_id, "compositionIds": composition_ids }),
                ),
                StudioChronologyOperation::Delete {
                    composition_id,
                    expected_revision,
                } => dispatch_bridge_rpc(
                    &context,
                    &hub,
                    "studio.composition.delete",
                    json!({ "projectId": project_id, "compositionId": composition_id, "expectedRevision": expected_revision }),
                ),
                StudioChronologyOperation::Select { composition_id } => {
                    return defer_to_ui_v2(
                        deferred_ui_request,
                        bridge,
                        request,
                        expires_at_ms,
                        "agent.studio.chronology",
                        json!({ "action": "select", "projectId": project_id, "compositionId": composition_id }),
                    );
                }
            }
        }
        cmd @ (Command::StudioTimeline { .. }
        | Command::StudioTimelineAction { .. }
        | Command::StudioPanels { .. }) => {
            let payload = json!({
                "command": serde_json::to_value(&cmd).unwrap_or(Value::Null),
            });
            return defer_to_ui_v2(
                deferred_ui_request,
                bridge,
                request,
                expires_at_ms,
                "agent.studio.control",
                payload,
            );
        }
        Command::Message {
            text,
            project_id,
            links,
            reveal,
        } => {
            let payload = json!({
                "message_id": request_id,
                "agent_id": request.agent_id,
                "text": text,
                "project_id": project_id,
                "links": links,
                "reveal": reveal,
            });
            hub.broadcast(&PushEvent::new("agent.message", payload.clone()));
            if reveal {
                hub.broadcast(&PushEvent::new(
                    "agent.work_panel.command",
                    json!({ "action": "open_tab", "tab": "home" }),
                ));
            }
            return UiDecision::Completed {
                request_id,
                outcome: Ok(payload.clone()),
                event: Some(("agent.message".to_owned(), payload)),
            };
        }
        Command::Refresh => {
            hub.broadcast(&PushEvent::new(
                "app.refresh_requested",
                json!({ "source": "agent_runtime" }),
            ));
            Ok(live_snapshot.clone())
        }
        Command::Snapshot => Ok(json!({
            "mode": "ui_v2_structured_state",
            "state": live_snapshot,
        })),
        Command::Input { .. } => Err(
            "Les entrées synthétiques par coordonnées ont été supprimées ; utilisez les commandes structurées desktop ou CDP.".to_owned(),
        ),
        cmd @ (Command::CanvasRendererAcquire { .. }
        | Command::CanvasRendererAuthorize { .. }
        | Command::CanvasRendererRelease { .. }
        | Command::CanvasRendererQuarantine { .. }) => {
            match super::agent_live_osr::dispatch_osr_command(
                osr_leases,
                &request_id,
                cmd,
                #[cfg(windows)]
                webview_host,
                #[cfg(windows)]
                window.map(|w| w as &dyn wry::raw_window_handle::HasWindowHandle),
                pixels_per_point,
                wakeup,
            ) {
                Ok(outcome) if outcome.awaits_engine => {
                    *deferred_ui_request = Some((request, expires_at_ms));
                    return UiDecision::Deferred {
                        request_id,
                        blocks_queue: true,
                    };
                }
                Ok(outcome) => Ok(outcome.value),
                Err(error) => Err(error),
            }
        }
        cmd @ (Command::StudioRenderControl { .. }
        | Command::StudioSilenceControl { .. }
        | Command::StudioSkillsControl { .. }
        | Command::StudioVideoCaptureControl { .. }
        | Command::StudioScriptVisualsControl { .. }
        | Command::StudioAssembleBroll { .. }
        | Command::StudioReviewControl { .. }
        | Command::StudioAudioTts { .. }
        | Command::StudioSpeechControl { .. }
        | Command::StudioCapcutControl { .. }
        | Command::StudioPreview { .. }
        | Command::StudioProposalPreview { .. }) => {
            let should_defer = matches!(
                &cmd,
                Command::StudioSkillsControl {
                    operation: crate::agent_runtime::contract::StudioSkillsOperation::OpenGuide { .. }
                        | crate::agent_runtime::contract::StudioSkillsOperation::CloseGuide {},
                    ..
                } | Command::StudioScriptVisualsControl { .. }
            );
            if should_defer {
                let payload = json!({
                    "command": serde_json::to_value(&cmd).unwrap_or(Value::Null),
                });
                return defer_to_ui_v2(
                    deferred_ui_request,
                    bridge,
                    request,
                    expires_at_ms,
                    "agent.studio.control",
                    payload,
                );
            }
            super::agent_live_studio::dispatch_studio_command(&context, &hub, &request_id, cmd)
        }
    };

    UiDecision::Completed {
        request_id,
        outcome: result,
        event: None,
    }
}

#[cfg(test)]
#[path = "agent_live_tests.rs"]
mod tests;
