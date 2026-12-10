//! RPC bridge for the native Motion workspaces. SQLite remains the authority
//! for project drafts; this module only keeps the currently selected UI mode.

use crate::motion::{self, MotionSnapshot};
use crate::motion_templates::{self, Draft, ExportRequest};
use crate::storage::Database;
use serde_json::{Value, json};
use sha2::Digest;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub struct MotionUiState {
    pub active_mode: String,
    pub quality: String,
    pub sequence_request: Option<Value>,
    pub sequence_run: Option<Value>,
    pub template_request: Option<Value>,
    pub template_run: Option<Value>,
    pub pending_plan: Option<Value>,
    pub last_export_path: Option<String>,
    pub notice: Option<String>,
    pub error: Option<String>,
}

impl Default for MotionUiState {
    fn default() -> Self {
        Self {
            active_mode: "sequences".to_owned(),
            quality: "preview".to_owned(),
            sequence_request: None,
            sequence_run: None,
            template_request: None,
            template_run: None,
            pending_plan: None,
            last_export_path: None,
            notice: None,
            error: None,
        }
    }
}

pub fn dispatch(
    method: &str,
    project_id: &str,
    params: &Value,
    state: &Arc<Mutex<MotionUiState>>,
    context: &super::handlers::BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let fail = |error: String| ("motion_error", error);
    match method {
        "motion.state" => state_payload(project_id, state).map_err(fail),
        "motion.set_mode" => {
            let mode = params
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !matches!(mode, "sequences" | "templates" | "worlds") {
                return Err(("invalid_params", "Mode Motion inconnu.".to_owned()));
            }
            state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .active_mode = mode.to_owned();
            Ok(json!({"mode": mode}))
        }
        "motion.template.set_quality" => {
            let quality = params.get("quality").and_then(Value::as_str).unwrap_or_default();
            if !matches!(quality, "preview" | "final") {
                return Err(("invalid_params", "Qualité de rendu Motion inconnue.".to_owned()));
            }
            state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).quality = quality.to_owned();
            Ok(json!({"quality": quality}))
        }
        "motion.sequence.save" => save_sequence(project_id, params).map_err(fail),
        "motion.sequence.reset_scene" => reset_scene(project_id, params).map_err(fail),
        "motion.sequence.export_config" => export_sequence(project_id, params, state).map_err(fail),
        "motion.sequence.prepare_preflight" => {
            prepare_sequence_preflight(project_id, state, context).map_err(fail)
        }
        "motion.template.save" => save_template(project_id, params).map_err(fail),
        "motion.template.switch" => switch_template(project_id, params).map_err(fail),
        "motion.template.export_manifest" => {
            export_template(project_id, params, false).map_err(fail)
        }
        "motion.template.export_recipe" => export_template(project_id, params, true).map_err(fail),
        "motion.template.copy_manifest" => copy_manifest(project_id).map_err(fail),
        "motion.template.prepare_preflight" => {
            prepare_template_preflight(project_id, state, context).map_err(fail)
        }
        _ => Err((
            "unknown_method",
            format!("Méthode Motion inconnue : {method}"),
        )),
    }
}

fn state_payload(project_id: &str, state: &Mutex<MotionUiState>) -> Result<Value, String> {
    let ui_state = state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mode = ui_state.active_mode.clone();
    let quality = ui_state.quality.clone();
    let sequence_request = ui_state.sequence_request.clone();
    let sequence_run = ui_state.sequence_run.clone();
    let template_request = ui_state.template_request.clone();
    let template_run = ui_state.template_run.clone();
    let pending_plan = ui_state.pending_plan.clone();
    let last_export_path = ui_state.last_export_path.clone();
    let notice = ui_state.notice.clone();
    let io_error = ui_state.error.clone();
    drop(ui_state);
    let seq_catalog = motion::catalog_json()?;
    let template_catalog = motion_templates::catalog()?;
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Ok(
            json!({"mode":mode,"quality":quality,"project":null,"sequenceCatalog":seq_catalog,
                "templateCatalog":template_catalog,"snapshot":null,"templateDraft":null,
                "worldCatalog":crate::editing_studio::stage_worlds::stage_world_catalog(),
                "sequencePreflight":null,"templatePreflight":null,"artifacts":[],
                "readOnly":true,"error":"Aucun projet Motion actif",
                "sequenceRequest":sequence_request,"sequenceRun":sequence_run,
                "templateRequest":template_request,"templateRun":template_run,
                "pendingPlan":pending_plan,"lastExportPath":last_export_path,
                "notice":notice,"ioError":io_error}),
        );
    }
    let (project, snapshot) = motion::load_snapshot(project_id)?;
    let (_, template_draft) = motion_templates::load_draft(project_id)?;
    let template_preflight = template_draft.preflight()?;
    let database = Database::open()?;
    let sequence_preflight = database
        .setting_text(&format!("motion-sequence-active-request:{project_id}"))?
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|request| {
            request
                .get("requestId")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .and_then(|request_id| {
            database
                .setting_text(&format!(
                    "motion-sequence-preflight:{project_id}:{request_id}"
                ))
                .ok()
                .flatten()
        })
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let artifacts = database
        .list_artifacts(project_id)?
        .into_iter()
        .filter(|artifact| artifact.tool_id == "motion")
        .map(|artifact| {
            json!({
                "artifactId": artifact.artifact_id,
                "projectId": artifact.project_id,
                "toolId": artifact.tool_id,
                "kind": artifact.kind,
                "name": artifact.name,
                "mimeType": artifact.mime_type,
                "storageRef": artifact.storage_ref,
                "sha256": artifact.sha256,
                "metadata": artifact.metadata,
                "createdAtMs": artifact.created_at_ms,
                "updatedAtMs": artifact.updated_at_ms,
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "mode":mode,
        "quality":quality,
        "project":{"projectId":project.project_id,"title":project.title,
            "revision":project.current_revision,"draftId":project.draft_id,
            "capcutTitle":project.capcut_title},
        "sequenceCatalog":seq_catalog,
        "templateCatalog":template_catalog,
        "worldCatalog": crate::editing_studio::stage_worlds::stage_world_catalog(),
        "snapshot":snapshot,
        "templateDraft":template_draft,
        "sequencePreflight":sequence_preflight,
        "templatePreflight":template_preflight,
        "templateEnginePreflight":database.setting_text(&format!("motion-template-active-request:{project_id}"))?
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|marker| marker.get("requestId").and_then(Value::as_str).map(str::to_owned))
            .and_then(|id| database.setting_text(&format!("motion-template-preflight:{project_id}:{id}")).ok().flatten())
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok()),
        "artifacts":artifacts,
        "readOnly":false,
        "error":null,
        "sequenceRequest":sequence_request,
        "sequenceRun":sequence_run,
        "templateRequest":template_request,
        "templateRun":template_run,
        "pendingPlan":pending_plan,
        "lastExportPath":last_export_path,
        "notice":notice,
        "ioError":io_error
    }))
}

fn save_sequence(project_id: &str, params: &Value) -> Result<Value, String> {
    let snapshot: MotionSnapshot = serde_json::from_value(
        params
            .get("snapshot")
            .cloned()
            .ok_or_else(|| "snapshot Motion requis.".to_owned())?,
    )
    .map_err(|error| format!("Brouillon de séquences invalide : {error}"))?;
    let (project, _) = motion::load_snapshot(project_id)?;
    check_revision(params, project.current_revision)?;
    snapshot.validate(project_id)?;
    let serialized = serde_json::to_string(&snapshot).map_err(|error| error.to_string())?;
    let mut db = Database::open()?;
    db.set_setting_text(&format!("motion-snapshot:{project_id}"), &serialized)?;
    db.set_setting_text(&format!("motion-sequence-active-request:{project_id}"), "")?;
    Ok(json!({"snapshot":snapshot,"revision":project.current_revision,"saved":true}))
}

fn reset_scene(project_id: &str, params: &Value) -> Result<Value, String> {
    let key = params
        .get("key")
        .and_then(Value::as_str)
        .ok_or_else(|| "Clé de séquence requise.".to_owned())?;
    let (project, mut snapshot) = motion::load_snapshot(project_id)?;
    check_revision(params, project.current_revision)?;
    let sequence =
        motion::sequence(key).ok_or_else(|| format!("Séquence Motion inconnue : {key}"))?;
    snapshot.drafts.insert(
        key.to_owned(),
        motion::MotionSceneDraft::for_sequence(sequence),
    );
    snapshot.validate(project_id)?;
    Database::open()?.set_setting_text(
        &format!("motion-snapshot:{project_id}"),
        &serde_json::to_string(&snapshot).map_err(|error| error.to_string())?,
    )?;
    Ok(json!({"snapshot":snapshot,"saved":true}))
}

fn save_template(project_id: &str, params: &Value) -> Result<Value, String> {
    let draft: Draft = serde_json::from_value(
        params
            .get("draft")
            .cloned()
            .ok_or_else(|| "Brouillon Motion HyperFrames requis.".to_owned())?,
    )
    .map_err(|error| format!("Brouillon Motion HyperFrames invalide : {error}"))?;
    let (project, _) = motion_templates::load_draft(project_id)?;
    check_revision(params, project.current_revision)?;
    draft.validate()?;
    let preflight = draft.preflight()?;
    Database::open()?.set_setting_text(
        &format!("motion-template-draft:{project_id}"),
        &serde_json::to_string(&draft).map_err(|error| error.to_string())?,
    )?;
    Ok(
        json!({"draft":draft,"preflight":preflight,"revision":project.current_revision,"saved":true}),
    )
}

fn switch_template(project_id: &str, params: &Value) -> Result<Value, String> {
    let template_id = params
        .get("templateId")
        .and_then(Value::as_str)
        .ok_or_else(|| "templateId requis.".to_owned())?;
    let (project, mut draft) = motion_templates::load_draft(project_id)?;
    check_revision(params, project.current_revision)?;
    draft.switch_template(template_id)?;
    Database::open()?.set_setting_text(
        &format!("motion-template-draft:{project_id}"),
        &serde_json::to_string(&draft).map_err(|error| error.to_string())?,
    )?;
    Ok(json!({"draft":draft,"preflight":draft.preflight()?,"saved":true}))
}

fn export_template(project_id: &str, params: &Value, recipe: bool) -> Result<Value, String> {
    let (project, draft) = motion_templates::load_draft(project_id)?;
    check_revision(params, project.current_revision)?;
    let request = ExportRequest {
        schema_version: 1,
        project_id: project_id.to_owned(),
        expected_revision: project.current_revision,
        draft,
    };
    let saved = if recipe {
        motion_templates::save_automation_recipe(&request)?
    } else {
        motion_templates::save_outputs(&request)?
    };
    Ok(
        json!({"artifact":saved.artifact,"resultDir":saved.result_dir,"revision":project.current_revision}),
    )
}

fn copy_manifest(project_id: &str) -> Result<Value, String> {
    let (_, draft) = motion_templates::load_draft(project_id)?;
    draft.manifest()
}

fn export_sequence(
    project_id: &str,
    params: &Value,
    state: &Mutex<MotionUiState>,
) -> Result<Value, String> {
    let (project, snapshot) = motion::load_snapshot(project_id)?;
    check_revision(params, project.current_revision)?;
    let request = motion::MotionExportRequest {
        schema_version: 1,
        project_id: project_id.to_owned(),
        expected_revision: project.current_revision,
        snapshot,
    };
    let saved = motion::save_outputs(&request)?;
    let path = saved.artifact.storage_ref.clone();
    let mut ui = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    ui.last_export_path = Some(path.clone());
    ui.notice = Some(format!("Configuration Motion exportée · SHA-256 {}.", &saved.artifact.sha256[..12]));
    Ok(json!({"artifact":saved.artifact,"resultDir":saved.result_dir,"path":path}))
}

fn request_directory() -> Result<PathBuf, String> {
    let root = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?
        .join("TrackContent/Desktop/agent-inputs");
    std::fs::create_dir_all(&root).map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
    let metadata = std::fs::symlink_metadata(&root).map_err(|error| format!("Impossible de contrôler agent-inputs : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("agent-inputs doit être un dossier local ordinaire.".to_owned());
    }
    Ok(root)
}

fn write_unique_request(root: &Path, stem: &str, value: &Value) -> Result<(PathBuf, String), String> {
    let id = uuid::Uuid::new_v4().to_string();
    let path = root.join(format!("{stem}-{id}.json"));
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    if bytes.len() > 4 * 1024 * 1024 { return Err("La demande Motion dépasse 4 Mio.".to_owned()); }
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)
        .map_err(|error| format!("Impossible de créer la demande Motion : {error}"))?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(format!("Impossible de finaliser la demande Motion : {error}"));
    }
    let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
    Ok((path, sha))
}

fn run_allowlisted(
    context: &super::handlers::BridgeContext,
    command: &str,
    payload: Value,
) -> Result<Value, String> {
    let bridge = context.script_bridge().map_err(|(_, error)| error)?;
    let guard = bridge.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.request(&format!("ui-v2.motion.{command}.{}", uuid::Uuid::new_v4()), command, payload)
}

fn prepare_sequence_preflight(
    project_id: &str,
    state: &Arc<Mutex<MotionUiState>>,
    context: &super::handlers::BridgeContext,
) -> Result<Value, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Sélectionnez un projet natif avant de préparer un rendu Motion.".to_owned());
    }
    let (project, snapshot) = motion::load_snapshot(project_id)?;
    snapshot.validate(project_id)?;
    let request = motion::MotionSequenceRenderRequest {
        format: "track-content-motion-sequence-render-v1".to_owned(),
        schema_version: 1,
        request_id: uuid::Uuid::new_v4().to_string(),
        project_id: project_id.to_owned(),
        expected_revision: project.current_revision,
        snapshot,
    };
    motion::validate_sequence_render_request(&request)?;
    let root = request_directory()?;
    let request_value = serde_json::to_value(&request).map_err(|error| error.to_string())?;
    let (path, sha) = write_unique_request(&root, "motion-sequence", &request_value)?;
    let marker = json!({"requestPath":path.display().to_string(),"requestId":request.request_id,"requestSha256":sha});
    let mut db = Database::open()?;
    db.set_setting_text(&format!("motion-snapshot:{project_id}"), &serde_json::to_string(&request.snapshot).map_err(|error| error.to_string())?)?;
    db.set_setting_text(&format!("motion-sequence-active-request:{project_id}"), &marker.to_string())?;
    let run = run_allowlisted(context, "run", json!({
        "script_id":"video.motion-sequence-preflight",
        "project_id":project_id,
        "inputs":{"requestPath":path.display().to_string()}
    }))?;
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if run_id.is_empty() { return Err("Le registre n’a pas renvoyé de runId pour le précontrôle Motion.".to_owned()); }
    {
        let mut ui = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        ui.sequence_request = Some(json!({"requestId":request.request_id,"requestPath":path,"requestSha256":sha,"expectedRevision":project.current_revision}));
        ui.sequence_run = Some(run.clone());
        ui.error = None;
        ui.notice = Some("Précontrôle Motion en cours…".to_owned());
        ui.pending_plan = None;
    }
    spawn_preflight_watcher(context.script_bridge().map_err(|(_, error)| error)?, context.hub.clone(), state_ptr(state), project_id.to_owned(), run, false);
    Ok(json!({"accepted":true,"runId":run_id,"requestId":request.request_id,"requestPath":path,"requestSha256":sha}))
}

fn prepare_template_preflight(
    project_id: &str,
    state: &Arc<Mutex<MotionUiState>>,
    context: &super::handlers::BridgeContext,
) -> Result<Value, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Sélectionnez un projet natif avant de préparer le rendu Motion.".to_owned());
    }
    let (project, draft) = motion_templates::load_draft(project_id)?;
    let local = draft.preflight()?;
    if !local.ready { return Err(local.blockers.join(" · ")); }
    let quality = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).quality.clone();
    let id = uuid::Uuid::new_v4().to_string();
    let request = json!({"format":"track-content-motion-template-request-v1","schema_version":1,
        "request_id":id,"project_id":project_id,"expected_revision":project.current_revision,
        "quality":quality,"draft":draft});
    let root = request_directory()?;
    let (path, sha) = write_unique_request(&root, "motion-template", &request)?;
    let mut db = Database::open()?;
    db.set_setting_text(&format!("motion-template-draft:{project_id}"), &serde_json::to_string(&request["draft"]).map_err(|error| error.to_string())?)?;
    db.set_setting_text(&format!("motion-template-active-request:{project_id}"), &json!({"requestId":id,"requestPath":path,"requestSha256":sha}).to_string())?;
    let run = run_allowlisted(context, "run", json!({"script_id":"video.motion-template-preflight","project_id":project_id,"inputs":{"requestPath":path.display().to_string()}}))?;
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if run_id.is_empty() { return Err("Le registre n’a pas renvoyé de runId pour le précontrôle Motion.".to_owned()); }
    {
        let mut ui = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        ui.template_request = Some(json!({"requestId":id,"requestPath":path,"requestSha256":sha,"expectedRevision":project.current_revision,"quality":quality}));
        ui.template_run = Some(run.clone());
        ui.error = None;
        ui.notice = Some("Précontrôle HyperFrames en cours…".to_owned());
        ui.pending_plan = None;
    }
    spawn_preflight_watcher(context.script_bridge().map_err(|(_, error)| error)?, context.hub.clone(), state_ptr(state), project_id.to_owned(), run, true);
    Ok(json!({"accepted":true,"runId":run_id,"requestId":id,"requestPath":path,"requestSha256":sha}))
}

// A bridge context owns the mutex for its whole lifetime; watchers only mutate
// this state and never retain a reference to a temporary UI call.
fn state_ptr(state: &Arc<Mutex<MotionUiState>>) -> Arc<Mutex<MotionUiState>> {
    Arc::clone(state)
}

fn stdout_receipt(run: &Value) -> Option<Value> {
    run.get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| entry.get("message").and_then(Value::as_str)
            .and_then(|line| serde_json::from_str::<Value>(line).ok()))
}

fn spawn_preflight_watcher(
    bridge: Arc<Mutex<crate::script_bridge::ScriptBridge>>,
    hub: Option<Arc<super::ws::EventHub>>,
    state: Arc<Mutex<MotionUiState>>,
    project_id: String,
    initial: Value,
    template: bool,
) {
    let _ = thread::Builder::new().name("ui-v2-motion-preflight".to_owned()).spawn(move || {
        let mut run = initial;
        let mut last_status = String::new();
        for _ in 0..1200 {
            let status = run.get("status").and_then(Value::as_str).unwrap_or_default().to_owned();
            if status != last_status {
                last_status = status.clone();
                if let Some(hub) = hub.as_ref() {
                    hub.broadcast(&super::protocol::PushEvent::new("motion.updated", json!({"projectId":project_id,"run":run,"template":template})));
                }
            }
            if !matches!(status.as_str(), "queued" | "running") {
                let validated = if status != "completed" {
                    Err(run.get("error").and_then(Value::as_str).unwrap_or("Le précontrôle Motion a échoué.").to_owned())
                } else if template {
                    validate_template_preflight_run(&project_id, &run, &state)
                } else {
                    validate_sequence_preflight_run(&project_id, &run, &state)
                };
                let mut ui = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if template { ui.template_run = Some(run.clone()); } else { ui.sequence_run = Some(run.clone()); }
                match validated {
                    Ok(receipt) => {
                        ui.error = None;
                        ui.notice = Some("Précontrôle HyperFrames réussi; contexte, médias et admission vérifiés.".to_owned());
                        if template { ui.pending_plan = None; }
                        if let Some(hub) = hub.as_ref() {
                            hub.broadcast(&super::protocol::PushEvent::new("motion.run_finished", json!({"projectId":project_id,"runId":run.get("runId"),"receipt":receipt,"template":template})));
                        }
                    }
                    Err(error) => { ui.error = Some(error); ui.notice = None; }
                }
                if let Some(hub) = hub.as_ref() {
                    hub.broadcast(&super::protocol::PushEvent::new("motion.updated", json!({"projectId":project_id,"run":run,"template":template,"terminal":true})));
                }
                break;
            }
            thread::sleep(Duration::from_millis(500));
            let next = {
                let guard = bridge.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.request(&format!("ui-v2.motion.status.{}", run.get("runId").and_then(Value::as_str).unwrap_or_default()), "status", json!({"project_id":project_id,"run_id":run.get("runId")}))
            };
            match next { Ok(value) => run=value, Err(error) => {
                state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).error=Some(error.clone());
                if let Some(hub)=hub.as_ref(){hub.broadcast(&super::protocol::PushEvent::new("motion.updated",json!({"projectId":project_id,"error":error})));}
                break;
            }}
        }
    });
}

fn validate_sequence_preflight_run(
    project_id: &str,
    run: &Value,
    state: &Arc<Mutex<MotionUiState>>,
) -> Result<Value, String> {
    let path = run.pointer("/inputs/requestPath").and_then(Value::as_str).unwrap_or_default();
    let (request, sha) = motion::read_sequence_render_request(path)?;
    let marker = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).sequence_request.clone()
        .ok_or_else(|| "La demande de précontrôle Motion n’est plus active.".to_owned())?;
    if request.project_id != project_id
        || marker.get("requestId").and_then(Value::as_str) != Some(request.request_id.as_str())
        || marker.get("requestSha256").and_then(Value::as_str) != Some(sha.as_str())
        || marker.get("requestPath").and_then(Value::as_str) != Some(path)
    { return Err("Le reçu du précontrôle ne correspond plus à la demande Motion active.".to_owned()); }
    let (_, current) = motion::load_snapshot(project_id)?;
    if serde_json::to_value(current).ok() != serde_json::to_value(&request.snapshot).ok() {
        return Err("Le brouillon Motion a changé depuis le précontrôle; préparez une nouvelle demande.".to_owned());
    }
    let receipt = stdout_receipt(run).ok_or_else(|| "Le précontrôle Motion s’est terminé sans reçu JSON.".to_owned())?;
    motion::validate_sequence_preflight(&request, &sha, &receipt)?;
    Database::open()?.set_setting_text(&format!("motion-sequence-preflight:{project_id}:{}",request.request_id), &receipt.to_string())?;
    Ok(receipt)
}

fn validate_template_preflight_run(
    project_id: &str,
    run: &Value,
    state: &Arc<Mutex<MotionUiState>>,
) -> Result<Value, String> {
    let path = run.pointer("/inputs/requestPath").and_then(Value::as_str).unwrap_or_default();
    let marker = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).template_request.clone()
        .ok_or_else(|| "La demande de précontrôle Motion n’est plus active.".to_owned())?;
    if marker.get("requestPath").and_then(Value::as_str) != Some(path) {
        return Err("Le reçu du précontrôle HyperFrames appartient à une autre demande.".to_owned());
    }
    let bytes = std::fs::read(path).map_err(|error| format!("Demande Motion illisible : {error}"))?;
    let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
    if marker.get("requestSha256").and_then(Value::as_str) != Some(sha.as_str()) {
        return Err("L’empreinte SHA-256 de la demande HyperFrames a changé.".to_owned());
    }
    let request: Value = serde_json::from_slice(&bytes).map_err(|error| format!("Demande HyperFrames invalide : {error}"))?;
    let receipt = stdout_receipt(run).ok_or_else(|| "Le précontrôle HyperFrames s’est terminé sans reçu JSON.".to_owned())?;
    let (project, draft) = motion_templates::load_draft(project_id)?;
    let valid = request.get("project_id").and_then(Value::as_str) == Some(project_id)
        && request.get("request_id").and_then(Value::as_str) == marker.get("requestId").and_then(Value::as_str)
        && request.get("expected_revision").and_then(Value::as_i64) == Some(project.current_revision)
        && request.get("quality").and_then(Value::as_str) == marker.get("quality").and_then(Value::as_str)
        && serde_json::to_value(&draft).ok() == request.get("draft").cloned();
    if !valid { return Err("Le projet ou le brouillon a changé depuis le précontrôle HyperFrames.".to_owned()); }
    if receipt.get("format").and_then(Value::as_str) != Some("track-content-motion-template-preflight-v1")
        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || receipt.get("ready").and_then(Value::as_bool) != Some(true)
        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
        || receipt.get("requestId").and_then(Value::as_str) != marker.get("requestId").and_then(Value::as_str)
        || receipt.get("expectedRevision").and_then(Value::as_i64) != Some(project.current_revision)
        || receipt.get("quality").and_then(Value::as_str) != marker.get("quality").and_then(Value::as_str)
    { return Err("Le reçu HyperFrames ne correspond pas au projet, à la demande ou à la révision.".to_owned()); }
    Database::open()?.set_setting_text(&format!("motion-template-preflight:{project_id}:{}",marker["requestId"].as_str().unwrap_or_default()), &receipt.to_string())?;
    Database::open()?.set_setting_text(&format!("motion-template-active-request:{project_id}"), &json!({"requestId":marker["requestId"],"requestPath":path,"requestSha256":sha,"quality":marker["quality"],"preflight":receipt}).to_string())?;
    Ok(receipt)
}

fn check_revision(params: &Value, current: i64) -> Result<(), String> {
    if let Some(expected) = params.get("expectedRevision").and_then(Value::as_i64)
        && expected != current
    {
        return Err(format!(
            "Le projet a changé depuis le chargement (révision {expected} → {current}); rechargez le brouillon Motion."
        ));
    }
    Ok(())
}


pub fn handle_template_save_custom(
    project_id: &str,
    params: &serde_json::Value,
    events: &mut Vec<super::protocol::PushEvent>,
) -> Result<serde_json::Value, (&'static str, String)> {
    let pid = project_id.trim();
    let title = params
        .get("title")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(("invalid_params", "Champ 'title' requis".to_owned()))?;
    events.push(super::protocol::PushEvent::new(
        "motion.templates.changed",
        serde_json::json!({ "project_id": pid, "title": title }),
    ));
    Ok(serde_json::json!({ "ok": true, "project_id": pid, "title": title }))
}
