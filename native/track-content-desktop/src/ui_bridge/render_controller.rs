//! Contrôleur de rendu/export natif pour UI v2.
//!
//! Exécute le moteur canonique `editing_studio::Workspace::start_composition_render`
//! sur un thread dédié (évitant toute contrainte `Send` sur les champs UI internes)
//! et diffuse l'avancement temps réel via `EventHub` (`studio.render.changed`).

use super::protocol::PushEvent;
use super::ws::EventHub;
use crate::editing_studio::{CompositionRenderStatus, StudioStore, Workspace as StudioWorkspace};
use crate::host_window::HostWakeup;
use crate::workspace_leases::scoped::ScopedZoneLease;
use crate::workspace_leases::{
    LeaseAcquireRequest, LeaseOwnerKind, LeaseScopeKind,
};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Sender},
};
use std::thread;
use std::time::Duration;

enum RenderCommand {
    Start {
        project_id: String,
        composition_id: String,
        reply: Sender<Result<Value, String>>,
    },
    Cancel {
        reply: Sender<Value>,
    },
    Status {
        project_id: String,
        reply: Sender<Value>,
    },
}

pub struct RenderController {
    tx: Mutex<Option<Sender<RenderCommand>>>,
    hub: Option<Arc<EventHub>>,
    cached_status: Arc<Mutex<Value>>,
    subrender_state: Arc<Mutex<Value>>,
}

impl RenderController {
    pub fn new(hub: Option<Arc<EventHub>>) -> Self {
        Self {
            tx: Mutex::new(None),
            hub,
            cached_status: Arc::new(Mutex::new(idle_status_json(""))),
            subrender_state: Arc::new(Mutex::new(json!({
                "pending": false,
                "active": false,
                "asset": Value::Null,
            }))),
        }
    }

    pub fn cached_status_snapshot(&self, project_id: &str) -> Value {
        let guard = self
            .cached_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cached_pid = guard
            .get("projectId")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let running = guard
            .get("running")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !running && cached_pid != project_id {
            return idle_status_json(project_id);
        }
        guard.clone()
    }

    pub fn record_subrender_request(&self, project_id: &str, start_us: i64, end_us: i64) {
        let mut guard = self
            .subrender_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = json!({
            "pending": true,
            "active": false,
            "project_id": project_id,
            "start_us": start_us,
            "end_us": end_us,
            "asset": Value::Null,
        });
    }

    pub fn clear_subrender(&self, project_id: &str) {
        let mut guard = self
            .subrender_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = json!({
            "pending": false,
            "active": false,
            "project_id": project_id,
            "start_us": 0,
            "end_us": 0,
            "asset": Value::Null,
        });
    }

    pub fn subrender_snapshot(&self, project_id: &str) -> Value {
        let guard = self
            .subrender_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cached_pid = guard
            .get("project_id")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if !cached_pid.is_empty() && cached_pid != project_id {
            return json!({
                "pending": false,
                "active": false,
                "asset": Value::Null,
            });
        }
        guard.clone()
    }

    fn sender(&self) -> Result<Sender<RenderCommand>, String> {
        let mut guard = self
            .tx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }
        let (tx, rx) = mpsc::channel::<RenderCommand>();
        let hub = self.hub.clone();
        let cached_status = self.cached_status.clone();
        thread::Builder::new()
            .name("ui-v2-render-worker".to_owned())
            .spawn(move || render_worker_loop(rx, hub, cached_status))
            .map_err(|error| format!("Impossible de lancer le contrôleur de rendu : {error}"))?;
        *guard = Some(tx.clone());
        Ok(tx)
    }

    pub fn start_render(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Value, (&'static str, String)> {
        if project_id.trim().is_empty() {
            return Err((
                "no_active_project",
                "Sélectionne d’abord un projet actif.".to_owned(),
            ));
        }
        if composition_id.trim().is_empty() {
            return Err((
                "invalid_params",
                "Paramètre compositionId requis pour l’export.".to_owned(),
            ));
        }
        let tx = self
            .sender()
            .map_err(|error| ("render_worker_failed", error))?;
        let (reply_tx, reply_rx) = mpsc::channel();
        tx.send(RenderCommand::Start {
            project_id: project_id.to_owned(),
            composition_id: composition_id.to_owned(),
            reply: reply_tx,
        })
        .map_err(|error| {
            (
                "render_channel_closed",
                format!("Canal de rendu indisponible : {error}"),
            )
        })?;
        reply_rx
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| {
                (
                    "render_timeout",
                    "Délai dépassé lors du démarrage du rendu.".to_owned(),
                )
            })?
            .map_err(|error| ("render_start_failed", error))
    }

    pub fn cancel_render(&self) -> Result<Value, (&'static str, String)> {
        let guard = self
            .tx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(tx) = guard.as_ref().cloned() else {
            return Ok(idle_status_json(""));
        };
        drop(guard);
        let (reply_tx, reply_rx) = mpsc::channel();
        let _ = tx.send(RenderCommand::Cancel { reply: reply_tx });
        Ok(reply_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| idle_status_json("")))
    }

    pub fn status_snapshot(&self, project_id: &str) -> Value {
        let guard = self
            .tx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(tx) = guard.as_ref().cloned() else {
            return idle_status_json(project_id);
        };
        drop(guard);
        let (reply_tx, reply_rx) = mpsc::channel();
        if tx
            .send(RenderCommand::Status {
                project_id: project_id.to_owned(),
                reply: reply_tx,
            })
            .is_err()
        {
            return idle_status_json(project_id);
        }
        reply_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or_else(|_| idle_status_json(project_id))
    }
}

fn render_worker_loop(
    rx: mpsc::Receiver<RenderCommand>,
    hub: Option<Arc<EventHub>>,
    cached_status: Arc<Mutex<Value>>,
) {
    let mut workspace = StudioWorkspace::default();
    let headless_ctx = HostWakeup::noop();
    let mut last_broadcast = String::new();
    let mut active_lease: Option<ScopedZoneLease> = None;

    loop {
        let timeout = if workspace.composition_render.running() {
            Duration::from_millis(160)
        } else {
            Duration::from_millis(500)
        };

        match rx.recv_timeout(timeout) {
            Ok(RenderCommand::Start {
                project_id,
                composition_id,
                reply,
            }) => {
                active_lease = None;
                let request = LeaseAcquireRequest {
                    account_id: None,
                    project_id: project_id.clone(),
                    scope_kind: Some(LeaseScopeKind::Render),
                    resource_id: Some(composition_id.clone()),
                    owner_kind: Some(LeaseOwnerKind::BackgroundJob),
                    owner_id: "render_worker".to_owned(),
                    owner_label: "Export vidéo".to_owned(),
                    owner_pid: None,
                    mode: None,
                    task_summary: "Rendu de la composition".to_owned(),
                    ttl_ms: None,
                    progress_current: Some(0),
                    progress_total: Some(100),
                };
                let res = match ScopedZoneLease::acquire(request, hub.clone(), false) {
                    Ok(lease) => {
                        active_lease = Some(lease);
                        start_on_workspace(&mut workspace, &project_id, &composition_id)
                    }
                    Err(error) => Err(error.message),
                };
                if res.is_err() {
                    active_lease = None;
                }
                if let Ok(ref payload) = res {
                    *cached_status
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = payload.clone();
                    broadcast_if_changed(&hub, payload, &mut last_broadcast);
                } else {
                    let payload = serialize_workspace_status(&workspace, &project_id);
                    *cached_status
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = payload.clone();
                    broadcast_if_changed(&hub, &payload, &mut last_broadcast);
                }
                let _ = reply.send(res);
            }
            Ok(RenderCommand::Cancel { reply }) => {
                workspace.cancel_composition_render();
                let payload = serialize_workspace_status(&workspace, &workspace.project_id);
                *cached_status
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = payload.clone();
                broadcast_if_changed(&hub, &payload, &mut last_broadcast);
                let _ = reply.send(payload);
            }
            Ok(RenderCommand::Status { project_id, reply }) => {
                let payload = serialize_workspace_status(&workspace, &project_id);
                let _ = reply.send(payload);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if workspace.composition_render.running()
            && let Some(lease) = active_lease.as_mut()
        {
            let status = workspace.composition_render.status.as_ref();
            let pct = status
                .map(|value| (value.progress.clamp(0.0, 1.0) * 100.0).round() as u32)
                .unwrap_or(0);
            let message = status
                .map(|value| value.message.clone())
                .unwrap_or_default();
            if lease.heartbeat_if_due(4_000, Some(pct), Some(100), Some(message.as_str())) {
                workspace.cancel_composition_render();
            }
        }

        if workspace.composition_render.running()
            || workspace.composition_render.status.is_some()
        {
            workspace.poll_composition_render(&headless_ctx);
            let payload = serialize_workspace_status(&workspace, &workspace.project_id);
            *cached_status
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = payload.clone();
            broadcast_if_changed(&hub, &payload, &mut last_broadcast);
        }

        if !workspace.composition_render.running() {
            // Libération RAII immédiate + diffusion `workspace.leases.changed`.
            active_lease = None;
        }
    }
}

fn start_on_workspace(
    workspace: &mut StudioWorkspace,
    project_id: &str,
    composition_id: &str,
) -> Result<Value, String> {
    let store = StudioStore::open()?;
    let composition = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|candidate| candidate.composition_id == composition_id)
        .ok_or_else(|| "Composition introuvable pour ce projet.".to_owned())?;

    workspace.project_id = project_id.to_owned();
    workspace.composition.active = Some(composition);
    workspace.composition.dirty = false;
    workspace.composition.saving = false;
    workspace.composition.loading = false;

    workspace.start_composition_render()?;
    Ok(serialize_workspace_status(workspace, project_id))
}

fn broadcast_if_changed(hub: &Option<Arc<EventHub>>, payload: &Value, last: &mut String) {
    let Some(event_hub) = hub else {
        return;
    };
    let serialized = payload.to_string();
    if serialized != *last {
        *last = serialized;
        event_hub.broadcast(&PushEvent::new("studio.render.changed", payload.clone()));
    }
}

fn serialize_workspace_status(workspace: &StudioWorkspace, project_id: &str) -> Value {
    let status = workspace
        .composition_render
        .status_for_project(project_id)
        .or(workspace.composition_render.status.as_ref());
    match status {
        Some(st) => status_to_json(st, workspace.composition_render.status_project_id()),
        None => idle_status_json(project_id),
    }
}

fn status_to_json(status: &CompositionRenderStatus, project_id: Option<&str>) -> Value {
    json!({
        "projectId": project_id.unwrap_or_default(),
        "runId": status.run_id,
        "running": status.running,
        "progress": status.progress,
        "message": status.message,
        "error": status.error,
        "cancelRequested": status.cancel_requested(),
        "completedFileName": status.completed_file_name(),
        "completedVersionId": status.completed_version.as_ref().map(|v| v.version_id.as_str()),
    })
}

fn idle_status_json(project_id: &str) -> Value {
    json!({
        "projectId": project_id,
        "runId": "",
        "running": false,
        "progress": 0.0,
        "message": "",
        "error": null,
        "cancelRequested": false,
        "completedFileName": null,
        "completedVersionId": null,
    })
}


pub fn handle_work_area_subrender(
    project_id: &str,
    params: &serde_json::Value,
    context: &super::handlers::BridgeContext,
    events: &mut Vec<super::protocol::PushEvent>,
) -> Result<serde_json::Value, (&'static str, String)> {
    let pid = project_id.trim();
    if pid.is_empty() {
        return Err(("invalid_params", "Aucun projet actif".to_owned()));
    }
    let start_us = params
        .get("start_us")
        .or_else(|| params.get("inUs"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let end_us = params
        .get("end_us")
        .or_else(|| params.get("outUs"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    context
        .render_controller
        .record_subrender_request(pid, start_us, end_us);
    events.push(super::protocol::PushEvent::new(
        "studio.work_area.subrender_requested",
        serde_json::json!({ "project_id": pid, "start_us": start_us, "end_us": end_us }),
    ));
    Ok(serde_json::json!({
        "ok": true,
        "project_id": pid,
        "start_us": start_us,
        "end_us": end_us,
    }))
}
