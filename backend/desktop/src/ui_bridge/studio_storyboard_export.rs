//! Export ZIP asynchrone du Storyboard pour UI v2 (boîte Enregistrer sous dédiée + worker en tâche
//! de fond avec progression temps réel et annulation, sans bloquer ni expirer le timeout RPC).

use super::BridgeContext;
use crate::editing_studio::storyboard::sheet::{
    STORYBOARD_ZIP_CANCELLED, default_storyboard_zip_filename,
    export_storyboard_images_zip_with_progress, storyboard_cache_dir,
};
use crate::ui_bridge::protocol::PushEvent;
use crate::ui_bridge::studio_storyboard;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

type RpcResult = Result<Value, (&'static str, String)>;

#[derive(Clone, Default)]
struct StoryboardZipJobState {
    project_id: String,
    run_id: String,
    running: bool,
    done_plans: usize,
    total_plans: usize,
    message: String,
    output_path: Option<String>,
    image_count: Option<usize>,
    archive_size_bytes: Option<u64>,
    error: Option<String>,
    cancel_flag: Option<Arc<AtomicBool>>,
}

impl StoryboardZipJobState {
    fn to_json_for_project(&self, project_id: &str) -> Value {
        let other_busy = self.running
            && !self.project_id.is_empty()
            && !project_id.is_empty()
            && self.project_id != project_id;
        if other_busy {
            return json!({
                "projectId": project_id,
                "activeProjectId": self.project_id,
                "busyOtherProject": true,
                "runId": "",
                "running": false,
                "donePlans": 0,
                "totalPlans": 0,
                "message": "",
                "outputPath": Value::Null,
                "imageCount": Value::Null,
                "archiveSizeBytes": Value::Null,
                "error": Value::Null,
            });
        }
        if !self.project_id.is_empty() && !project_id.is_empty() && self.project_id != project_id {
            return json!({
                "projectId": project_id,
                "activeProjectId": Value::Null,
                "busyOtherProject": false,
                "runId": "",
                "running": false,
                "donePlans": 0,
                "totalPlans": 0,
                "message": "",
                "outputPath": Value::Null,
                "imageCount": Value::Null,
                "archiveSizeBytes": Value::Null,
                "error": Value::Null,
            });
        }
        json!({
            "projectId": self.project_id,
            "activeProjectId": if self.running { json!(self.project_id) } else { Value::Null },
            "busyOtherProject": false,
            "runId": self.run_id,
            "running": self.running,
            "donePlans": self.done_plans,
            "totalPlans": self.total_plans,
            "message": self.message,
            "outputPath": self.output_path,
            "imageCount": self.image_count,
            "archiveSizeBytes": self.archive_size_bytes,
            "error": self.error,
        })
    }
}

fn zip_job_state() -> &'static Mutex<StoryboardZipJobState> {
    static STATE: OnceLock<Mutex<StoryboardZipJobState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(StoryboardZipJobState::default()))
}

fn opt_str(params: &Value, key: &str) -> Option<String> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

fn ensure_zip_extension(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        path
    } else {
        let mut os = path.into_os_string();
        os.push(".zip");
        PathBuf::from(os)
    }
}

pub fn handle_export_zip_pick_output(project_id: &str, params: &Value) -> RpcResult {
    let comp_id = opt_str(params, "compositionId");
    let act_id = opt_str(params, "actId");
    let normalized = json!({
        "compositionId": comp_id,
        "actId": act_id,
    });
    let default_name = studio_storyboard::default_zip_filename_for_request(project_id, &normalized);
    let Some(chosen) = rfd::FileDialog::new()
        .set_title("Exporter les images du storyboard (ZIP)")
        .add_filter("Archive ZIP", &["zip"])
        .set_file_name(&default_name)
        .save_file()
    else {
        return Ok(json!({ "ok": true, "cancelled": true }));
    };
    let final_path = ensure_zip_extension(chosen);
    Ok(json!({
        "ok": true,
        "cancelled": false,
        "outputPath": final_path.to_string_lossy(),
    }))
}

pub fn handle_export_zip_start(
    project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    if project_id.trim().is_empty() {
        return Err(("no_active_project", "Sélectionnez d’abord un projet actif.".to_owned()));
    }
    let comp_id = opt_str(params, "compositionId");
    let act_filter = opt_str(params, "actId");
    let explicit_output = opt_str(params, "outputPath");
    let width = params.get("width").and_then(Value::as_u64).unwrap_or(960) as u32;

    if let Ok(guard) = zip_job_state().lock()
        && guard.running
    {
        return Err((
            "storyboard_zip_busy",
            "Un export ZIP du storyboard est déjà en cours. Attendez sa fin ou annulez-le."
                .to_owned(),
        ));
    }

    let state = studio_storyboard::build_board_state_without_previews(
        project_id,
        comp_id.as_deref(),
        act_filter.as_deref(),
    )?;
    let filtered: Vec<_> = state
        .plans
        .into_iter()
        .filter(|p| act_filter.as_deref().is_none_or(|a| a == "all" || p.act_id == a))
        .collect();
    if filtered.is_empty() {
        return Err((
            "storyboard_empty",
            "Aucun plan disponible dans le storyboard à exporter.".to_owned(),
        ));
    }

    let cache_dir = storyboard_cache_dir(project_id);
    let dest_path = if let Some(path_str) = explicit_output {
        ensure_zip_extension(PathBuf::from(path_str))
    } else {
        cache_dir.join(default_storyboard_zip_filename(
            project_id,
            &state.composition_id,
            act_filter.as_deref(),
        ))
    };

    let run_id = format!("sbzip_{}", uuid::Uuid::new_v4().simple());
    let total_plans = filtered.len();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    {
        let mut guard = zip_job_state()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.running {
            return Err((
                "storyboard_zip_busy",
                "Un export ZIP du storyboard est déjà en cours.".to_owned(),
            ));
        }
        *guard = StoryboardZipJobState {
            project_id: project_id.to_owned(),
            run_id: run_id.clone(),
            running: true,
            done_plans: 0,
            total_plans,
            message: format!("Préparation de {total_plans} image(s) du storyboard…"),
            output_path: Some(dest_path.to_string_lossy().into_owned()),
            image_count: None,
            archive_size_bytes: None,
            error: None,
            cancel_flag: Some(Arc::clone(&cancel_flag)),
        };
    }

    let hub = context.hub.clone();
    let worker_project_id = project_id.to_owned();
    let worker_comp_id = state.composition_id.clone();
    let worker_ratio = state.aspect_ratio.clone();
    let worker_run_id = run_id.clone();
    let worker_dest = dest_path.clone();

    std::thread::Builder::new()
        .name("ui-v2-storyboard-export-zip".to_owned())
        .spawn(move || {
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            let mut on_progress = |done: usize, total: usize, seq: u32| {
                let msg = format!("Plan #{seq:02} ({done}/{total})…");
                if let Ok(mut guard) = zip_job_state().lock()
                    && guard.run_id == worker_run_id
                {
                    guard.done_plans = done;
                    guard.total_plans = total;
                    guard.message = msg.clone();
                }
                if done == total || last_emit.elapsed() >= Duration::from_millis(180) {
                    last_emit = Instant::now();
                    if let Some(event_hub) = &hub {
                        event_hub.broadcast(&PushEvent::new(
                            "studio.storyboard.export_zip_progress",
                            json!({
                                "projectId": worker_project_id,
                                "runId": worker_run_id,
                                "running": true,
                                "donePlans": done,
                                "totalPlans": total,
                                "message": msg,
                                "outputPath": worker_dest.to_string_lossy(),
                            }),
                        ));
                    }
                }
            };

            let result = export_storyboard_images_zip_with_progress(
                &cache_dir,
                &worker_dest,
                &worker_project_id,
                &worker_comp_id,
                &worker_ratio,
                &filtered,
                width,
                Some(&cancel_flag),
                &mut on_progress,
            );

            let payload = match result {
                Ok(report) => {
                    if let Ok(mut guard) = zip_job_state().lock()
                        && guard.run_id == worker_run_id
                    {
                        guard.running = false;
                        guard.done_plans = report.image_count;
                        guard.total_plans = report.total_plans;
                        guard.message = format!(
                            "{} image(s) du storyboard exportée(s).",
                            report.image_count
                        );
                        guard.image_count = Some(report.image_count);
                        guard.archive_size_bytes = Some(report.archive_size_bytes);
                        guard.error = None;
                        guard.cancel_flag = None;
                    }
                    json!({
                        "projectId": worker_project_id,
                        "runId": worker_run_id,
                        "running": false,
                        "ok": true,
                        "cancelled": false,
                        "totalPlans": report.total_plans,
                        "imageCount": report.image_count,
                        "outputPath": report.output_path,
                        "archiveSizeBytes": report.archive_size_bytes,
                        "sha256": report.sha256,
                    })
                }
                Err(error) => {
                    let was_cancelled =
                        cancel_flag.load(Ordering::Acquire) || error == STORYBOARD_ZIP_CANCELLED;
                    let msg = if was_cancelled {
                        STORYBOARD_ZIP_CANCELLED.to_owned()
                    } else {
                        error
                    };
                    if let Ok(mut guard) = zip_job_state().lock()
                        && guard.run_id == worker_run_id
                    {
                        guard.running = false;
                        guard.message = msg.clone();
                        guard.error = if was_cancelled { None } else { Some(msg.clone()) };
                        guard.cancel_flag = None;
                    }
                    json!({
                        "projectId": worker_project_id,
                        "runId": worker_run_id,
                        "running": false,
                        "ok": false,
                        "cancelled": was_cancelled,
                        "outputPath": worker_dest.to_string_lossy(),
                        "error": if was_cancelled { Value::Null } else { json!(msg) },
                    })
                }
            };
            if let Some(event_hub) = hub {
                event_hub.broadcast(&PushEvent::new(
                    "studio.storyboard.export_zip_finished",
                    payload,
                ));
            }
        })
        .map_err(|error| {
            if let Ok(mut guard) = zip_job_state().lock() {
                guard.running = false;
                guard.cancel_flag = None;
            }
            (
                "storyboard_export_zip_failed",
                format!("Impossible de démarrer l'export ZIP : {error}"),
            )
        })?;

    Ok(json!({
        "ok": true,
        "started": true,
        "cancelled": false,
        "runId": run_id,
        "totalPlans": total_plans,
        "outputPath": dest_path.to_string_lossy(),
    }))
}

pub fn handle_export_zip_cancel(project_id: &str, _params: &Value) -> RpcResult {
    let requested = zip_job_state()
        .lock()
        .ok()
        .and_then(|guard| {
            let same_project =
                project_id.trim().is_empty() || guard.project_id == project_id.trim();
            if guard.running && same_project {
                guard.cancel_flag.clone()
            } else {
                None
            }
        })
        .is_some_and(|flag| {
            flag.store(true, Ordering::Release);
            true
        });
    Ok(json!({
        "ok": true,
        "cancelled": requested,
        "message": if requested {
            "Annulation de l'export ZIP en cours…"
        } else {
            "Aucun export ZIP en cours pour ce projet."
        },
    }))
}

pub fn handle_export_zip_status(project_id: &str, _params: &Value) -> RpcResult {
    let guard = zip_job_state()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    Ok(guard.to_json_for_project(project_id.trim()))
}
