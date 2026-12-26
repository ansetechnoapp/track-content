//! Contrôleur de rendu/export natif pour UI v2.
//!
//! Exécute le moteur canonique `editing_studio::Workspace::start_composition_render`
//! sur un thread dédié (évitant toute contrainte `Send` sur les champs UI internes)
//! et diffuse l'avancement temps réel via `EventHub` (`studio.render.changed`).
//!
//! Un export commence par cuire en tâche de fond les LiveScenes modifiées (Lot LS4-C) : l'interface
//! et les agents passent par ce même chemin.

use super::protocol::PushEvent;
use super::ws::EventHub;
use crate::editing_studio::motion_craft::{
    LiveSceneBakeSummary, ensure_dirty_live_scenes_baked_with_progress,
    find_dirty_live_scene_clip_ids,
};
use crate::editing_studio::{
    Composition, CompositionRenderStatus, StudioStore, Workspace as StudioWorkspace,
};
use crate::host_window::HostWakeup;
use crate::workspace_leases::scoped::ScopedZoneLease;
use crate::workspace_leases::{
    LeaseAcquireRequest, LeaseOwnerKind, LeaseScopeKind,
};
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Sender},
};
use std::thread;
use std::time::Duration;

/// Part de la barre d'avancement réservée à la cuisson quand elle a lieu.
const BAKE_PROGRESS_START: f32 = 0.02;
const BAKE_PROGRESS_END: f32 = 0.35;
const RENDER_BUSY: &str = "Un rendu est déjà en cours dans ce Studio.";

enum BakeThreadMsg {
    Progress {
        index: usize,
        total: usize,
        component: String,
    },
    Finished(Result<(Box<Composition>, LiveSceneBakeSummary), String>),
}

/// Cuisson des LiveScenes en cours, avant le rendu FFmpeg.
struct ActiveLiveBake {
    project_id: String,
    composition_id: String,
    run_id: String,
    cancel_flag: Arc<AtomicBool>,
    rx: mpsc::Receiver<BakeThreadMsg>,
    progress: f32,
    message: String,
}

impl ActiveLiveBake {
    fn cancel(&mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.message = "Annulation de la cuisson LiveScene…".to_owned();
    }

    fn cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }
}

/// Étape LiveScene d'un export, remise à zéro à chaque démarrage.
#[derive(Default)]
struct LiveBakeStage {
    active: Option<ActiveLiveBake>,
    /// Statut final d'un export arrêté avant FFmpeg (annulation ou échec).
    outcome: Option<Value>,
    last_live_scene_warnings: Vec<Value>,
    baked_before_render: bool,
}

impl LiveBakeStage {
    fn status(&self, workspace: &StudioWorkspace, project_id: &str) -> Value {
        let mut payload = if let Some(bake) = &self.active {
            let mut payload = idle_status_json(&bake.project_id);
            payload["runId"] = json!(bake.run_id);
            payload["running"] = json!(true);
            payload["progress"] = json!(bake.progress);
            payload["message"] = json!(bake.message);
            payload["cancelRequested"] = json!(bake.cancelled());
            payload
        } else if let Some(outcome) = &self.outcome {
            if !project_id.is_empty() && outcome["projectId"] != project_id {
                return idle_status_json(project_id);
            }
            outcome.clone()
        } else {
            let mut payload = serialize_workspace_status(workspace, project_id);
            if self.baked_before_render && workspace.composition_render.running() {
                let progress = payload["progress"].as_f64().unwrap_or(0.0) as f32;
                payload["progress"] =
                    json!(BAKE_PROGRESS_END + (1.0 - BAKE_PROGRESS_END) * progress.clamp(0.0, 1.0));
            }
            payload
        };
        payload["liveSceneWarnings"] = json!(self.last_live_scene_warnings);
        payload
    }

    /// Projet de l'export en cours ou du dernier export ; il peut différer de celui du Workspace,
    /// qui n'est chargé qu'au démarrage de FFmpeg.
    fn project_id(&self, workspace: &StudioWorkspace) -> String {
        self.active
            .as_ref()
            .map(|bake| bake.project_id.as_str())
            .or_else(|| self.outcome.as_ref()?["projectId"].as_str())
            .unwrap_or(&workspace.project_id)
            .to_owned()
    }

    fn stop_before_render(&mut self, project_id: &str, message: &str, error: Option<String>) {
        let mut payload = idle_status_json(project_id);
        payload["message"] = json!(message);
        payload["error"] = json!(error);
        self.outcome = Some(payload);
    }

    /// Démarre l'export : FFmpeg tout de suite si aucune LiveScene n'est à recuire, sinon la
    /// cuisson dans un fil dédié.
    fn start(
        &mut self,
        workspace: &mut StudioWorkspace,
        project_id: &str,
        composition_id: &str,
    ) -> Result<(), String> {
        *self = Self::default();
        let prepared = StudioStore::open()
            .and_then(|store| load_composition(&store, project_id, composition_id))
            .and_then(|comp| {
                let dirty = find_dirty_live_scene_clip_ids(project_id, &comp, None)?;
                Ok((comp, dirty.len()))
            });
        let (comp, total) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.stop_before_render(
                    project_id,
                    "Le rendu n’a pas démarré.",
                    Some(error.clone()),
                );
                return Err(error);
            }
        };
        if total == 0 {
            return start_on_workspace(workspace, project_id, &comp.composition_id);
        }

        let (tx, rx) = mpsc::channel();
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let bake = ActiveLiveBake {
            project_id: project_id.to_owned(),
            composition_id: comp.composition_id.clone(),
            run_id: format!("bake_{}", uuid::Uuid::new_v4().simple()),
            cancel_flag: cancel_flag.clone(),
            rx,
            progress: BAKE_PROGRESS_START,
            message: format!("Cuisson LiveScene (0/{total})…"),
        };
        let project_id = project_id.to_owned();
        thread::Builder::new()
            .name("ui-v2-livescene-bake".to_owned())
            .spawn(move || {
                let result = bake_live_scenes(&project_id, comp, None, &cancel_flag, |progress| {
                    let _ = tx.send(progress);
                });
                let _ = tx.send(BakeThreadMsg::Finished(result));
            })
            .map_err(|error| format!("Impossible de lancer la cuisson LiveScene : {error}"))?;
        self.active = Some(bake);
        Ok(())
    }

    /// Suit la cuisson en cours, puis enchaîne sur FFmpeg.
    fn poll(&mut self, workspace: &mut StudioWorkspace, hub: &Option<Arc<EventHub>>) {
        let result = loop {
            let Some(bake) = self.active.as_mut() else {
                return;
            };
            match bake.rx.try_recv() {
                Ok(BakeThreadMsg::Progress {
                    index,
                    total,
                    component,
                }) => {
                    let done = index.saturating_sub(1) as f32 / total.max(1) as f32;
                    bake.progress =
                        BAKE_PROGRESS_START + (BAKE_PROGRESS_END - BAKE_PROGRESS_START) * done;
                    if !bake.cancelled() {
                        bake.message = format!("Cuisson LiveScene {index}/{total} · {component}…");
                    }
                }
                Ok(BakeThreadMsg::Finished(result)) => break result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    break Err("La cuisson LiveScene s'est interrompue.".to_owned());
                }
            }
        };
        let Some(bake) = self.active.take() else {
            return;
        };
        match result {
            Ok((composition, summary)) => {
                if !summary.baked_clip_ids.is_empty() {
                    broadcast_composition(hub, &bake.project_id, &composition);
                }
                self.last_live_scene_warnings = summary.warnings;
                if summary.cancelled || bake.cancelled() {
                    self.stop_before_render(
                        &bake.project_id,
                        "Export annulé pendant la cuisson LiveScene.",
                        None,
                    );
                    return;
                }
                self.baked_before_render = true;
                if let Err(error) =
                    start_on_workspace(workspace, &bake.project_id, &bake.composition_id)
                {
                    self.stop_before_render(
                        &bake.project_id,
                        "Le rendu n’a pas démarré.",
                        Some(error),
                    );
                }
            }
            Err(error) => self.stop_before_render(
                &bake.project_id,
                "Échec de la cuisson LiveScene",
                Some(error),
            ),
        }
    }
}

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
    /// Annule la cuisson qui précède un sous-rendu remplacé ou arrêté.
    subrender_bake_cancel: Mutex<Arc<AtomicBool>>,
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
            subrender_bake_cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
        }
    }

    /// Arrête la cuisson du sous-rendu précédent et donne le drapeau du suivant.
    fn renew_subrender_bake_flag(&self) -> Arc<AtomicBool> {
        let fresh = Arc::new(AtomicBool::new(false));
        let mut guard = self
            .subrender_bake_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::replace(&mut *guard, fresh.clone()).store(true, Ordering::Relaxed);
        fresh
    }

    /// Lecture légère, appelée à chaque cycle de la fenêtre : cuisson et FFmpeg compris.
    pub fn is_running(&self) -> bool {
        self.cached_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)["running"]
            == json!(true)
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
        self.renew_subrender_bake_flag();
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
    let mut bake_stage = LiveBakeStage::default();
    let mut publish = |payload: &Value| {
        *cached_status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = payload.clone();
        broadcast_if_changed(&hub, payload, &mut last_broadcast);
    };

    loop {
        let timeout = if bake_stage.active.is_some() || workspace.composition_render.running() {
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
                if bake_stage.active.is_some() || workspace.composition_render.running() {
                    // L'export en cours garde son bail et son statut.
                    let _ = reply.send(Err(RENDER_BUSY.to_owned()));
                    continue;
                }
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
                        bake_stage.start(&mut workspace, &project_id, &composition_id)
                    }
                    Err(error) => Err(error.message),
                };
                if res.is_err() {
                    active_lease = None;
                }
                let payload = bake_stage.status(&workspace, &project_id);
                publish(&payload);
                let _ = reply.send(res.map(|()| payload));
            }
            Ok(RenderCommand::Cancel { reply }) => {
                if let Some(bake) = bake_stage.active.as_mut() {
                    bake.cancel();
                } else {
                    workspace.cancel_composition_render();
                }
                let payload = bake_stage.status(&workspace, &bake_stage.project_id(&workspace));
                publish(&payload);
                let _ = reply.send(payload);
            }
            Ok(RenderCommand::Status { project_id, reply }) => {
                let _ = reply.send(bake_stage.status(&workspace, &project_id));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(bake) = bake_stage.active.as_mut() {
                    bake.cancel();
                }
                break;
            }
        }

        if bake_stage.active.is_some() {
            bake_stage.poll(&mut workspace, &hub);
            if let Some(bake) = bake_stage.active.as_mut()
                && let Some(lease) = active_lease.as_mut()
            {
                let pct = (bake.progress * 100.0).round() as u32;
                if lease.heartbeat_if_due(4_000, Some(pct), Some(100), Some(bake.message.as_str()))
                {
                    bake.cancel();
                }
            }
            publish(&bake_stage.status(&workspace, &bake_stage.project_id(&workspace)));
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

        if bake_stage.active.is_none()
            && bake_stage.outcome.is_none()
            && (workspace.composition_render.running()
                || workspace.composition_render.status.is_some())
        {
            workspace.poll_composition_render(&headless_ctx);
            publish(&bake_stage.status(&workspace, &bake_stage.project_id(&workspace)));
        }

        if bake_stage.active.is_none() && !workspace.composition_render.running() {
            // Libération RAII immédiate + diffusion `workspace.leases.changed`.
            active_lease = None;
        }
    }
}

fn load_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
) -> Result<Composition, String> {
    store
        .list_compositions(project_id)?
        .into_iter()
        .find(|candidate| composition_id.is_empty() || candidate.composition_id == composition_id)
        .ok_or_else(|| "Composition introuvable pour ce projet.".to_owned())
}

/// Corps des fils de cuisson : `report` reçoit l'avancement scène par scène.
fn bake_live_scenes(
    project_id: &str,
    mut comp: Composition,
    window_us: Option<(i64, i64)>,
    cancel_flag: &AtomicBool,
    report: impl Fn(BakeThreadMsg),
) -> Result<(Box<Composition>, LiveSceneBakeSummary), String> {
    let mut store = StudioStore::open()?;
    let summary = ensure_dirty_live_scenes_baked_with_progress(
        &mut store,
        project_id,
        &mut comp,
        window_us,
        Some(cancel_flag),
        |progress| {
            report(BakeThreadMsg::Progress {
                index: progress.index,
                total: progress.total,
                component: progress.component,
            });
        },
    )?;
    Ok((Box::new(comp), summary))
}

fn broadcast_composition(hub: &Option<Arc<EventHub>>, project_id: &str, comp: &Composition) {
    if let Some(event_hub) = hub {
        event_hub.broadcast(&PushEvent::new(
            "studio.composition.updated",
            json!({ "projectId": project_id, "composition": comp }),
        ));
    }
}

fn start_on_workspace(
    workspace: &mut StudioWorkspace,
    project_id: &str,
    composition_id: &str,
) -> Result<(), String> {
    let composition = load_composition(&StudioStore::open()?, project_id, composition_id)?;

    workspace.project_id = project_id.to_owned();
    workspace.composition.active = Some(composition);
    workspace.composition.dirty = false;
    workspace.composition.saving = false;
    workspace.composition.loading = false;

    workspace.start_composition_render()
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
        "liveSceneWarnings": [],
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
    let controller = &context.render_controller;
    let cancel_flag = controller.renew_subrender_bake_flag();
    let request = json!({ "project_id": pid, "start_us": start_us, "end_us": end_us });

    // Une LiveScene modifiée dans la zone est recuite avant le sous-rendu, hors du fil RPC.
    let window = (start_us, end_us);
    let to_bake = if end_us > start_us {
        subrender_composition(pid, params, context)
            .map(|comp| {
                find_dirty_live_scene_clip_ids(pid, &comp, Some(window))
                    .map(|dirty| (comp, dirty.len()))
            })
            .transpose()
            .map_err(|error| ("live_scene_bake_error", error))?
            .filter(|(_, dirty)| *dirty > 0)
    } else {
        None
    };
    controller.record_subrender_request(pid, start_us, end_us);
    let baking = to_bake.as_ref().map_or(0, |(_, dirty)| *dirty);
    if let Some((comp, _)) = to_bake {
        let hub = context.hub.clone();
        let state = controller.subrender_state.clone();
        let project_id = pid.to_owned();
        thread::Builder::new()
            .name("ui-v2-subrender-bake".to_owned())
            .spawn(move || {
                let result =
                    bake_live_scenes(&project_id, comp, Some(window), &cancel_flag, |_| {});
                if let Ok((comp, summary)) = &result
                    && !summary.baked_clip_ids.is_empty()
                {
                    broadcast_composition(&hub, &project_id, comp);
                }
                // Remplacé ou arrêté pendant la cuisson : l'état appartient à un autre.
                if cancel_flag.load(Ordering::Relaxed) {
                    return;
                }
                let event = match result {
                    Ok(_) => PushEvent::new("studio.work_area.subrender_requested", request),
                    Err(error) => {
                        let mut guard = state
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        guard["pending"] = json!(false);
                        guard["error"] = json!(error);
                        PushEvent::new(
                            "studio.work_area.subrender_stopped",
                            json!({ "projectId": project_id, "error": error }),
                        )
                    }
                };
                if let Some(event_hub) = &hub {
                    event_hub.broadcast(&event);
                }
            })
            .map_err(|error| {
                (
                    "live_scene_bake_error",
                    format!("Impossible de lancer la cuisson LiveScene : {error}"),
                )
            })?;
    } else {
        events.push(PushEvent::new(
            "studio.work_area.subrender_requested",
            request,
        ));
    }
    Ok(json!({
        "ok": true,
        "project_id": pid,
        "start_us": start_us,
        "end_us": end_us,
        "liveScenesToBake": baking,
    }))
}

/// Montage visé par un sous-rendu : celui de la requête, sinon celui affiché, sinon le premier.
fn subrender_composition(
    project_id: &str,
    params: &Value,
    context: &super::handlers::BridgeContext,
) -> Option<Composition> {
    let shown = context
        .ui_live_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pointer("/timeline/composition_id")
        .cloned();
    let store = StudioStore::open().ok()?;
    [params.get("compositionId").cloned(), shown]
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .chain(std::iter::once(String::new()))
        .find_map(|id| load_composition(&store, project_id, &id).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live_clip(comp: &mut Composition, clip_id: &str, start_us: i64, mp4: &std::path::Path) {
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": format!("asset_{clip_id}"), "kind": "video", "name": clip_id,
                "path": mp4, "sha256": "", "duration_us": 2_000_000
            }))
            .unwrap(),
        );
        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": clip_id, "asset_id": format!("asset_{clip_id}"), "track_id": track_id,
                "start_us": start_us, "duration_us": 2_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        // Clé réelle d'une scène à jour : même requête que celle de la cuisson.
        let request = serde_json::from_value(json!({
            "component": "clean_typo_punch", "durationSec": 2.0, "aspectRatio": "16:9",
            "width": 1920, "height": 1080, "params": { "lines": [clip_id] }
        }))
        .unwrap();
        let tokens =
            crate::editing_studio::motion_craft::resolve_design_tokens(None, None).unwrap();
        let built =
            crate::editing_studio::motion_craft::build_motion_craft_scene(&request, &tokens)
                .unwrap();
        comp.motion_craft_recipes.insert(
            clip_id.to_owned(),
            serde_json::from_value(json!({
                "component": "clean_typo_punch", "durationSec": 2.0, "fps": 30,
                "aspectRatio": "16:9", "width": 1920, "height": 1080,
                "params": { "lines": [clip_id] }, "cacheKey": built.cache_key
            }))
            .unwrap(),
        );
    }

    #[test]
    fn render_status_exposes_live_scene_warnings_and_stays_backward_compatible() {
        let workspace = StudioWorkspace::default();
        let mut stage = LiveBakeStage::default();
        assert_eq!(stage.status(&workspace, "p1"), idle_status_json("p1"));

        let idle = idle_status_json("p1");
        for key in [
            "projectId",
            "runId",
            "running",
            "progress",
            "message",
            "error",
            "cancelRequested",
            "completedFileName",
            "completedVersionId",
            "liveSceneWarnings",
        ] {
            assert!(idle.get(key).is_some(), "clé absente : {key}");
        }

        let (tx, rx) = mpsc::channel();
        stage.active = Some(ActiveLiveBake {
            project_id: "p1".to_owned(),
            composition_id: "c1".to_owned(),
            run_id: "bake_1".to_owned(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            rx,
            progress: BAKE_PROGRESS_START,
            message: "Cuisson LiveScene (0/2)…".to_owned(),
        });
        let mut workspace = workspace;
        tx.send(BakeThreadMsg::Progress {
            index: 2,
            total: 2,
            component: "custom_html".to_owned(),
        })
        .unwrap();
        stage.poll(&mut workspace, &None);
        let baking = stage.status(&workspace, "");
        assert_eq!(baking["running"], true);
        assert_eq!(baking["message"], "Cuisson LiveScene 2/2 · custom_html…");
        assert!((baking["progress"].as_f64().unwrap() - 0.185).abs() < 0.001);

        // Annulé pendant la cuisson : FFmpeg ne démarre pas, les avertissements restent lisibles.
        stage.active.as_mut().unwrap().cancel();
        assert_eq!(stage.status(&workspace, "")["cancelRequested"], true);
        let summary = LiveSceneBakeSummary {
            warnings: vec![json!({ "clipId": "v1" })],
            cancelled: true,
            ..Default::default()
        };
        let comp = Box::new(Composition::blank("p1", "Test"));
        tx.send(BakeThreadMsg::Finished(Ok((comp, summary))))
            .unwrap();
        stage.poll(&mut workspace, &None);
        assert!(!workspace.composition_render.running());
        let stopped = stage.status(&workspace, "p1");
        assert_eq!(stopped["running"], false);
        assert_eq!(stopped["error"], Value::Null);
        assert_eq!(
            stopped["message"],
            "Export annulé pendant la cuisson LiveScene."
        );
        assert_eq!(stopped["liveSceneWarnings"][0]["clipId"], "v1");
        assert_eq!(stage.status(&workspace, "autre"), idle_status_json("autre"));
        // Même si le Workspace porte encore le projet d'un export précédent.
        workspace.project_id = "autre".to_owned();
        assert_eq!(stage.project_id(&workspace), "p1");
    }

    #[test]
    fn dirty_live_scenes_are_found_by_cache_key_missing_file_and_window() {
        let dir =
            std::env::temp_dir().join(format!("tc_ls4c_rc_{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("scene.mp4");
        std::fs::write(&mp4, b"mp4").unwrap();
        let mut comp = Composition::blank("proj_ls4c", "Cuisson");
        live_clip(&mut comp, "a_jour", 0, &mp4);
        live_clip(&mut comp, "retouche", 2_000_000, &mp4);
        live_clip(&mut comp, "absent", 4_000_000, &dir.join("absent.mp4"));
        let find = |comp: &Composition, window| {
            find_dirty_live_scene_clip_ids("proj_ls4c", comp, window).unwrap()
        };
        assert_eq!(find(&comp, None), ["absent"]);

        comp.motion_craft_recipes
            .get_mut("retouche")
            .unwrap()
            .params = json!({ "lines": ["nouveau texte"] });
        assert_eq!(find(&comp, None), ["retouche", "absent"]);
        assert_eq!(find(&comp, Some((2_000_000, 4_000_000))), ["retouche"]);
        assert!(find(&comp, Some((0, 2_000_000))).is_empty());

        comp.disabled_clip_ids.insert("absent".to_owned());
        assert_eq!(find(&comp, None), ["retouche"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
