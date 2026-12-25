//! Pont RPC headless `scripts.*` pour l'écran `Scripts agents` (`--ui=v2`).
//!
//! Multiplexe les requêtes vers `ScriptBridge` (`script-bridge.mjs`) par `id`
//! afin qu'un appel lent (ex. `diagnostics` jusqu'à 15 s par outil) ne bloque
//! jamais `catalog`, `scheduler`, `runs` ou `status`.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::storage::Database;
use crate::script_bridge::ScriptBridge;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
    mpsc::{self, RecvTimeoutError, SyncSender},
};
use std::thread;
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);
type PendingScriptResponses = Arc<Mutex<HashMap<String, SyncSender<Result<Value, String>>>>>;

/// Routeur non-bloquant de requêtes/réponses JSON-lines sur `ScriptBridge`.
pub struct ScriptBridgeRouter {
    bridge: Arc<Mutex<ScriptBridge>>,
    pending: PendingScriptResponses,
    seq: AtomicU64,
}

impl ScriptBridgeRouter {
    pub fn new(bridge: Arc<Mutex<ScriptBridge>>) -> Arc<Self> {
        let pending: PendingScriptResponses = Arc::new(Mutex::new(HashMap::new()));
        let router = Arc::new(Self {
            bridge: Arc::clone(&bridge),
            pending: Arc::clone(&pending),
            seq: AtomicU64::new(1),
        });

        let reader_bridge = Arc::clone(&bridge);
        let reader_pending = Arc::clone(&pending);
        let _ = thread::Builder::new()
            .name("ui-v2-script-router".to_owned())
            .spawn(move || {
                loop {
                    let msg = {
                        let guard = reader_bridge
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        guard.try_recv()
                    };

                    match msg {
                        Ok(Some(response)) => {
                            let id = response
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_owned();
                            if id == "bridge.error" {
                                let err = response
                                    .get("error")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Erreur du pont Node.")
                                    .to_owned();
                                let mut map = reader_pending
                                    .lock()
                                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                                for (_, tx) in map.drain() {
                                    let _ = tx.send(Err(err.clone()));
                                }
                                continue;
                            }
                            if let Some(tx) = reader_pending
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .remove(&id)
                            {
                                if let Some(error) = response.get("error").and_then(Value::as_str) {
                                    let _ = tx.send(Err(error.to_owned()));
                                } else if let Some(result) = response.get("result").cloned() {
                                    let _ = tx.send(Ok(result));
                                } else {
                                    let _ = tx.send(Err("Réponse du registre sans résultat.".to_owned()));
                                }
                            }
                        }
                        Ok(None) => {
                            let idle = reader_pending
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .is_empty();
                            let sleep_ms = if idle { 50 } else { 4 };
                            thread::sleep(Duration::from_millis(sleep_ms));
                        }
                        Err(err) => {
                            let mut map = reader_pending
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            for (_, tx) in map.drain() {
                                let _ = tx.send(Err(err.clone()));
                            }
                            break;
                        }
                    }
                }
            });

        router
    }

    pub fn next_id(&self, command: &str) -> String {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        format!("hub.ui-v2.{command}.{n}")
    }

    pub fn request(&self, command: &str, mut payload: Value) -> Result<Value, (&'static str, String)> {
        if !payload.is_object() {
            payload = json!({});
        }
        let id = self.next_id(command);
        if let Some(object) = payload.as_object_mut() {
            object.insert("id".to_owned(), json!(id));
            object.insert("command".to_owned(), json!(command));
        }

        let (tx, rx) = mpsc::sync_channel(1);
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id.clone(), tx);

        let send_result = {
            let guard = self
                .bridge
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.send(payload)
        };
        if let Err(err) = send_result {
            self.pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&id);
            return Err(("script_bridge_error", err));
        }

        match rx.recv_timeout(REQUEST_TIMEOUT) {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(err)) => Err(("script_bridge_error", err)),
            Err(RecvTimeoutError::Timeout) => {
                self.pending
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&id);
                Err((
                    "script_bridge_timeout",
                    "Le moteur Node n’a pas répondu en cinq minutes.".to_owned(),
                ))
            }
            Err(RecvTimeoutError::Disconnected) => Err((
                "script_bridge_disconnected",
                "Le moteur Node du registre agent s’est arrêté.".to_owned(),
            )),
        }
    }
}

pub fn dispatch(
    method: &str,
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    match method {
        "scripts.catalog" => {
            let router = context.script_router()?;
            router.request("catalog", json!({}))
        }
        "scripts.scheduler" => {
            let router = context.script_router()?;
            router.request("scheduler.status", json!({}))
        }
        "scripts.diagnostics" => {
            let router = context.script_router()?;
            router.request("diagnostics", json!({}))
        }
        "scripts.runs" => {
            let router = context.script_router()?;
            let scope = params
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or("all_projects");
            let limit = params.get("limit").and_then(Value::as_u64).unwrap_or(500);
            if scope == "all_projects" {
                router.request("runs_all", json!({ "limit": limit }))
            } else {
                let pid = resolve_scope_project_id(scope, active_project_id);
                router.request("runs", json!({ "project_id": pid, "limit": limit }))
            }
        }
        "scripts.plan" => {
            let router = context.script_router()?;
            let script_id = required_str(params, "script_id")?;
            let mut inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
            inject_locked_inputs(script_id, active_project_id, context, &mut inputs);
            router.request(
                "plan",
                json!({
                    "script_id": script_id,
                    "inputs": inputs,
                }),
            )
        }
        "scripts.approve_and_run" => {
            let router = context.script_router()?;
            let script_id = required_str(params, "script_id")?;
            let dry_run = params.get("dry_run").and_then(Value::as_bool).unwrap_or(false);
            let requires_approval = params
                .get("requires_human_approval")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let write_confirmed = params
                .get("write_confirmed")
                .and_then(Value::as_bool)
                .unwrap_or(false);

            if !dry_run && requires_approval && !write_confirmed {
                return Err((
                    "approval_required",
                    "Cochez la confirmation d'écriture ou de rendu avant de lancer cette action."
                        .to_owned(),
                ));
            }

            let mut inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
            inject_locked_inputs(script_id, active_project_id, context, &mut inputs);

            let project_id = inputs
                .get("projectId")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if active_project_id.trim().is_empty() {
                        "desktop-global"
                    } else {
                        active_project_id.trim()
                    }
                })
                .to_owned();

            let approval_id = if !dry_run && requires_approval {
                let approval = router.request(
                    "approve",
                    json!({
                        "script_id": script_id,
                        "project_id": project_id,
                        "inputs": inputs,
                    }),
                )?;
                approval
                    .get("approval_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            } else {
                None
            };

            let mut run_payload = json!({
                "script_id": script_id,
                "project_id": project_id,
                "inputs": inputs,
                "dry_run": dry_run,
            });
            if let (Some(id), Some(obj)) = (approval_id, run_payload.as_object_mut()) {
                obj.insert("approval_id".to_owned(), json!(id));
            }
            let mut run = router.request("run", run_payload)?;
            enrich_run_artifacts(&mut run);
            events.push(PushEvent {
                schema_version: 1,
                event: "scripts.run_updated".to_owned(),
                payload: run.clone(),
            });
            Ok(run)
        }
        "scripts.status" => {
            let router = context.script_router()?;
            let run_id = required_str(params, "run_id")?;
            let project_id = params
                .get("project_id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if active_project_id.trim().is_empty() {
                        "desktop-global"
                    } else {
                        active_project_id.trim()
                    }
                });
            let mut run = router.request(
                "status",
                json!({
                    "run_id": run_id,
                    "project_id": project_id,
                }),
            )?;
            enrich_run_artifacts(&mut run);
            Ok(run)
        }
        "scripts.cancel" => {
            let router = context.script_router()?;
            let run_id = required_str(params, "run_id")?;
            let project_id = params
                .get("project_id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if active_project_id.trim().is_empty() {
                        "desktop-global"
                    } else {
                        active_project_id.trim()
                    }
                });
            let mut run = router.request(
                "cancel",
                json!({
                    "run_id": run_id,
                    "project_id": project_id,
                }),
            )?;
            enrich_run_artifacts(&mut run);
            events.push(PushEvent {
                schema_version: 1,
                event: "scripts.run_updated".to_owned(),
                payload: run.clone(),
            });
            Ok(run)
        }
        "scripts.pick_path" => {
            let directory = params
                .get("directory")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let picked = if directory {
                rfd::FileDialog::new()
                    .set_title("Choisir un dossier")
                    .pick_folder()
            } else {
                rfd::FileDialog::new()
                    .set_title("Choisir un fichier")
                    .pick_file()
            };
            match picked {
                Some(path) => Ok(json!({
                    "cancelled": false,
                    "path": path.display().to_string(),
                })),
                None => Ok(json!({
                    "cancelled": true,
                    "path": Value::Null,
                })),
            }
        }
        "scripts.artifact_action" => {
            let raw_path = required_str(params, "path")?;
            let reveal = params
                .get("reveal")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let path = Path::new(raw_path);
            if !path.is_absolute() || !path.exists() {
                return Err((
                    "artifact_not_found",
                    format!("Artefact introuvable sur le disque : {raw_path}"),
                ));
            }
            let path_buf = path.to_path_buf();
            thread::Builder::new()
                .name("ui-v2-artifact-launch".to_owned())
                .spawn(move || {
                    let _ = launch_artifact_path(&path_buf, reveal);
                })
                .map_err(|e| ("launch_failed", format!("Impossible de lancer l'artefact : {e}")))?;
            Ok(json!({
                "ok": true,
                "path": raw_path,
                "reveal": reveal,
            }))
        }
        _ => Err((
            "method_not_found",
            format!("Méthode scripts.* inconnue : {method}"),
        )),
    }
}

fn required_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ("invalid_params", format!("Paramètre '{key}' manquant ou vide.")))
}

pub fn resolve_scope_project_id(scope: &str, active_project_id: &str) -> String {
    match scope {
        "desktop_global" => "desktop-global".to_owned(),
        "active_project" => {
            let trimmed = active_project_id.trim();
            if trimmed.is_empty() {
                "desktop-global".to_owned()
            } else {
                trimmed.to_owned()
            }
        }
        _ => "desktop-global".to_owned(),
    }
}

fn inject_locked_inputs(
    script_id: &str,
    active_project_id: &str,
    context: &BridgeContext,
    inputs: &mut Value,
) {
    let Some(obj) = inputs.as_object_mut() else {
        return;
    };
    let effective_pid = if active_project_id.trim().is_empty() {
        "desktop-global"
    } else {
        active_project_id.trim()
    };
    if obj.contains_key("projectId") {
        obj.insert("projectId".to_owned(), json!(effective_pid));
    }
    if script_id.starts_with("capcut.caption-conversion-") && obj.contains_key("draftId") {
        let mut draft_id = context
            .session
            .lock()
            .ok()
            .map(|s| s.active_draft_id.trim().to_owned())
            .unwrap_or_default();
        if draft_id.is_empty()
            && let Ok(db) = Database::open()
        {
            let active = db
                .list_project_registry(false)
                .ok()
                .into_iter()
                .flatten()
                .chain(db.list_project_registry(true).ok().into_iter().flatten())
                .find(|project| project.project_id == effective_pid);
            draft_id = active
                .and_then(|project| project.draft_id)
                .unwrap_or_default();
        }
        if !draft_id.is_empty() {
            obj.insert("draftId".to_owned(), json!(draft_id));
        }
    }
}

fn enrich_run_artifacts(run: &mut Value) {
    let paths = collect_artifact_paths(run);
    let items: Vec<Value> = paths
        .into_iter()
        .map(|p| {
            let exists = Path::new(&p).exists();
            json!({
                "path": p,
                "exists": exists,
            })
        })
        .collect();
    if let Some(obj) = run.as_object_mut() {
        obj.insert("artifacts".to_owned(), Value::Array(items));
    }
}

pub fn collect_artifact_paths(run: &Value) -> Vec<String> {
    let mut paths = BTreeSet::new();
    if let Some(outputs) = run.get("outputs") {
        collect_paths_from_value(outputs, &mut paths);
    }
    if let Some(logs) = run.get("logs").and_then(Value::as_array) {
        for entry in logs {
            if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
                continue;
            }
            if let Some(message) = entry.get("message").and_then(Value::as_str)
                && let Ok(parsed) = serde_json::from_str::<Value>(message.trim())
            {
                collect_paths_from_value(&parsed, &mut paths);
            }
        }
    }
    paths.into_iter().collect()
}

fn collect_paths_from_value(value: &Value, paths: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if is_probable_local_path(trimmed) {
                paths.insert(trimmed.to_owned());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_paths_from_value(item, paths);
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                collect_paths_from_value(item, paths);
            }
        }
        _ => {}
    }
}

fn is_probable_local_path(text: &str) -> bool {
    if text.is_empty() || text.contains('\n') || text.starts_with("http://") || text.starts_with("https://") {
        return false;
    }
    let path = Path::new(text);
    path.is_absolute()
}

fn launch_artifact_path(path: &Path, reveal: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("explorer.exe");
        if reveal {
            command.arg(format!("/select,{}", path.display()));
        } else {
            command.arg(path);
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Impossible d'ouvrir {} : {error}", path.display()))
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("open");
        if reveal {
            command.arg("-R");
        }
        command
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Impossible d'ouvrir {} : {error}", path.display()))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if reveal {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Impossible d'ouvrir {} : {error}", target.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_scope_project_id_correctly() {
        assert_eq!(resolve_scope_project_id("desktop_global", "proj-1"), "desktop-global");
        assert_eq!(resolve_scope_project_id("active_project", "proj-1"), "proj-1");
        assert_eq!(resolve_scope_project_id("active_project", " "), "desktop-global");
    }

    #[test]
    fn collects_and_deduplicates_artifact_paths() {
        let abs = if cfg!(windows) {
            "C:\\temp\\artifact.mp4"
        } else {
            "/tmp/artifact.mp4"
        };
        let run = json!({
            "outputs": {
                "video": abs,
                "url": "https://example.com/file.mp4",
                "relative": "assets/clip.mp4"
            },
            "logs": [
                {
                    "stream": "stdout",
                    "message": format!("{{\"receipt\": \"{abs}\"}}").replace('\\', "\\\\")
                }
            ]
        });
        let found = collect_artifact_paths(&run);
        assert_eq!(found, vec![abs.to_owned()]);
    }
}
